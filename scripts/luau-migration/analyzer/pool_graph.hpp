#pragma once

// Static pool ownership facts from the real checked host constructor and
// generic method TypeIds. Never identify an ordinary lookalike by spelling
// alone, run a factory, or infer ordinary expressions.
#include "pool_magic.hpp"
#include "editor_document.hpp"

namespace tua_pool
{
using Json = nlohmann::json;

enum class Lifecycle { Acquire, Release, Clear, Prewarm };

inline std::string_view lifecycleName(Lifecycle kind)
{
    switch (kind)
    {
    case Lifecycle::Acquire: return "acquire";
    case Lifecycle::Release: return "release";
    case Lifecycle::Clear: return "clear";
    case Lifecycle::Prewarm: return "prewarm";
    }
    throw std::runtime_error("Invalid ObjectPool lifecycle marker");
}

struct LifecycleMethod final : tua_ecs_spike::NewSolverMagic
{
    Lifecycle kind;
    explicit LifecycleMethod(Lifecycle kind): kind(kind) {}
    bool infer(const MagicFunctionCallContext&) override { return false; }
};

inline void registerLifecycle(GlobalTypes& globals)
{
    const auto pool = globals.globalScope->lookupType("ObjectPool");
    if (!pool)
        return;
    auto attach = [&](TypeId record) {
        for (const auto kind : {Lifecycle::Acquire, Lifecycle::Release, Lifecycle::Clear, Lifecycle::Prewarm})
        {
            const auto field = property(record, lifecycleName(kind).data());
            if (!field)
                throw std::runtime_error("Missing trusted ObjectPool method");
            auto actual = follow(*field);
            const auto function = get<FunctionType>(actual);
            if (!function)
                throw std::runtime_error("Missing trusted ObjectPool function");
            if (function->magic)
            {
                const auto existing = dynamic_cast<const LifecycleMethod*>(function->magic.get());
                if (!existing || existing->kind != kind)
                    throw std::runtime_error("Conflicting trusted ObjectPool method");
            }
            else
                attachMagicFunction(actual, std::make_shared<LifecycleMethod>(kind));
        }
    };
    attach(pool->type);
    if (const auto constructor = tua_ecs_spike::lookupHostBinding(globals, "objectPool"))
        attach(tua_ecs_spike::requiredReturn(*constructor));
}

template<typename Marker>
inline const Marker* callMarker(const Module& module, const AstExprCall& call)
{
    if (const auto actual = module.astOriginalCallTypes.find(call.func))
        if (const auto fn = get<FunctionType>(follow(*actual)); fn && fn->magic)
            return dynamic_cast<const Marker*>(fn->magic.get());
    return nullptr;
}

inline bool containsLifecycle(const Module& module)
{
    for (const auto& [_, actual] : module.astOriginalCallTypes)
        if (const auto fn = get<FunctionType>(follow(actual)); fn && fn->magic &&
            (dynamic_cast<const LifecycleMethod*>(fn->magic.get()) || dynamic_cast<const PoolContext*>(fn->magic.get())))
            return true;
    return false;
}

struct PoolOrigins final : tua_editor::DocumentTraversal
{
    std::map<const AstLocal*, const AstExpr*> initializers;
    std::map<const AstExprCall*, const AstLocal*> bindings;
    std::set<const AstLocal*> writes;

    using DocumentTraversal::DocumentTraversal;
    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }

    bool visit(AstStatLocal* statement) override
    {
        if (!step())
            return false;
        for (size_t index = 0; index < std::min(statement->vars.size, statement->values.size); ++index)
        {
            const auto local = statement->vars.data[index];
            const auto expression = unwrapGroup(statement->values.data[index]);
            initializers.emplace(local, expression);
            if (auto call = expression->as<AstExprCall>())
                bindings.emplace(call, local);
        }
        return true;
    }

    void write(AstExpr* expression)
    {
        if (auto local = expression->as<AstExprLocal>())
            writes.insert(local->local);
    }
    bool visit(AstStatLocalFunction* statement) override
    {
        initializers.emplace(statement->name, statement->func);
        return step();
    }
    bool visit(AstStatAssign* statement) override
    {
        for (auto target : statement->vars)
            write(target);
        return step();
    }
    bool visit(AstStatCompoundAssign* statement) override
    {
        write(statement->var);
        return step();
    }
    bool visit(AstStatFunction* statement) override
    {
        write(statement->name);
        return step();
    }

