#pragma once

// Fixed option schema navigation and a source-owned constructor wrapping
// assist. Both require the actual checked host/function identity; no
// project expression is executed and no ordinary expression is re-inferred.
#include "pool_graph.hpp"
#include "ecs_graph.hpp"
#include "editor_code_actions.hpp"

namespace tua_pool
{
inline const AstExprTable* optionTable(const AstExprCall& call, const PoolOrigins* origins)
{
    if (call.self || call.args.size != 1) return nullptr;
    auto expression = tua_assets::staticExpression(call.args.data[0]);
    if (origins)
        if (auto local = origins->origin(expression))
            if (auto initializer = origins->initializers.find(local); initializer != origins->initializers.end())
                expression = tua_assets::staticExpression(initializer->second);
    return expression->as<AstExprTable>();
}

inline Json schemaField(const SourceModule& source, const Module& module, Position position,
    const std::string& text, const tua_domain_spike::ProjectedSource* mapping,
    const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    const auto chain = findAstAncestryOfPosition(source, position, true);
    const AstExprTable* selected = nullptr;
    const AstExprTable::Item* field = nullptr;
    std::string label;
    for (auto it = chain.rbegin(); it != chain.rend() && !field; ++it)
        if (auto table = (*it)->as<AstExprTable>())
            for (const auto& item : table->items)
                if (item.key && item.key->location.containsClosed(position))
                    if (auto name = tua_ecs_spike::literal(item.key); name &&
                        (*name == "create" || *name == "reset" || *name == "dispose" || *name == "initial"))
                    {
                        selected = table;
                        field = &item;
                        label = *name;
                        break;
                    }
    if (!field) return nullptr;
    bool actual = false;
    for (auto ancestor : chain)
        if (auto call = ancestor->as<AstExprCall>(); call && callMarker<PoolContext>(module, *call) &&
            optionTable(*call, nullptr) == selected)
            actual = true;
    const tua_editor::DocumentSourceView view(text, mapping);
    if (!actual)
    {
        // A separately declared immutable configuration retains its
        // authored identity. Only the actual marker crossing that local
        // binding can qualify its fixed fields.
        if (!containsLifecycle(module)) return nullptr;
        PoolOrigins origins(view, cancellation);
        source.root->visit(&origins);
        if (std::none_of(origins.initializers.begin(), origins.initializers.end(), [&](const auto& value) {
            return tua_assets::staticExpression(value.second) == selected;
        })) return nullptr;
        struct Find final : tua_editor::DocumentTraversal
        {
            const Module& module;
            const PoolOrigins& origins;
            const AstExprTable* selected;
            bool found = false;
            Find(tua_editor::DocumentSourceView view, const std::shared_ptr<FrontendCancellationToken>& cancellation,
                const Module& module, const PoolOrigins& origins, const AstExprTable* selected)
                : DocumentTraversal(view, cancellation), module(module), origins(origins), selected(selected) {}
            bool visit(AstType*) override { return false; }
            bool visit(AstTypePack*) override { return false; }
            bool visit(AstExprCall* call) override
            {
                if (callMarker<PoolContext>(module, *call) && optionTable(*call, &origins) == selected)
                    found = true;
                return !found && step();
            }
        } visitor(view, cancellation, module, origins, selected);
        source.root->visit(&visitor);
        actual = visitor.found;
    }
    if (!actual || (cancellation && cancellation->requested())) return nullptr;
    const auto span = view.selection(field->key->location);
    std::optional<TypeId> type;
    if (auto actualType = module.astTypes.find(field->value)) type = *actualType;
    else if (auto pack = module.astTypePacks.find(field->value))
    {
        auto values = flatten(*pack).first;
        if (!values.empty()) type = values.front();
    }
    if (!span || !type) return nullptr;
    return {{"owner", "ObjectPoolOptions"}, {"field", label}, {"span", *span}, {"type", tua_ecs_graph::display(*type)}};
}

struct WrapCall
{
    const AstExprCall* call;
    const AstLocal* owner;
    std::string chain;
    TypeId callable;
    const AstStatLocal* statement;
};

class WrapCapture final : public tua_editor::DocumentTraversal
{
    const Module& module;
    const PoolOrigins& origins;
    const SourceModule& source;
    const std::set<std::string>& names;
    const std::map<const AstExprCall*, const AstStatLocal*>& direct;
    std::map<std::tuple<const AstLocal*, std::string, TypeId>, std::vector<WrapCall>> groups;

    std::optional<std::pair<const AstLocal*, std::string>> chain(const AstExpr* expression)
    {
        std::vector<std::string> fields;
        for (size_t depth = 0; expression && depth < 32; ++depth)
        {
            if (auto field = expression->as<AstExprIndexName>())
            {
                fields.push_back(field->index.value);
                expression = field->expr;
            }
            else if (auto local = expression->as<AstExprLocal>())
            {
                if (origins.writes.count(local->local)) return std::nullopt;
                std::string name = local->local->name.value;
                for (auto it = fields.rbegin(); it != fields.rend(); ++it) name += "." + *it;
                return std::make_pair(local->local, name);
            }
            else return std::nullopt;
        }
        return std::nullopt;
    }

