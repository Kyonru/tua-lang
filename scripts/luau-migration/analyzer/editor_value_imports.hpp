#pragma once

#include "authored_expression.hpp"
#include "editor_type_imports.hpp"

namespace tua_editor
{
struct ValueImportBindings : AstVisitor
{
    std::map<const AstLocal*, std::string> imports;
    std::set<const AstLocal*> writes;

    bool visit(AstStatLocal* statement) override
    {
        for (size_t index = 0; index < std::min(statement->vars.size, statement->values.size); ++index)
        {
            const auto call = tua_source::ungroup(statement->values.data[index])->as<AstExprCall>();
            if (!call || call->self || call->args.size != 1)
                continue;
            const auto callee = tua_source::ungroup(call->func)->as<AstExprGlobal>();
            const auto literal = call->args.data[0]->as<AstExprConstantString>();
            if (callee && callee->name == "require" && literal)
                imports.emplace(statement->vars.data[index], std::string(literal->value.data, literal->value.size));
        }
        return true;
    }

    bool visit(AstStatAssign* statement) override
    {
        for (const auto target : statement->vars)
            markWrite(target);
        return true;
    }

    bool visit(AstStatCompoundAssign* statement) override
    {
        markWrite(statement->var);
        return true;
    }

    bool visit(AstStatFunction* statement) override
    {
        markWrite(statement->name);
        return true;
    }

    void markWrite(const AstExpr* expression)
    {
        while (expression)
        {
            expression = tua_source::ungroup(expression);
            if (const auto member = expression->as<AstExprIndexName>())
                expression = member->expr;
            else if (const auto member = expression->as<AstExprIndexExpr>())
                expression = member->expr;
            else
            {
                if (const auto local = expression->as<AstExprLocal>())
                    writes.insert(local->local);
                break;
            }
        }
    }
};

template<typename RuntimeTarget>
Json existingValueImports(Frontend& frontend, const Module& module, Position cursor,
    std::string_view prefix, const ValueImportBindings& facts, RuntimeTarget runtimeTarget,
    FrontendCancellationToken& cancellation, bool& incomplete)
{
    if (facts.imports.empty())
        return Json::array();
    struct VisibleBinding
    {
        const AstLocal* local;
        TypeId type;
    };
    std::map<Name, VisibleBinding> visible;
    for (auto scope = findScopeAtPosition(module, cursor); scope; scope = scope->parent)
    {
        if (cancellation.requested())
            return Json::array();
        std::map<Name, VisibleBinding> locals;
        for (const auto& [symbol, binding] : scope->bindings)
        {
            const auto local = symbol.local;
            if (!local || !(local->location.end < cursor))
                continue;
            const auto [prior, inserted] = locals.emplace(local->name.value, VisibleBinding{local, binding.typeId});
            if (!inserted && prior->second.local->location.end < local->location.end)
                prior->second = {local, binding.typeId};
        }
        visible.merge(locals);
    }

    using Key = std::pair<Name, Name>;
    std::map<Key, Json> matches;
    for (const auto& [alias, binding] : visible)
    {
        if (cancellation.requested())
            return Json::array();
        const auto site = facts.imports.find(binding.local);
        if (site == facts.imports.end() || facts.writes.count(binding.local) || !validRenameIdentifier(alias))
            continue;
        const auto target = runtimeTarget(site->second);
        if (!target)
            continue;
        const auto provider = frontend.moduleResolver.getModule(*target);
        if (!provider || !provider->errors.empty() || !provider->returnType)
            continue;
        const auto returned = flatten(provider->returnType);
        const auto exports = returned.first.size() == 1 && !returned.second ? get<TableType>(follow(returned.first.front())) : nullptr;
        const auto visibleTable = get<TableType>(follow(binding.type));
        if (!exports || !visibleTable || exports->indexer || visibleTable->indexer)
            continue;
        for (const auto& [name, property] : visibleTable->props)
        {
            if (cancellation.requested())
                return Json::array();
            if (name.compare(0, prefix.size(), prefix) != 0 || !property.readTy ||
                !exports->props.count(name) || !validRenameIdentifier(name))
                continue;
            const auto type = follow(*property.readTy);
            if (get<AnyType>(type) || get<ErrorType>(type))
                continue;
            const auto label = toString(type);
            if (label.size() > maxLabelBytes)
                continue;
            matches.emplace(Key{name, alias}, Json{{"module", *target}, {"name", name}, {"namespace", alias},
                {"type", label}, {"function", get<FunctionType>(type) != nullptr}});
            if (matches.size() > maxTypeImportCandidates)
            {
                incomplete = true;
                matches.erase(std::prev(matches.end()));
            }
        }
    }
    Json result = Json::array();
    for (auto& [_, item] : matches)
        result.push_back(std::move(item));
    return result;
}

inline std::optional<Json> valueImportCompletionContext(const SourceModule& source, const AutocompleteResult& result,
    Position cursor, const IndexedEditorSource& view, const Json& facts)
{
    if (result.context != AutocompleteContext::Expression || result.ancestry.empty())
        return std::nullopt;
    const auto expression = result.ancestry.back()->as<AstExprGlobal>();
    if (!expression || !expression->name.value || cursor <= expression->location.begin ||
        cursor > expression->location.end || cursor.line != expression->location.begin.line ||
        !validRenameIdentifier(expression->name.value))
        return std::nullopt;
    const size_t prefixLength = cursor.column - expression->location.begin.column;
    const auto spelling = view.spelling(expression->location);
    if (prefixLength < 2 || prefixLength > spelling.size() || spelling != expression->name.value)
        return std::nullopt;
    if (facts.contains("projectGlobalWrites"))
        for (const auto& write : facts.at("projectGlobalWrites"))
            if (write == "require" || write == "_G.require" || write == "_G")
                return std::nullopt;

    const auto replacement = view.exact(expression->location);
    const auto insertion = typeImportInsertion(source, view);
    if (!replacement || !insertion || *insertion > replacement->begin)
        return std::nullopt;
    return Json{{"prefix", std::string(spelling.substr(0, prefixLength))},
        {"replace", span(*replacement)}, {"insertion", Json::array({insertion->line, insertion->column})}};
}
}