    const AstLocal* origin(const AstExpr* expression, size_t depth = 0) const
    {
        if (!expression || depth > 32)
            return nullptr;
        while (auto group = expression->as<AstExprGroup>())
            expression = group->expr;
        if (auto local = expression->as<AstExprLocal>())
        {
            if (writes.count(local->local))
                return nullptr; // identity changes are not an ownership proof
            if (const auto initializer = initializers.find(local->local); initializer != initializers.end())
                if (initializer->second->is<AstExprLocal>())
                    return origin(initializer->second, depth + 1);
            return local->local;
        }
        return nullptr;
    }
};

struct PoolDeclaration
{
    const AstLocal* binding;
    size_t ordinal;
};
struct LifecycleSite
{
    Lifecycle kind;
    Location projected;
    const AstLocal* pool;
    const AstLocal* item;
    size_t ordinal;
};
struct EcsHandoff
{
    const AstLocal* item;
    Location site;
    std::string component;
};

class PoolCapture final : public tua_editor::DocumentTraversal
{
    const Module& module;
    const PoolOrigins& origins;
    std::map<const AstLocal*, PoolDeclaration> declarations;
    std::vector<LifecycleSite> sites;
    std::map<const AstLocal*, std::vector<EcsHandoff>> handoffs;
    const AstExpr* receiver(const AstExprCall& call) const
    {
        if (call.self)
        {
            if (const auto method = unwrapGroup(call.func)->as<AstExprIndexName>())
                return method->expr;
            return nullptr;
        }
        return call.args.size ? call.args.data[0] : nullptr;
    }
    std::optional<std::string> spelling(const AstExpr* expression) const
    {
        if (!expression)
            return std::nullopt;
        const auto owned = view.selection(expression->location);
        if (!owned)
            return std::nullopt;
        const auto text = view.spelling(expression->location);
        if (text.empty() || text.size() > 4096)
            return std::nullopt;
        return text;
    }
    void pool(const AstExprCall& call)
    {
        const auto binding = origins.bindings.find(&call);
        if (binding == origins.bindings.end())
            return;
        const auto local = binding->second;
        const auto callSpan = view.structure(call.location), nameSpan = view.selection(local->location);
        std::optional<TypeId> type;
        if (const auto expression = module.astTypes.find(&call))
            type = *expression;
        else if (const auto pack = module.astTypePacks.find(&call))
        {
            const auto [head, tail] = flatten(*pack);
            if (!head.empty())
                type = head.front();
        }
        if (!callSpan || !nameSpan || !type)
            return;
        const auto acquire = property(*type, "acquire");
        const auto fn = acquire ? get<FunctionType>(follow(*acquire)) : nullptr;
        if (!fn || !fn->magic || !dynamic_cast<const LifecycleMethod*>(fn->magic.get()))
            return;
        const auto item = factoryItem(*acquire);
        if (!item)
            return;
        element();
        ToStringOptions labels;
        labels.maxTypeLength = 4096;
        labels.exhaustive = false;
        const auto itemType = tua_editor::render(*item, labels);
        const size_t ordinal = facts["pools"].size();
        declarations.emplace(local, PoolDeclaration{local, ordinal});
        facts["pools"].push_back({{"name", local->name.value}, {"itemType", itemType},
            {"span", *callSpan}, {"nameSpan", *nameSpan}});
    }
    void operation(const AstExprCall& call, Lifecycle kind)
    {
        const auto value = receiver(call);
        const auto poolName = spelling(value);
        const auto callSpan = view.structure(call.location);
        if (!poolName || !callSpan)
            return;
        element();
        const AstLocal* poolLocal = origins.origin(value);
        const AstLocal* itemLocal = nullptr;
        Json itemName = nullptr, itemSpan = nullptr;
        if (kind == Lifecycle::Acquire)
        {
            if (const auto binding = origins.bindings.find(&call); binding != origins.bindings.end())
            {
                itemLocal = binding->second;
                if (auto owned = view.selection(itemLocal->location))
                {
                    itemName = itemLocal->name.value;
                    itemSpan = *owned;
                }
            }
        }
        else if (kind == Lifecycle::Release)
        {
            const size_t index = call.self ? 0 : 1;
            if (call.args.size > index)
            {
                const auto argument = call.args.data[index];
                itemLocal = origins.origin(argument);
                if (auto name = spelling(argument); name)
                    if (auto owned = view.selection(argument->location))
                    {
                        itemName = *name;
                        itemSpan = *owned;
                    }
            }
        }
        const size_t ordinal = facts["operations"].size();
        sites.push_back({kind, call.location, poolLocal, itemLocal, ordinal});
        facts["operations"].push_back({{"pool", nullptr}, {"poolName", *poolName},
            {"kind", lifecycleName(kind)}, {"itemName", std::move(itemName)}, {"itemSpan", std::move(itemSpan)},
            {"span", *callSpan}});
    }
    void handoff(const AstExprCall& call)
    {
        const auto marker = callMarker<tua_ecs_spike::PayloadAccess>(module, call);
        if (!marker || marker->operation != tua_ecs_spike::PayloadAccess::Operation::Add)
            return;
        const size_t component = call.self ? 1 : 2;
        if (call.args.size <= component + 1)
            return;
        const auto item = origins.origin(call.args.data[component + 1]);
        if (!item)
            return;
        const auto actual = module.astTypes.find(call.args.data[component]);
        const auto name = spelling(call.args.data[component]);
        if (actual && tua_ecs_spike::componentPayload(*actual) && name)
            handoffs[item].push_back({item, call.location, *name});
    }

public:
    Json facts = {{"pools", Json::array()}, {"operations", Json::array()}, {"insights", Json::array()}};

