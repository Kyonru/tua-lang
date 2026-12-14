#pragma once

#include "authored_expression.hpp"
#include "editor_completion.hpp"
#include "editor_type_imports.hpp"

namespace tua_editor
{
inline const AstExprConstantString* valueImportLiteral(const AstExpr* expression)
{
    const auto call = tua_source::ungroup(expression)->as<AstExprCall>();
    if (!call || call->self || call->args.size != 1)
        return nullptr;
    const auto callee = tua_source::ungroup(call->func)->as<AstExprGlobal>();
    return callee && callee->name == "require" ? call->args.data[0]->as<AstExprConstantString>() : nullptr;
}

inline TypeId valueExportTable(const Module& module)
{
    if (!module.errors.empty() || !module.returnType)
        return nullptr;
    const auto returned = flatten(module.returnType);
    if (returned.first.size() != 1 || returned.second)
        return nullptr;
    auto type = follow(returned.first.front());
    if (const auto metatable = get<MetatableType>(type))
        type = follow(metatable->table);
    return get<TableType>(type) ? type : nullptr;
}

inline std::optional<Json> valueImportFact(const ModuleName& target, const std::string& name,
    const std::string& alias, TypeId exported, TypeId receiver, const Property& property,
    CompletionDocumentation& documentation)
{
    const auto type = follow(exported);
    if (get<AnyType>(type) || get<ErrorType>(type))
        return std::nullopt;
    ToStringOptions options;
    options.ignoreSyntheticName = true;
    options.functionTypeArguments = true;
    options.maxTypeLength = maxLabelBytes;
    options.maxTableLength = maxLabelBytes;
    auto label = toStringDetailed(type, options);
    if (label.invalid && !label.error && !label.truncated)
    {
        options.exhaustive = true;
        label = toStringDetailed(type, options);
    }
    if (label.name.empty() || label.name.size() > maxLabelBytes || label.invalid || label.error || label.truncated)
        return std::nullopt;
    Json result{{"module", target}, {"name", name}, {"namespace", alias}, {"type", std::move(label.name)},
        {"function", get<FunctionType>(type) != nullptr}};
    AutocompleteEntry entry;
    entry.type = property.readTy;
    entry.prop = &property;
    Json origin;
    if (auto description = documentation.forEntry(receiver, name, entry, origin))
        result["documentation"] = std::move(*description);
    return result;
}

struct ValueImportBindings : AstVisitor
{
    std::map<const AstLocal*, std::string> imports;
    std::set<const AstLocal*> writes;

    bool visit(AstStatLocal* statement) override
    {
        for (size_t index = 0; index < std::min(statement->vars.size, statement->values.size); ++index)
        {
            if (const auto literal = valueImportLiteral(statement->values.data[index]))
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
    FrontendCancellationToken& cancellation, CompletionDocumentation& documentation, bool& incomplete)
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
        const auto receiver = provider ? valueExportTable(*provider) : nullptr;
        const auto exports = receiver ? get<TableType>(receiver) : nullptr;
        const auto visibleTable = get<TableType>(follow(binding.type));
        if (!exports || !visibleTable)
            continue;
        for (const auto& [name, property] : visibleTable->props)
        {
            if (cancellation.requested())
                return Json::array();
            if (name.compare(0, prefix.size(), prefix) != 0 || !property.readTy || !validRenameIdentifier(name))
                continue;
            const auto field = exports->props.find(name);
            if (field == exports->props.end() || !field->second.readTy)
                continue;
            auto fact = valueImportFact(*target, name, alias, *property.readTy, receiver, field->second, documentation);
            if (!fact)
                continue;
            matches.emplace(Key{name, alias}, std::move(*fact));
            if (matches.size() > maxImportCandidates)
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

inline std::optional<Position> valueImportInsertion(const SourceModule& source, const IndexedEditorSource& view)
{
    auto insertion = typeImportInsertion(source, view);
    if (!insertion || !source.root)
        return insertion;
    for (size_t index = 0; index < source.root->body.size; ++index)
    {
        const auto statement = source.root->body.data[index]->as<AstStatLocal>();
        if (!statement || statement->vars.size != 1 || statement->values.size != 1 ||
            !valueImportLiteral(statement->values.data[0]))
            break;
        const auto authored = view.exact(statement->location);
        if (!authored || authored->end.line == UINT32_MAX)
            break;
        const Position after(authored->end.line + 1, 0);
        if (!view.authored.offset(after))
            break;
        if (index + 1 < source.root->body.size)
        {
            const auto next = view.exact(source.root->body.data[index + 1]->location);
            if (!next || next->begin < after)
                break;
        }
        insertion = after;
    }
    return insertion;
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
    const auto insertion = valueImportInsertion(source, view);
    if (!replacement || !insertion || *insertion > replacement->begin)
        return std::nullopt;
    return Json{{"prefix", std::string(spelling.substr(0, prefixLength))}, {"existing", Json::array()},
        {"replace", span(*replacement)}, {"insertion", Json::array({insertion->line, insertion->column})}};
}

inline std::optional<std::string> valueImportAlias(const SourceModule& source, std::string_view module)
{
    const auto slash = module.find_last_of("/\\");
    const auto filename = slash == std::string_view::npos ? module : module.substr(slash + 1);
    const auto stem = filename.substr(0, filename.find_last_of('.'));
    std::string base;
    bool capitalize = true;
    for (const unsigned char ch : stem)
    {
        if (!std::isalnum(ch) || ch >= 128)
        {
            capitalize = true;
            continue;
        }
        if (base.empty() && std::isdigit(ch))
            base.push_back('M');
        base.push_back(char(capitalize ? std::toupper(ch) : ch));
        capitalize = false;
        if (base.size() >= 128)
            break;
    }
    if (base.empty())
        base = "Module";
    if (!source.names->get(base.c_str()).value)
        return base;
    base += "Module";
    if (!source.names->get(base.c_str()).value)
        return base;
    for (unsigned index = 2; index <= 64; ++index)
    {
        auto candidate = base + std::to_string(index);
        if (!source.names->get(candidate.c_str()).value)
            return candidate;
    }
    return std::nullopt;
}

inline Json valueImportContractDetails(Frontend& frontend, const SourceModule& importer, const Json& query,
    const Json& request, const tua_domain_spike::ProjectionMapping& projection,
    const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    Json result = Json::array();
    bool incomplete = false;
    CompletionDocumentation documentation{frontend, request, projection, cancellation};
    for (const auto& candidate : query.at("importCandidates"))
    {
        if (cancellation->requested())
            break;
        const auto& target = candidate.at("module").get_ref<const std::string&>();
        const auto& name = candidate.at("name").get_ref<const std::string&>();
        const auto source = frontend.getSourceModule(target);
        const auto module = frontend.moduleResolver.getModule(target);
        const auto receiver = source && source->parseErrors.empty() && module ? valueExportTable(*module) : nullptr;
        const auto exports = receiver ? get<TableType>(receiver) : nullptr;
        if (!exports || !validRenameIdentifier(name))
            continue;
        const auto field = exports->props.find(name);
        if (field == exports->props.end() || !field->second.readTy)
            continue;
        if (const auto alias = valueImportAlias(importer, target))
        {
            if (auto fact = valueImportFact(target, name, *alias, *field->second.readTy,
                    receiver, field->second, documentation))
                result.push_back(std::move(*fact));
        }
        else
            incomplete = true;
    }
    return {{"kind", "value-imports"}, {"contracts", std::move(result)}, {"incomplete", incomplete}};
}
}
