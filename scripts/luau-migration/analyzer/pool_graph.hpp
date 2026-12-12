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
    std::vector<std::pair<const AstExpr*, const AstStat*>> tableWrites;
    std::set<std::string_view> changedLibraryBindings;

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

    void write(AstExpr* expression, const AstStat* statement)
    {
        expression = unwrapGroup(expression);
        if (const auto local = expression->as<AstExprLocal>())
            writes.insert(local->local);
        else if (const auto global = expression->as<AstExprGlobal>())
            changedLibraryBindings.insert(global->name.value);
        else if (expression->is<AstExprIndexName>() || expression->is<AstExprIndexExpr>())
            tableWrites.emplace_back(expression, statement);
    }
    bool visit(AstStatLocalFunction* statement) override
    {
        initializers.emplace(statement->name, statement->func);
        return step();
    }
    bool visit(AstStatAssign* statement) override
    {
        for (auto target : statement->vars)
            write(target, statement);
        return step();
    }
    bool visit(AstStatCompoundAssign* statement) override
    {
        write(statement->var, statement);
        return step();
    }
    bool visit(AstStatFunction* statement) override
    {
        write(statement->name, statement);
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

using Collection = std::pair<const AstLocal*, std::string_view>;

inline const AstExpr* ungroup(const AstExpr* expression)
{
    while (const auto group = expression->as<AstExprGroup>())
        expression = group->expr;
    return expression;
}

inline std::optional<Collection> collection(const PoolOrigins& origins, const AstExpr* expression)
{
    expression = ungroup(expression);
    if (const auto local = origins.origin(expression))
        return Collection{local, {}};
    if (const auto field = expression->as<AstExprIndexName>())
        if (const auto local = origins.origin(field->expr))
            return Collection{local, field->index.value};
    return std::nullopt;
}

inline bool globalNamed(const AstExpr* expression, const char* name)
{
    if (const auto global = ungroup(expression)->as<AstExprGlobal>())
        return global->name == name;
    return false;
}

inline const AstExprCall* statementCall(const AstStat* statement)
{
    if (const auto expression = statement->as<AstStatExpr>())
        return unwrapGroup(expression->expr)->as<AstExprCall>();
    return nullptr;
}

inline bool tableCall(const AstExprCall* call, const char* method)
{
    if (!call || call->self || call->args.size != 2)
        return false;
    if (const auto member = unwrapGroup(call->func)->as<AstExprIndexName>())
        return member->index == method && globalNamed(member->expr, "table");
    return false;
}

inline bool number(const AstExpr* expression, double value)
{
    if (const auto literal = ungroup(expression)->as<AstExprConstantNumber>())
        return literal->value == value;
    return false;
}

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
using EcsOwner = std::pair<const AstLocal*, const AstLocal*>; // world, component
struct EcsHandoff
{
    std::optional<EcsOwner> owner;
    Location site;
    std::string component;
};

struct CollectionAppend
{
    Collection owner;
    const AstStatBlock* block;
    Position position;
};

class PoolCapture final : public tua_editor::DocumentTraversal
{
    const Module& module;
    const PoolOrigins& origins;
    std::map<const AstLocal*, PoolDeclaration> declarations;
    std::vector<LifecycleSite> sites;
    std::map<const AstLocal*, std::vector<EcsHandoff>> handoffs;
    std::map<EcsOwner, std::set<const AstLocal*>> ecsCleanupPools;
    std::map<const AstLocal*, const AstStatBlock*> localBlocks;
    std::map<const AstLocal*, std::vector<CollectionAppend>> appends;
    std::map<Collection, std::set<const AstLocal*>> cleanupPools;
    std::map<const AstStat*, const AstLocal*> resets;
    std::map<const AstExprCall*, const AstLocal*> removals;
    std::vector<std::pair<Collection, const AstExprCall*>> tableMutations;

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
    const AstLocal* releasedBy(const AstExprCall* call, const AstLocal* item) const
    {
        if (!call || !item)
            return nullptr;
        const auto marker = callMarker<LifecycleMethod>(module, *call);
        const size_t index = call->self ? 0 : 1;
        if (!marker || marker->kind != Lifecycle::Release || call->args.size <= index ||
            origins.origin(call->args.data[index]) != item)
            return nullptr;
        return origins.origin(receiver(*call));
    }

    void collectEcsCleanup(const AstStatBlock& block, const EcsOwner& owner, const AstLocal* entity,
        const AstLocal* payload, bool allowGuard)
    {
        for (size_t i = 0; i < block.body.size && step(); ++i)
        {
            const auto statement = block.body.data[i];
            if (allowGuard)
                if (const auto guard = statement->as<AstStatIf>())
                {
                    collectEcsCleanup(*guard->thenbody, owner, entity, payload, false);
                    if (const auto other = guard->elsebody ? guard->elsebody->as<AstStatBlock>() : nullptr)
                        collectEcsCleanup(*other, owner, entity, payload, false);
                }
            const auto pool = releasedBy(statementCall(statement), payload);
            const auto destroy = i ? statementCall(block.body.data[i - 1]) : nullptr;
            if (!pool || !destroy || !callMarker<tua_ecs_spike::DestroyEntity>(module, *destroy))
                continue;
            const size_t argument = destroy->self ? 0 : 1;
            if (destroy->args.size == argument + 1 && origins.origin(receiver(*destroy)) == owner.first &&
                origins.origin(destroy->args.data[argument]) == entity)
                ecsCleanupPools[owner].insert(pool);
        }
    }

    void captureEcsCleanup(const AstExprCall& call, const tua_ecs_spike::OrderedQuery& marker)
    {
        if (!marker.system || call.self || call.args.size != 3)
            return;
        const auto list = marker.componentList(call);
        const auto callback = ungroup(call.args.data[2])->as<AstExprFunction>();
        if (!list || list->items.size != 1 || list->items.data[0].kind != AstExprTable::Item::List ||
            !callback || callback->args.size < 2)
            return;
        const auto world = origins.origin(call.args.data[0]);
        const auto component = origins.origin(list->items.data[0].value);
        if (world && component)
            collectEcsCleanup(*callback->body, {world, component}, callback->args.data[0], callback->args.data[1], true);
    }

    bool hasEcsCleanup(const LifecycleSite& acquire) const
    {
        const auto found = handoffs.find(acquire.item);
        if (found == handoffs.end() || found->second.size() != 1)
            return false;
        const auto& handoff = found->second.front();
        if (!handoff.owner || !(acquire.projected.begin < handoff.site.begin))
            return false;
        const auto cleanup = ecsCleanupPools.find(*handoff.owner);
        return cleanup != ecsCleanupPools.end() && cleanup->second.size() == 1 && cleanup->second.count(acquire.pool);
    }

    // A reverse traversal visits each matching slot once. A release and its
    // removal must be adjacent in the same block, including a guarded branch.
    void collectRemovals(const AstStatBlock& block, const Collection& owner, const AstLocal* index,
        const Location& loop, bool allowGuard)
    {
        for (size_t i = 0; i < block.body.size && step(); ++i)
        {
            const auto statement = block.body.data[i];
            if (allowGuard)
                if (const auto guard = statement->as<AstStatIf>())
                {
                    collectRemovals(*guard->thenbody, owner, index, loop, false);
                    if (const auto other = guard->elsebody ? guard->elsebody->as<AstStatBlock>() : nullptr)
                        collectRemovals(*other, owner, index, loop, false);
                }
            const auto remove = statementCall(statement);
            if (i == 0 || !tableCall(remove, "remove") || origins.origin(remove->args.data[1]) != index ||
                collection(origins, remove->args.data[0]) != owner)
                continue;
            const auto release = statementCall(block.body.data[i - 1]);
            if (!release)
                continue;
            const size_t argument = release->self ? 0 : 1;
            if (release->args.size <= argument)
                continue;
            const auto item = origins.origin(release->args.data[argument]);
            const auto initializer = origins.initializers.find(item);
            if (initializer == origins.initializers.end() || !(loop.begin < initializer->second->location.begin))
                continue;
            const auto lookup = initializer->second->as<AstExprIndexExpr>();
            if (!lookup || origins.origin(lookup->index) != index || collection(origins, lookup->expr) != owner)
                continue;
            if (const auto pool = releasedBy(release, item))
            {
                cleanupPools[owner].insert(pool);
                removals.emplace(remove, pool);
            }
        }
    }

    // Some games replace a collection after releasing everything in ipairs.
    // Recognize just this same-block reset before checking other field writes.
    void collectReset(const AstStatForIn& each, const AstStat* next)
    {
        if (origins.changedLibraryBindings.count("ipairs") || each.vars.size != 2 || each.values.size != 1 ||
            each.body->body.size != 1)
            return;
        const auto iterator = unwrapGroup(each.values.data[0])->as<AstExprCall>();
        const auto assignment = next->as<AstStatAssign>();
        if (!iterator || iterator->args.size != 1 || !globalNamed(iterator->func, "ipairs") ||
            !assignment || assignment->vars.size != 1 || assignment->values.size != 1)
            return;
        const auto owner = collection(origins, iterator->args.data[0]);
        const auto empty = unwrapGroup(assignment->values.data[0])->as<AstExprTable>();
        if (!owner || owner->second.empty() || collection(origins, assignment->vars.data[0]) != owner ||
            !empty || empty->items.size != 0 || origins.writes.count(each.vars.data[1]))
            return;
        if (const auto pool = releasedBy(statementCall(each.body->body.data[0]), each.vars.data[1]))
        {
            resets.emplace(assignment, pool);
            cleanupPools[*owner].insert(pool);
        }
    }

    bool hasCollectionCleanup(const LifecycleSite& acquire,
        const std::map<Collection, std::set<const AstLocal*>>& mutations) const
    {
        const auto found = appends.find(acquire.item);
        const auto declared = localBlocks.find(acquire.item);
        if (found == appends.end() || found->second.size() != 1 || declared == localBlocks.end())
            return false;
        const auto& [owner, block, position] = found->second.front();
        if (declared->second != block || !(acquire.projected.begin < position))
            return false;
        const auto cleanup = cleanupPools.find(owner);
        // Different pools with identical item types remain distinct.
        if (cleanup == cleanupPools.end() || cleanup->second.size() != 1 || !cleanup->second.count(acquire.pool))
            return false;
        const auto changed = mutations.find(owner);
        return changed == mutations.end() || (changed->second.size() == 1 && changed->second.count(acquire.pool));
    }

    std::map<Collection, std::set<const AstLocal*>> collectionMutations(bool& tableUnchanged)
    {
        std::map<Collection, std::set<const AstLocal*>> mutations;
        std::set<const AstLocal*> dynamicRecords;
        for (const auto& [target, statement] : origins.tableWrites)
        {
            if (!step())
                break;
            if (const auto field = target->as<AstExprIndexName>())
            {
                if (globalNamed(field->expr, "table") && (field->index == "insert" || field->index == "remove"))
                    tableUnchanged = false;
                if (const auto owner = collection(origins, field))
                {
                    const auto reset = resets.find(statement);
                    mutations[*owner].insert(reset == resets.end() ? nullptr : reset->second);
                }
            }
            else if (const auto index = target->as<AstExprIndexExpr>())
            {
                if (globalNamed(index->expr, "table"))
                    tableUnchanged = false;
                if (const auto owner = collection(origins, index->expr))
                {
                    mutations[*owner].insert(nullptr);
                    if (owner->second.empty())
                        dynamicRecords.insert(owner->first);
                }
            }
        }
        for (const auto& [owner, _] : cleanupPools)
        {
            if (!step())
                break;
            if (!owner.second.empty() && dynamicRecords.count(owner.first))
                mutations[owner].insert(nullptr);
        }
        for (const auto& [owner, call] : tableMutations)
        {
            if (!step())
                break;
            const auto removal = removals.find(call);
            mutations[owner].insert(removal == removals.end() ? nullptr : removal->second);
        }
        return mutations;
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
        {
            const auto world = origins.origin(receiver(call));
            const auto componentBinding = origins.origin(call.args.data[component]);
            const auto owner = world && componentBinding ? std::optional<EcsOwner>{EcsOwner{world, componentBinding}} : std::nullopt;
            handoffs[item].push_back({owner, call.location, *name});
        }
    }

public:
    Json facts = {{"pools", Json::array()}, {"operations", Json::array()}, {"insights", Json::array()}};

    PoolCapture(const Module& module, const PoolOrigins& origins, tua_editor::DocumentSourceView view,
        const std::shared_ptr<FrontendCancellationToken>& cancellation)
        : DocumentTraversal(view, cancellation), module(module), origins(origins)
    {}

    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }
    bool visit(AstStatFor* loop) override
    {
        if (!step())
            return false;
        const auto length = unwrapGroup(loop->from)->as<AstExprUnary>();
        const auto stride = loop->step ? unwrapGroup(loop->step)->as<AstExprUnary>() : nullptr;
        if (length && length->op == AstExprUnary::Len && stride && stride->op == AstExprUnary::Minus &&
            number(stride->expr, 1) && number(loop->to, 1) && !origins.writes.count(loop->var))
            if (const auto owner = collection(origins, length->expr))
                collectRemovals(*loop->body, *owner, loop->var, loop->location, true);
        return true;
    }
    bool visit(AstStatBlock* block) override
    {
        if (!step())
            return false;
        for (size_t i = 0; i < block->body.size && step(); ++i)
        {
            const auto statement = block->body.data[i];
            if (const auto declaration = statement->as<AstStatLocal>())
                for (const auto expression : declaration->values)
                    if (const auto call = unwrapGroup(expression)->as<AstExprCall>())
                        if (const auto method = callMarker<LifecycleMethod>(module, *call);
                            method && method->kind == Lifecycle::Acquire)
                            if (const auto local = origins.bindings.find(call); local != origins.bindings.end())
                                localBlocks.emplace(local->second, block);
            if (const auto each = statement->as<AstStatForIn>(); each && i + 1 < block->body.size)
                collectReset(*each, block->body.data[i + 1]);
            const auto call = statementCall(statement);
            if (tableCall(call, "insert"))
                if (const auto item = origins.origin(call->args.data[1]))
                    if (const auto owner = collection(origins, call->args.data[0]))
                        appends[item].push_back({*owner, block, call->location.begin});
        }
        return true;
    }
    bool visit(AstExprCall* call) override
    {
        if (!step())
            return false;
        if (callMarker<PoolContext>(module, *call))
            pool(*call);
        else if (auto method = callMarker<LifecycleMethod>(module, *call))
            operation(*call, method->kind);
        else if (auto query = callMarker<tua_ecs_spike::OrderedQuery>(module, *call))
            captureEcsCleanup(*call, *query);
        else
        {
            if (call->args.size && !call->self)
                if (const auto method = unwrapGroup(call->func)->as<AstExprIndexName>();
                    method && globalNamed(method->expr, "table"))
                {
                    if (method->index == "remove" || method->index == "clear" || method->index == "sort" ||
                        method->index == "move" || (method->index == "insert" && call->args.size != 2))
                        if (const auto owner = collection(origins, call->args.data[0]))
                            tableMutations.emplace_back(*owner, call);
                    if (method->index == "move" && call->args.size == 5)
                        if (const auto owner = collection(origins, call->args.data[4]))
                            tableMutations.emplace_back(*owner, call);
                }
            handoff(*call);
        }
        return true;
    }

    Json finish()
    {
        bool tableUnchanged = !origins.changedLibraryBindings.count("table");
        const auto mutations = appends.empty() || cleanupPools.empty() ?
            std::map<Collection, std::set<const AstLocal*>>{} : collectionMutations(tableUnchanged);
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
            if (tableUnchanged && hasCollectionCleanup(acquire, mutations))
                continue;
            if (hasEcsCleanup(acquire))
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