    PoolCapture(const Module& module, const PoolOrigins& origins, tua_editor::DocumentSourceView view,
        const std::shared_ptr<FrontendCancellationToken>& cancellation)
        : DocumentTraversal(view, cancellation), module(module), origins(origins)
    {}

    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }
    bool visit(AstExprCall* call) override
    {
        if (!step())
            return false;
        if (callMarker<PoolContext>(module, *call))
            pool(*call);
        else if (auto method = callMarker<LifecycleMethod>(module, *call))
            operation(*call, method->kind);
        else
            handoff(*call);
        return true;
    }

    Json finish()
    {
        std::map<const AstLocal*, Position> latestClear;
        std::map<std::pair<const AstLocal*, const AstLocal*>, Position> latestRelease;
        for (const auto& site : sites)
        {
            auto declaration = declarations.find(site.pool);
            if (declaration == declarations.end())
                continue;
            facts["operations"][site.ordinal]["pool"] = declaration->second.ordinal;
            if (site.kind == Lifecycle::Clear)
            {
                auto& latest = latestClear.try_emplace(site.pool, Position(0, 0)).first->second;
                latest = std::max(latest, site.projected.begin);
            }
            if (site.kind == Lifecycle::Release && site.item)
            {
                auto& latest = latestRelease.try_emplace(std::make_pair(site.pool, site.item), Position(0, 0)).first->second;
                latest = std::max(latest, site.projected.begin);
            }
        }
        for (const auto& acquire : sites)
        {
            if (cancellation && cancellation->requested())
                return nullptr;
            if (acquire.kind != Lifecycle::Acquire || !acquire.item || !declarations.count(acquire.pool))
                continue;
            if (auto clear = latestClear.find(acquire.pool); clear != latestClear.end() && acquire.projected.begin < clear->second)
                continue;
            if (auto release = latestRelease.find({acquire.pool, acquire.item}); release != latestRelease.end() && acquire.projected.begin < release->second)
                continue;
            const auto& operation = facts["operations"][acquire.ordinal];
            if (!operation["itemName"].is_string() || operation["itemSpan"].is_null())
                continue;
            const std::string poolName = operation["poolName"], itemName = operation["itemName"];
            std::string message;
            if (auto found = handoffs.find(acquire.item); found != handoffs.end())
                for (const auto& handoff : found->second)
                    if (acquire.projected.begin < handoff.site.begin)
                    {
                        message = "Object \"" + itemName + "\" from \"" + poolName + "\" is passed to ECS component \"" +
                            handoff.component + "\". Its release is not visible for this acquisition; ensure component removal or cleanup calls \"" +
                            poolName + ":release(...)\", then suppress this TL5007 at the acquisition if ownership was deliberately transferred.";
                        break;
                    }
            if (message.empty())
                message = "Object \"" + itemName + "\" is acquired from \"" + poolName + "\" but no later same-file \"" +
                    poolName + ":release(" + itemName + ")\" or \"" + poolName + ":clear()\" is visible.";
            facts["insights"].push_back({{"acquire", acquire.ordinal}, {"message", std::move(message)},
                {"span", operation["itemSpan"]}});
        }
        return std::move(facts);
    }
};

inline Json captureLifecycle(const SourceModule& source, const Module& module, const std::string& text,
    const tua_domain_spike::ProjectedSource* mapping, const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    if (!containsLifecycle(module))
        return {{"pools", Json::array()}, {"operations", Json::array()}, {"insights", Json::array()}};
    const tua_editor::DocumentSourceView view(text, mapping);
    PoolOrigins origins(view, cancellation);
    source.root->visit(&origins);
    PoolCapture capture(module, origins, view, cancellation);
    source.root->visit(&capture);
    if (cancellation && cancellation->requested())
        return nullptr;
    return capture.finish();
}
} // namespace tua_pool
