#pragma once

// The adopted ECS explorer uses checked component and query markers and
// original lexical binding identities. Access is a static description of
// the callback body, not a runtime race/ownership proof.
#include "pool_graph.hpp"
#include "asset_magic.hpp"

namespace tua_ecs_graph
{
using namespace Luau;
using Json = nlohmann::json;

inline std::optional<TypeId> resultType(const Module& module, const AstExprCall& call)
{
    if (auto actual = module.astTypes.find(&call)) return *actual;
    if (auto pack = module.astTypePacks.find(&call))
    {
        const auto types = flatten(*pack).first;
        if (!types.empty()) return types.front();
    }
    return std::nullopt;
}

inline std::optional<std::string> identity(TypeId type)
{
    if (!tua_ecs_spike::componentPayload(type))
        return std::nullopt;
    const auto handle = get<TableType>(follow(type));
    if (!handle || handle->definitionModuleName.empty())
        return std::nullopt;
    const auto location = handle->definitionLocation;
    if (!(location.begin < location.end))
        return std::nullopt;
    return handle->definitionModuleName + ":" + std::to_string(location.begin.line) + ":" +
        std::to_string(location.begin.column);
}

inline std::string display(TypeId type)
{
    ToStringOptions options;
    options.maxTypeLength = 4096;
    return tua_editor::render(type, options);
}

inline const AstExprLocal* rootLocal(const AstExpr* expression)
{
    for (size_t depth = 0; expression && depth < 64; ++depth)
    {
        expression = tua_assets::staticExpression(expression);
        if (auto local = expression->as<AstExprLocal>()) return local;
        if (auto field = expression->as<AstExprIndexName>()) expression = field->expr;
        else if (auto index = expression->as<AstExprIndexExpr>()) expression = index->expr;
        else return nullptr;
    }
    return nullptr;
}

struct Access
{
    bool read = false;
    bool write = false;
    bool unknown = false;
    std::string_view label() const
    {
        if (unknown) return "unknown";
        if (read && write) return "readWrite";
        if (read) return "read";
        if (write) return "write";
        return "filter";
    }
};

struct Callback final : tua_editor::DocumentTraversal
{
    const Module& module;
    std::map<const AstLocal*, Access> access;
    const AstExprLocal* ignored = nullptr;
    size_t allocations = 0;
    std::set<std::string> resources;

    Callback(const Module& module, const AstExprFunction& function, tua_editor::DocumentSourceView view,
        const std::shared_ptr<FrontendCancellationToken>& cancellation)
        : DocumentTraversal(view, cancellation), module(module)
    {
        for (auto argument : function.args)
            access.emplace(argument, Access{});
    }

    Access* fact(const AstExpr* expression)
    {
        auto root = rootLocal(expression);
        if (!root) return nullptr;
        if (auto found = access.find(root->local); found != access.end()) return &found->second;
        return nullptr;
    }

    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }
    bool visit(AstExprLocal* value) override
    {
        if (value != ignored)
            if (auto found = access.find(value->local); found != access.end())
                found->second.read = true;
        return step();
    }
    bool visit(AstStatAssign* statement) override
    {
        if (!step()) return false;
        for (auto target : statement->vars)
        {
            const auto root = rootLocal(target);
            if (auto value = fact(target))
            {
                if (target->is<AstExprLocal>())
                    value->unknown = true; // rebinding a parameter isn't a payload write
                else
                    value->write = true;
                ignored = root;
            }
            target->visit(this);
            ignored = nullptr;
        }
        for (auto value : statement->values) value->visit(this);
        return false;
    }
    bool visit(AstStatCompoundAssign* statement) override
    {
        if (auto value = fact(statement->var))
            value->write = true;
        return step(); // actual target is read too
    }
    bool visit(AstExprTable*) override { ++allocations; return step(); }
    bool visit(AstExprFunction*) override
    {
        ++allocations;
        return false; // nested execution is not per-entity body execution
    }
    bool visit(AstExprCall* call) override
    {
        if (!step()) return false;
        if (call->self)
            if (auto value = fact(call->func)) value->unknown = true;
        // Passing the entire mutable payload to an unknown call is an
        // escape, not proof of read-only access.
        for (auto argument : call->args)
            if (auto local = tua_assets::staticExpression(argument)->as<AstExprLocal>())
                if (auto found = access.find(local->local); found != access.end()) found->second.unknown = true;
        if (auto original = module.astOriginalCallTypes.find(call->func))
            if (auto loader = tua_assets::marker(*original); loader &&
                (loader->kind == "image" || loader->kind == "font" || loader->kind == "sound" ||
                 loader->kind == "music" || loader->kind == "imageData" || loader->kind == "soundData"))
                if (auto spelling = view.spelling(call->func->location); !spelling.empty())
                    resources.insert(std::move(spelling));
        return true;
    }
};