    bool hasComment(Location range)
    {
        for (const auto& comment : source.commentLocations)
            if (comment.location.begin < range.end && range.begin < comment.location.end)
                return true;
        return false;
    }

public:
    WrapCapture(const Module& module, const PoolOrigins& origins, const SourceModule& source,
        const std::set<std::string>& names, const std::map<const AstExprCall*, const AstStatLocal*>& direct,
        tua_editor::DocumentSourceView view, const std::shared_ptr<FrontendCancellationToken>& cancellation)
        : DocumentTraversal(view, cancellation), module(module), origins(origins), source(source), names(names), direct(direct) {}
    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }
    bool visit(AstExprCall* call) override
    {
        if (!step()) return false;
        if (call->self || call->args.size || call->typeArguments.size) return true;
        const auto member = call->func->as<AstExprIndexName>();
        if (!member || member->index != "new") return true;
        const auto owner = chain(member->expr);
        const auto actual = module.astOriginalCallTypes.find(call->func);
        const auto result = tua_ecs_graph::resultType(module, *call);
        if (!owner || !actual || !get<FunctionType>(follow(*actual)) || !result ||
            !(get<TableType>(follow(*result)) || get<ExternType>(follow(*result)) || get<MetatableType>(follow(*result)))) return true;
        element();
        const auto statement = direct.find(call);
        groups[{owner->first, owner->second, follow(*actual)}].push_back(
            {call, owner->first, owner->second, follow(*actual), statement == direct.end() ? nullptr : statement->second});
        return true;
    }

    Json finish()
    {
        Json result = Json::array();
        for (const auto& [_, calls] : groups)
        {
            if (calls.size() < 2) continue;
            for (const auto& candidate : calls)
            {
                if (cancellation && cancellation->requested()) return Json::array();
                if (!candidate.statement || candidate.call->location.begin.line != candidate.call->location.end.line ||
                    candidate.statement->location.begin.line != candidate.call->location.begin.line ||
                    candidate.statement->location.end.line != candidate.call->location.end.line ||
                    hasComment(candidate.call->location)) continue;
                const auto location = view.selection(candidate.call->location);
                const auto statement = view.structure(candidate.statement->location);
                const auto constructor = view.spelling(candidate.call->location);
                if (!location || !statement || constructor.empty() || constructor.size() > 512) continue;
                const auto authoredStatement = tua_editor::editorSpanLocation(*statement);
                const auto start = view.index->authored.offset(Position(authoredStatement.begin.line, 0));
                const auto first = view.index->authored.offset(authoredStatement.begin);
                if (!start || !first || *first < *start) continue;
                const auto indentation = view.index->authored.text.substr(*start, *first - *start);
                if (indentation.size() > 256 || indentation.find_first_not_of(" \t") != std::string::npos) continue;
                auto name = candidate.chain.substr(candidate.chain.rfind('.') == std::string::npos ? 0 : candidate.chain.rfind('.') + 1);
                if (name.empty()) continue;
                if (name[0] >= 'A' && name[0] <= 'Z') name[0] = char(name[0] + 'a' - 'A');
                name += "Pool";
                const auto base = name;
                for (size_t suffix = 2; names.count(name) && suffix <= 4096; ++suffix) name = base + std::to_string(suffix);
                if (names.count(name) || name.size() > 128) continue;
                if (result.size() >= 512) throw std::runtime_error("Pool constructor assist count exceeds bound");
                result.push_back({{"callSpan", *location}, {"insert", {authoredStatement.begin.line, 0}},
                    {"poolName", name}, {"constructor", constructor}, {"indent", indentation}});
            }
        }
        return result;
    }
};

inline Json wrapActions(Frontend& frontend, const SourceModule& source, const Module& module,
    const std::string& text, const tua_domain_spike::ProjectedSource* mapping,
    const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    const auto host = tua_ecs_spike::lookupHostBinding(frontend.globals, "objectPool");
    const auto fn = host ? get<FunctionType>(follow(*host)) : nullptr;
    if (!fn || !fn->magic || !dynamic_cast<const PoolContext*>(fn->magic.get())) return Json::array();
    tua_editor::CodeActionNames names(cancellation);
    source.root->visit(&names);
    // A newly inserted bare host name must not accidentally resolve to a
    // user local. Conservatively withhold the advisory anywhere this file
    // has a local shadow of that helper.
    for (const auto& [_, local] : names.locals)
        if (local->name == "objectPool") return Json::array();
    std::map<const AstExprCall*, const AstStatLocal*> direct;
    for (const auto& [_, statement] : names.singleStatements)
        if (auto local = statement->as<AstStatLocal>(); local && local->vars.size == 1 && local->values.size == 1)
            if (auto call = local->values.data[0]->as<AstExprCall>()) direct.emplace(call, local);
    const tua_editor::DocumentSourceView view(text, mapping);
    PoolOrigins origins(view, cancellation);
    source.root->visit(&origins);
    WrapCapture capture(module, origins, source, names.names, direct, view, cancellation);
    source.root->visit(&capture);
    return capture.finish();
}
} // namespace tua_pool