class Collector final : public tua_editor::DocumentTraversal
{
    const Module& module;
    const tua_pool::PoolOrigins& origins;

    Json binding(const AstExprCall& call)
    {
        const auto found = origins.bindings.find(&call);
        if (found != origins.bindings.end())
            if (auto name = view.selection(found->second->location))
                return {{"name", found->second->name.value}, {"nameSpan", *name}};
        return {{"name", nullptr}, {"nameSpan", nullptr}};
    }

    void component(const AstExprCall& call)
    {
        if (call.self || call.args.size < 1 || call.args.size > 2) return;
        const auto bound = binding(call);
        const auto span = view.structure(call.location);
        const auto runtimeName = tua_ecs_spike::literal(call.args.data[0]);
        const auto schema = call.args.size == 2 ? call.args.data[1]->as<AstExprTable>() : nullptr;
        const auto actual = resultType(module, call);
        auto origin = actual ? identity(*actual) : std::nullopt;
        const auto payload = actual ? tua_ecs_spike::componentPayload(*actual) : std::nullopt;
        const auto record = payload ? get<TableType>(follow(*payload)) : nullptr;
        if (bound["name"].is_null() || !span || !runtimeName || !origin)
            return;
        try { (void)Json(*runtimeName).dump(); } catch (const Json::type_error&) { return; }
        element();
        Json fields = Json::array();
        std::map<std::string, const AstExpr*> last;
        if (schema && record)
        {
            for (const auto& item : schema->items)
                if (const auto name = item.key ? tua_ecs_spike::literal(item.key) : std::nullopt)
                    last[*name] = item.value;
            // Preserve authored key order and final duplicate assignment identity.
            for (const auto& item : schema->items)
                if (const auto name = item.key ? tua_ecs_spike::literal(item.key) : std::nullopt; name && last.at(*name) == item.value)
                {
                    const auto field = record->props.find(*name);
                    const auto location = view.selection(item.value->location);
                    if (field == record->props.end() || !field->second.readTy || !location)
                        continue;
                    try { (void)Json(*name).dump(); } catch (const Json::type_error&) { continue; }
                    element();
                    fields.push_back({{"name", *name}, {"type", display(*field->second.readTy)}, {"span", *location}});
                }
        }
        facts["components"].push_back({{"identity", *origin}, {"name", bound["name"]},
            {"runtimeName", *runtimeName}, {"span", *span}, {"nameSpan", bound["nameSpan"]}, {"fields", std::move(fields)}});
    }

    Json use(const AstExpr* expression, std::string_view access)
    {
        const auto actual = module.astTypes.find(expression);
        const auto span = view.selection(expression->location);
        const auto spelling = view.spelling(expression->location);
        if (!actual || !tua_ecs_spike::componentPayload(*actual) || !span || spelling.empty())
            return nullptr;
        element();
        const auto origin = identity(*actual);
        return {{"reference", spelling}, {"identity", origin ? Json(*origin) : Json(nullptr)},
            {"access", access}, {"span", *span}};
    }

    void insight(std::string_view kind, std::string title, std::string message, const Json& span,
        std::string_view subject, size_t ordinal)
    {
        element();
        facts["insights"].push_back({{"kind", kind}, {"title", std::move(title)}, {"message", std::move(message)},
            {"span", span}, {"subject", subject}, {"ordinal", ordinal}});
    }

    void query(const AstExprCall& call, const tua_ecs_spike::OrderedQuery& marker)
    {
        const auto span = view.structure(call.location);
        const auto list = tua_ecs_spike::OrderedQuery::componentList(call);
        if (!span || !list || list->items.size > 64) return;
        const auto bound = binding(call);
        const size_t callbackIndex = call.self ? 1 : 2;
        const AstExprFunction* callback = nullptr;
        if (marker.system && call.args.size > callbackIndex)
        {
            auto expression = tua_assets::staticExpression(call.args.data[callbackIndex]);
            if (auto local = origins.origin(expression))
                if (auto initializer = origins.initializers.find(local); initializer != origins.initializers.end())
                    expression = tua_assets::staticExpression(initializer->second);
            callback = expression->as<AstExprFunction>();
        }
        std::optional<Callback> callbackFacts;
        std::optional<Json> callbackSpan;
        if (callback)
        {
            callbackSpan = view.structure(callback->location);
            if (callbackSpan)
            {
                callbackFacts.emplace(module, *callback, view, cancellation);
                callback->body->visit(&*callbackFacts);
            }
        }
        Json components = Json::array();
        for (size_t i = 0; i < list->items.size; ++i)
        {
            const auto& item = list->items.data[i];
            if (item.kind != AstExprTable::Item::List) return;
            std::string_view access = marker.system ? "unknown" : "filter";
            if (callback && callbackFacts && i + 1 < callback->args.size)
                access = callbackFacts->access.at(callback->args.data[i + 1]).label();
            else if (callback && callbackFacts)
                access = "filter";
            auto record = use(item.value, access);
            if (record.is_null()) return; // no invented dynamic component identity
            components.push_back(std::move(record));
        }
        Json system = nullptr;
        size_t ordinal = facts["queries"].size();
        if (marker.system)
        {
            system = facts["systems"].size();
            element();
            facts["systems"].push_back({{"name", bound["name"]}, {"nameSpan", bound["nameSpan"]},
                {"span", *span}, {"callbackSpan", callbackSpan ? *callbackSpan : Json(nullptr)}, {"components", components}});
        }
        element();
        facts["queries"].push_back({{"kind", marker.system ? "system" : "standalone"}, {"system", system},
            {"name", bound["name"]}, {"nameSpan", bound["nameSpan"]}, {"span", *span}, {"components", components}});
        if (components.size() > 4)
            insight("wideQueryAllocation", "Wide query allocates per invocation",
                "The bundled ECS runtime creates one temporary argument buffer per invocation of this " +
                std::to_string(components.size()) + "-component query, not per matched entity. Split the query only when profiling shows allocation pressure.",
                *span, "query", ordinal);
        if (marker.system && callbackFacts && callbackSpan)
        {
            if (callbackFacts->allocations)
                insight("callbackAllocation", "Per-entity callback allocations",
                    "This system creates " + std::to_string(callbackFacts->allocations) +
                    " table or closure allocation(s) inside its per-entity callback. Consider reusing data or an objectPool if profiling shows garbage-collection pressure.",
                    *callbackSpan, "system", system.get<size_t>());
            if (!callbackFacts->resources.empty())
            {
                std::string names;
                for (const auto& name : callbackFacts->resources)
                {
                    if (!names.empty()) names += ", ";
                    names += name;
                }
                insight("resourceConstruction", "Resource construction in system update",
                    "This per-entity callback calls " + names + ". Load reusable LÖVE resources outside the system update when possible.",
                    *callbackSpan, "system", system.get<size_t>());
            }
        }
    }

    void reader(const AstExprCall& call)
    {
        const size_t index = call.self ? 0 : 1;
        if (call.args.size <= index) return;
        const auto span = view.structure(call.location);
        const auto bound = binding(call);
        auto component = use(call.args.data[index], "unknown");
        if (!span || component.is_null()) return;
        element();
        facts["queries"].push_back({{"kind", "reader"}, {"system", nullptr}, {"name", bound["name"]},
            {"nameSpan", bound["nameSpan"]}, {"span", *span}, {"components", Json::array({std::move(component)})}});
    }

public:
    Json facts = {{"components", Json::array()}, {"systems", Json::array()}, {"queries", Json::array()}, {"insights", Json::array()}};
    Collector(const Module& module, const tua_pool::PoolOrigins& origins, tua_editor::DocumentSourceView view,
        const std::shared_ptr<FrontendCancellationToken>& cancellation)
        : DocumentTraversal(view, cancellation), module(module), origins(origins) {}
    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }
    bool visit(AstExprCall* call) override
    {
        if (!step()) return false;
        if (tua_pool::callMarker<tua_ecs_spike::Component>(module, *call)) component(*call);
        else if (auto marker = tua_pool::callMarker<tua_ecs_spike::OrderedQuery>(module, *call)) query(*call, *marker);
        else if (auto marker = tua_pool::callMarker<tua_ecs_spike::PayloadAccess>(module, *call);
            marker && marker->operation == tua_ecs_spike::PayloadAccess::Operation::Reader)
            reader(*call);
        return true;
    }
};

inline Json capture(const SourceModule& source, const Module& module, const std::string& text,
    const tua_domain_spike::ProjectedSource* mapping, const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    const tua_editor::DocumentSourceView view(text, mapping);
    tua_pool::PoolOrigins origins(view, cancellation);
    source.root->visit(&origins);
    Collector collector(module, origins, view, cancellation);
    source.root->visit(&collector);
    return cancellation && cancellation->requested() ? Json(nullptr) : std::move(collector.facts);
}
} // namespace tua_ecs_graph
