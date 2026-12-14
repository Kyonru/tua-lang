#pragma once

// Sprite configurations supply finite domain keys and authored order. The
// retained upstream Frontend owns all ordinary expression and callback types.
#include <Luau/GlobalTypes.h>
#include "audio_magic.hpp"
#include "asset_magic.hpp"

namespace tua_sprite
{
using namespace Luau;
using tua_assets::Json;
using tua_assets::span;
using tua_audio::ownedLiteral;
using tua_input::field;
using tua_input::literal;
using tua_input::tableExpr;

inline constexpr const char* kSheet = "tua/sprite-sheet";
inline constexpr const char* kPlayer = "tua/sprite-player";

inline constexpr size_t kMaxEntries = 1024;

struct Entry
{
    std::string name;
    Location location;
    AstExpr* value;
};
struct Marker
{
    std::string name, animation;
    Location location;
};
struct Spec
{
    AstExprTable* config = nullptr;
    std::vector<Entry> animations, children;
    std::vector<Marker> markers;
    std::string reason;

    bool qualified() const { return reason.empty(); }

    static Spec read(AstExpr* expression, AstStatBlock* root)
    {
        Spec spec;
        spec.config = ownedLiteral(expression, root);
        if (!spec.config)
        {
            spec.reason = "Sprite configuration requires an owned table to preserve declaration order";
            return spec;
        }
        size_t remaining = kMaxEntries;
        auto fail = [&](const char* reason) {
            if (spec.reason.empty())
                spec.reason = reason;
        };
        auto validName = [](const std::string& name) {
            try { (void)Json(name).dump(); return true; }
            catch (const Json::type_error&) { return false; }
        };
        auto take = [&](size_t count) {
            if (count > remaining)
            {
                fail("Sprite configuration exceeds its static entry bound");
                return false;
            }
            remaining -= count;
            return true;
        };
        auto readEntries = [&](AstExpr* value, std::vector<Entry>& output, bool required) {
            if (!value || unwrapGroup(value)->is<AstExprConstantNil>())
            {
                if (required)
                    fail("Sprite configuration needs a nonempty animations table");
                return;
            }
            auto table = ownedLiteral(value, root);
            if (!table)
            {
                fail("Sprite entries require owned tables to preserve declaration order");
                return;
            }
            if (!take(table->items.size))
                return;
            std::set<std::string> names;
            for (const auto& item : table->items)
            {
                auto name = literal(item.key);
                if (!name || !validName(*name) || !names.insert(*name).second)
                {
                    fail("Sprite entry names must be distinct source-static strings");
                    continue;
                }
                output.push_back({*name, item.key->location, item.value});
            }
            if (required && output.empty())
                fail("Sprite configuration needs a nonempty animations table");
        };
        readEntries(field(spec.config, "animations"), spec.animations, true);
        readEntries(field(spec.config, "children"), spec.children, false);
        for (const auto& animation : spec.animations)
        {
            const auto row = ownedLiteral(animation.value, root);
            if (!row)
            {
                fail("Sprite animation options require an owned table to preserve marker names");
                continue;
            }
            const auto markers = field(row, "markers");
            if (!markers || unwrapGroup(markers)->is<AstExprConstantNil>())
                continue;
            auto list = ownedLiteral(markers, root);
            if (!list)
            {
                fail("Sprite markers require an owned list to preserve configured names");
                continue;
            }
            if (!take(list->items.size))
                continue;
            for (const auto& item : list->items)
            {
                auto name = field(ownedLiteral(item.value, root), "name");
                if (const auto value = literal(name); value && validName(*value))
                    spec.markers.push_back({*value, animation.name, name->location});
                else
                    fail("Sprite marker names must be source-static strings");
            }
        }
        return spec;
    }
};

inline TypeId hostType(GlobalTypes& globals, const char* name)
{
    const auto alias = globals.globalScope->lookupType(name);
    if (!alias)
        throw std::runtime_error(std::string("Missing trusted sprite contract ") + name);
    return follow(alias->type);
}

inline std::optional<TypeId> member(std::optional<TypeId> owner, const char* name)
{
    return owner ? tua_pool::property(*owner, name) : std::nullopt;
}

inline TypeId requiredMember(TypeId type, const char* name)
{
    if (auto found = tua_pool::property(type, name))
        return *found;
    throw std::runtime_error(std::string("Missing trusted sprite member ") + name);
}

inline TypeId returnType(TypeId function)
{
    if (const auto fn = get<FunctionType>(follow(function)))
        if (const auto [head, tail] = flatten(fn->retTypes); !head.empty())
            return follow(head.front());
    throw std::runtime_error("Invalid trusted sprite function return");
}

inline TypeId unionTypes(TypeArena& arena, NotNull<BuiltinTypes> builtins, std::vector<TypeId> types)
{
    std::vector<TypeId> unique;
    for (auto type : types)
        if (std::find(unique.begin(), unique.end(), type) == unique.end())
            unique.push_back(type);
    return unique.empty() ? builtins->neverType :
        unique.size() == 1 ? unique.front() : arena.addType(UnionType{std::move(unique)});
}

inline TypeId nameType(TypeArena& arena, NotNull<BuiltinTypes> builtins, const std::vector<Entry>& entries)
{
    std::map<std::string, Location> names;
    for (const auto& entry : entries)
        names.emplace(entry.name, entry.location);
    return tua_input::unionNames(arena, builtins, names);
}

inline TypeId sourceTable(TypeArena& arena, TableType::Props props, const ModuleName& module, Location location)
{
    auto result = arena.addType(TableType{std::move(props), std::nullopt, TypeLevel{}, TableState::Sealed});
    auto table = getMutable<TableType>(result);
    table->definitionModuleName = module;
    table->definitionLocation = location;
    return result;
}

inline TypeId namedTable(TypeArena& arena, const std::vector<Entry>& entries, TypeId value,
                          const ModuleName& module, Location location, bool writable = true)
{
    TableType::Props props;
    for (const auto& entry : entries)
    {
        auto property = writable ? Property::rw(value) : Property::readonly(value);
        property.location = entry.location;
        props.emplace(entry.name, std::move(property));
    }
    return sourceTable(arena, std::move(props), module, location);
}

inline TypeId copyRecord(TypeArena& arena, TypeId base)
{
    if (const auto source = get<TableType>(follow(base)))
    {
        auto table = *source;
        // Do not retain a named broad alias on a specialized type graph.
        table.name.reset();
        table.syntheticName.reset();
        return arena.addType(std::move(table));
    }
    throw std::runtime_error("Invalid trusted sprite record");
}

inline TypeId specializeFunction(TypeArena& arena, TypeId base, std::optional<TypeId> firstArgument,
                                  std::optional<TypeId> callback = std::nullopt, std::optional<TypeId> result = std::nullopt)
{
    const auto method = get<FunctionType>(follow(base));
    if (!method)
        throw std::runtime_error("Invalid trusted sprite method");
    FunctionType fn = *method;
    auto [parameters, tail] = flatten(fn.argTypes);
    if (parameters.size() < 2 || tail)
        throw std::runtime_error("Invalid trusted sprite method parameters");
    if (firstArgument)
        parameters[1] = *firstArgument;
    if (callback)
    {
        if (parameters.size() < 3)
            throw std::runtime_error("Invalid trusted sprite callback parameter");
        parameters[2] = *callback;
    }
    fn.argTypes = arena.addTypePack(std::move(parameters));
    if (result)
        fn.retTypes = arena.addTypePack({*result});
    return arena.addType(std::move(fn));
}

// Use resolved native Magic identity rather than FunctionType tags (which
// upstream reserves for magic-string completion callbacks).
struct NameMethod final : tua_ecs_spike::NewSolverMagic
{
    const char* kind;
    explicit NameMethod(const char* kind) : kind(kind) {}
    bool infer(const MagicFunctionCallContext&) override { return false; }
};

// A child name selects the corresponding actual checked child instance, not
// the intersection of all child players or a guessed configuration shape.
// The ordinary method signature still checks name and receiver arguments.
struct Child final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (tail || args.size() != 2 || !hasTag(follow(args[0]), kPlayer))
            return false;
        const auto children = tua_pool::property(args[0], "children");
        const auto record = children ? get<TableType>(follow(*children)) : nullptr;
        if (!record)
            return false;
        const size_t index = context.callSite->self ? 0 : 1;
        if (index >= context.callSite->args.size)
            return false;
        std::vector<TypeId> results;
        auto collect = [&](const std::string& name) {
            auto found = record->props.find(name);
            if (found != record->props.end())
                if (auto player = member(found->second.readTy, "player"))
                    results.push_back(*player);
        };
        if (const auto name = literal(context.callSite->args.data[index]))
            collect(*name);
        else
        {
            size_t budget = kMaxEntries;
            std::function<void(TypeId)> visit = [&](TypeId type) {
                if (!budget)
                    return;
                --budget;
                type = follow(type);
                if (auto single = get<SingletonType>(type))
                {
                    if (auto name = get<StringSingleton>(single))
                        collect(name->value);
                }
                else if (auto alternatives = get<UnionType>(type))
                    for (auto part : alternatives->options)
                        visit(part);
            };
            visit(args[1]);
            if (!budget)
                return false;
        }
        if (results.empty())
            return false;
        tua_ecs_spike::bindResult(context, unionTypes(*context.solver->arena, context.solver->builtinTypes, std::move(results)));
        return true;
    }
};

struct HostTypes
{
    TypeId sheet, player, animation, origin, metadata, child, instance, config, animationConfig;
    explicit HostTypes(GlobalTypes& globals)
        : sheet(hostType(globals, "SpriteSheet")), player(hostType(globals, "SpritePlayer")),
          animation(hostType(globals, "SpriteAnimation")), origin(hostType(globals, "SpriteOrigin")),
          metadata(hostType(globals, "SpriteFrameMetadata")), child(hostType(globals, "SpriteChild")),
          instance(hostType(globals, "SpriteChildInstance")), config(hostType(globals, "SpriteSheetConfig")),
          animationConfig(hostType(globals, "SpriteAnimationConfig")) {}
};

inline std::optional<TypeId> actualChildSheet(const Module& module, const Entry& entry, TypeId config)
{
    if (auto row = ownedLiteral(entry.value, module.root))
        if (auto expression = field(row, "sheet"))
            if (auto actual = module.astTypes.find(unwrapGroup(expression)))
                return follow(*actual);
    return member(member(member(config, "children"), entry.name.c_str()), "sheet");
}

inline TypeId makeSheet(TypeArena& arena, NotNull<BuiltinTypes> builtins, const HostTypes& host,
                        const Spec& spec, const Module& module, TypeId config, Location location)
{
    const auto animationNames = nameType(arena, builtins, spec.animations);
    const auto childNames = nameType(arena, builtins, spec.children);
    std::map<std::string, Location> markers;
    for (const auto& marker : spec.markers)
        markers.emplace(marker.name, marker.location);
    const auto markerNames = tua_input::unionNames(arena, builtins, markers);
    auto sheet = copyRecord(arena, host.sheet);
    auto player = copyRecord(arena, host.player);
    auto sheetTable = getMutable<TableType>(sheet);
    auto playerTable = getMutable<TableType>(player);
    for (auto [type, table, tag] : {std::tuple<TypeId, TableType*, const char*>{sheet, sheetTable, kSheet},
                                    {player, playerTable, kPlayer}})
    {
        attachTag(type, tag);
        table->definitionModuleName = module.name;
        table->definitionLocation = location;
        table->instantiatedTypeParams = {animationNames, markerNames, childNames};
    }
    auto write = [](TableType* table, const char* name, TypeId type) {
        table->props[name] = Property::readonly(type);
    };
    auto array = [&](TypeId element) {
        return arena.addType(TableType{{}, TableIndexer{builtins->numberType, element}, TypeLevel{}, TableState::Sealed});
    };
    const auto animations = namedTable(arena, spec.animations, host.animation, module.name, location);
    write(sheetTable, "animations", animations);
    write(sheetTable, "origins", namedTable(arena, spec.animations, host.origin, module.name, location));
    write(sheetTable, "looping", namedTable(arena, spec.animations, builtins->booleanType, module.name, location));
    write(sheetTable, "frameMetadata", namedTable(arena, spec.animations, array(host.metadata), module.name, location));
    TableType::Props markerProps;
    for (const auto& entry : spec.animations)
    {
        std::map<std::string, Location> names;
        for (const auto& marker : spec.markers)
            if (marker.animation == entry.name)
                names.emplace(marker.name, marker.location);
        auto markerType = arena.addType(TableType{
            {{"frame", Property::rw(builtins->numberType)},
             {"name", Property::readonly(tua_input::unionNames(arena, builtins, names))}},
            std::nullopt, TypeLevel{}, TableState::Sealed});
        auto property = Property::readonly(array(markerType));
        property.location = entry.location;
        markerProps.emplace(entry.name, std::move(property));
    }
    write(sheetTable, "markers", sourceTable(arena, std::move(markerProps), module.name, location));

    TableType::Props sheetChildren, playerChildren;
    std::vector<TypeId> childPlayers;
    for (const auto& entry : spec.children)
    {
        const auto actualSheet = actualChildSheet(module, entry, config);
        if (!actualSheet)
            continue; // the ordinary config checker reports the missing sheet
        const auto factory = member(actualSheet, "player");
        if (!factory || !get<FunctionType>(follow(*factory)))
            continue; // the ordinary config checker reports an invalid sheet
        const auto childPlayer = returnType(*factory);
        auto child = copyRecord(arena, host.child);
        auto instance = copyRecord(arena, host.instance);
        write(getMutable<TableType>(child), "sheet", *actualSheet);
        write(getMutable<TableType>(instance), "player", childPlayer);
        childPlayers.push_back(childPlayer);
        auto childProperty = Property::readonly(child);
        auto instanceProperty = Property::readonly(instance);
        childProperty.location = instanceProperty.location = entry.location;
        sheetChildren.emplace(entry.name, std::move(childProperty));
        playerChildren.emplace(entry.name, std::move(instanceProperty));
    }
    write(sheetTable, "children", sourceTable(arena, std::move(sheetChildren), module.name, location));
    write(playerTable, "children", sourceTable(arena, std::move(playerChildren), module.name, location));
    write(playerTable, "name", animationNames);
    write(playerTable, "sheet", sheet);
    write(playerTable, "animations", animations);
    write(playerTable, "animation", tua_pool::nullable(arena, builtins, host.animation));
    for (const auto* name : {"play", "gotoAndPlay", "gotoAndStop"})
    {
        const auto method = specializeFunction(arena, requiredMember(host.player, name), animationNames);
        attachMagicFunction(method, std::make_shared<NameMethod>("animation"));
        write(playerTable, name, method);
    }
    const auto callback = makeFunction(arena, std::nullopt, {player, markerNames, animationNames, builtins->numberType},
                                       {"player", "marker", "animation", "frame"}, {});
    const auto on = specializeFunction(arena, requiredMember(host.player, "on"), markerNames, callback);
    const auto off = specializeFunction(arena, requiredMember(host.player, "off"), markerNames);
    attachMagicFunction(on, std::make_shared<NameMethod>("marker"));
    attachMagicFunction(off, std::make_shared<NameMethod>("marker"));
    write(playerTable, "on", on);
    write(playerTable, "off", off);
    const auto child = specializeFunction(arena, requiredMember(host.player, "child"), childNames, std::nullopt,
                                         unionTypes(arena, builtins, std::move(childPlayers)));
    attachMagicFunction(child, std::make_shared<Child>());
    write(playerTable, "child", child);
    const auto makePlayer = specializeFunction(arena, requiredMember(host.sheet, "player"),
                                               tua_pool::nullable(arena, builtins, animationNames), std::nullopt, player);
    attachMagicFunction(makePlayer, std::make_shared<NameMethod>("animation"));
    write(sheetTable, "player", makePlayer);
    return sheet;
}

inline std::vector<AstExprFunction*> loopCallbacks(const AstExprCall& call)
{
    std::vector<AstExprFunction*> result;
    if (call.self || call.args.size != 1)
        return result;
    const auto animations = tableExpr(field(tableExpr(call.args.data[0]), "animations"));
    if (!animations || animations->items.size > kMaxEntries)
        return result;
    for (const auto& item : animations->items)
        if (auto value = field(tableExpr(item.value), "onLoop"))
            if (auto lambda = unwrapGroup(value)->as<AstExprFunction>())
                result.push_back(lambda);
    return result;
}

struct Constructor final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments, MagicFunctionOrderedArguments
{
    HostTypes host;
    TypeId loopCallback, signature;
    Constructor(GlobalTypes& globals, NotNull<BuiltinTypes> builtins) : host(globals),
        loopCallback(makeFunction(globals.globalTypes, std::nullopt, {host.animation, builtins->numberType},
                                  {"animation", "loops"}, {})),
        signature(makeFunction(globals.globalTypes, std::nullopt, {host.config}, {"config"}, {host.sheet})) {}

    OrderedArgumentHints orderedArguments(const FunctionCheckConstraint& call) const override
    {
        OrderedArgumentHints hints;
        const auto callbacks = loopCallbacks(*call.callSite);
        if (callbacks.empty() || callbacks.size() > 64)
            return hints;
        for (const auto* lambda : callbacks)
            if (const auto type = call.astTypes->find(lambda); type && tua_pool::rawLambda(*type))
                hints.contextual.push_back(follow(*type));
        if (hints.contextual.empty())
            return hints;
        const auto config = tableExpr(call.callSite->args.data[0]);
        const auto animations = tableExpr(field(config, "animations"));
        auto contextualTable = [&](AstExprTable* table) {
            if (auto type = call.astTypes->find(table); type && get<BlockedType>(follow(*type)))
                hints.contextual.push_back(follow(*type));
        };
        contextualTable(config);
        contextualTable(animations);
        for (const auto& item : config->items)
            if (unwrapGroup(item.value) != animations)
                hints.independent.push_back(item.value->location);
        for (const auto& item : animations->items)
        {
            auto row = tableExpr(item.value);
            auto callback = field(row, "onLoop");
            if (row && callback && unwrapGroup(callback)->is<AstExprFunction>())
            {
                contextualTable(row);
                for (const auto& option : row->items)
                    if (option.value != callback)
                        hints.independent.push_back(option.value->location);
            }
            else
                hints.independent.push_back(item.value->location);
        }
        return hints;
    }

    void expectedArguments(NotNull<ConstraintSolver> solver, NotNull<const Constraint> constraint,
                           const FunctionCheckConstraint& call, std::vector<TypeId>& expected) const override
    {
        if (!expected.empty())
            expected[0] = host.config;
        const auto callbacks = loopCallbacks(*call.callSite);
        const auto parameters = flatten(get<FunctionType>(loopCallback)->argTypes).first;
        for (auto lambda : callbacks)
        {
            const auto actual = call.astTypes->find(lambda);
            if (!actual)
                continue;
            auto raw = follow(*actual);
            if (auto generalization = tua_pool::rawLambda(raw))
                raw = follow(generalization->sourceType);
            const auto fn = get<FunctionType>(raw);
            if (!fn)
                continue;
            auto arguments = flatten(fn->argTypes).first;
            for (size_t i = 0; i < lambda->args.size && i < arguments.size() && i < parameters.size(); ++i)
            {
                auto parameter = follow(arguments[i]);
                if (!lambda->args.data[i]->annotation && get<FreeType>(parameter))
                    solver->bind(constraint, parameter, parameters[i]);
            }
            (*call.astExpectedTypes)[lambda] = loopCallback;
        }
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (tail || args.size() != 1 || context.callSite->self || context.callSite->args.size != 1)
            return false;
        const auto& module = *context.solver->module;
        const auto spec = Spec::read(context.callSite->args.data[0], module.root);
        if (!spec.qualified())
        {
            context.solver->reportError(GenericError{spec.reason}, context.callSite->args.data[0]->location);
            return false;
        }
        const auto result = makeSheet(*context.solver->arena, context.solver->builtinTypes, host,
                                      spec, module, args.front(), context.callSite->location);
        tua_ecs_spike::bindResult(context, result);
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (!context.callSite->self && context.callSite->args.size == 0)
            context.typechecker->reportError(GenericError{"spriteSheet expects one configuration table"}, context.callSite->location);
        if (tail || args.size() != 1 || context.callSite->self || context.callSite->args.size != 1)
            return false;
        auto& module = *context.typechecker->module;
        const auto spec = Spec::read(context.callSite->args.data[0], module.root);
        if (!spec.qualified())
            return false;
        tua_audio::ConfigCheck checker(context, "Sprite", "TL5004", true, host.sheet);
        checker.check(host.config, args.front(), spec.config, spec.config->location);
        for (const auto& entry : spec.children)
        {
            const auto initial = field(ownedLiteral(entry.value, module.root), "initial");
            if (!initial)
                continue;
            const auto sheet = actualChildSheet(module, entry, args.front());
            const auto factory = member(sheet, "player");
            if (!factory || !sheet || !hasTag(follow(*sheet), kSheet))
                continue;
            const auto fn = get<FunctionType>(follow(*factory));
            if (!fn)
                continue;
            const auto parameters = flatten(fn->argTypes).first;
            if (parameters.size() != 2)
                continue;
            if (auto name = literal(initial))
                context.typechecker->testIsSubtype(module.internalTypes.addType(SingletonType{StringSingleton{*name}}),
                                                   parameters[1], initial->location);
            else if (const auto actual = module.astTypes.find(unwrapGroup(initial)))
                context.typechecker->testIsSubtype(*actual, parameters[1], initial->location);
        }
        // Pinned optional dictionary compatibility rejects the owned local
        // record above. Every actual field was checked with upstream leaf
        // compatibility instead; all ordinary callback checks remain.
        return true;
    }
};

inline const Constructor* constructorHook(TypeId type)
{
    const auto fn = get<FunctionType>(follow(type));
    return fn && fn->magic ? dynamic_cast<const Constructor*>(fn->magic.get()) : nullptr;
}

inline void registerHooks(GlobalTypes& globals, NotNull<BuiltinTypes> builtins)
{
    const auto constructor = tua_ecs_spike::lookupHostBinding(globals, "spriteSheet");
    if (!constructor)
        return;
    attachMagicFunction(follow(*constructor), std::make_shared<Constructor>(globals, builtins));
}

inline std::optional<TypeId> editorSignature(const Module& module, const AstExprCall& call)
{
    const auto original = module.astOriginalCallTypes.find(call.func);
    if (original)
        if (const auto hook = constructorHook(*original))
            return hook->signature;
    return std::nullopt;
}

inline size_t restoreExpectedTypes(const SourceModule& source, Module& module)
{
    bool found = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
        if (constructorHook(type))
        {
            found = true;
            break;
        }
    if (!found)
        return 0;
    struct Visitor final : AstVisitor
    {
        Module& module;
        size_t restored = 0, budget = 4096;
        explicit Visitor(Module& module) : module(module) {}

        void options(AstExpr* expression, TypeId expected, const Constructor& hook, size_t depth = 0)
        {
            if (!expression || !budget || depth >= 32)
                return;
            --budget;
            expression = unwrapGroup(expression);
            module.astExpectedTypes[expression] = expected;
            ++restored;
            expected = follow(expected);
            if (auto alternative = tua_audio::soleRecordAlternative(expected))
                expected = *alternative;
            const auto record = get<TableType>(expected);
            if (!record || expected == hook.host.sheet)
                return;
            auto table = ownedLiteral(expression, module.root);
            if (!table)
                return;
            if (table != expression)
            {
                module.astExpectedTypes[table] = expected;
                ++restored;
            }
            for (const auto& item : table->items)
            {
                std::optional<TypeId> value;
                if (auto name = literal(item.key))
                    if (auto property = record->props.find(*name); property != record->props.end())
                        value = property->second.readTy;
                if (!value && record->indexer)
                {
                    if (item.key)
                        module.astExpectedTypes[item.key] = record->indexer->indexType;
                    value = record->indexer->indexResultType;
                }
                if (value)
                    options(item.value, *value, hook, depth + 1);
            }
            if (follow(expected) == follow(hook.host.animationConfig))
                if (auto loop = field(table, "onLoop"); loop && unwrapGroup(loop)->is<AstExprFunction>())
                    module.astExpectedTypes[unwrapGroup(loop)] = hook.loopCallback;
            if (auto childSheet = field(table, "sheet"); childSheet && record->props.count("initial"))
                if (auto initial = field(table, "initial"))
                    if (auto actual = module.astTypes.find(unwrapGroup(childSheet)))
                        if (auto factory = member(*actual, "player"))
                            if (auto fn = get<FunctionType>(follow(*factory)))
                            {
                                auto parameters = flatten(fn->argTypes).first;
                                if (parameters.size() == 2)
                                    module.astExpectedTypes[unwrapGroup(initial)] = parameters[1];
                            }
        }

        bool visit(AstExprCall* call) override
        {
            if (const auto original = module.astOriginalCallTypes.find(call->func))
                if (const auto hook = constructorHook(*original); hook && !call->self && call->args.size == 1)
                    options(call->args.data[0], hook->host.config, *hook);
            return budget > 0;
        }
    } visitor(module);
    source.root->visit(&visitor);
    return visitor.restored;
}

inline Json constructionFacts(const SourceModule& source, const Module& module)
{
    struct Visitor final : AstVisitor
    {
        const Module& module;
        Json output = Json::array();
        size_t remaining = 131072;
        std::set<AstExpr*> allowed;
        std::set<AstLocal*> aliases;
        std::vector<AstExpr*> values;
        std::vector<AstExprLocal*> locals;
        explicit Visitor(const Module& module) : module(module) {}

        bool constructorValue(AstExpr* expression) const
        {
            if (const auto actual = module.astTypes.find(unwrapGroup(expression)))
                return constructorHook(*actual) != nullptr;
            return false;
        }

        void unqualified(Location call, Location argument, bool parenthesized, const char* reason)
        {
            output.push_back({{"callSpan", span(call)}, {"argumentSpan", span(argument)},
                {"configSpan", span(argument)}, {"parenthesized", parenthesized},
                {"animationKeys", Json::array()}, {"childKeys", Json::array()}, {"markers", Json::array()},
                {"qualified", false}, {"reason", reason}});
        }

        bool visit(AstNode*) override { if (!remaining) return false; --remaining; return true; }
        bool visit(AstType*) override { return false; } // erased typeof expressions have no runtime constructor

        bool visit(AstStatLocal* statement) override
        {
            if (!visit(static_cast<AstNode*>(statement)))
                return false;
            if (statement->vars.size == 1 && statement->values.size == 1 &&
                !statement->vars.data[0]->annotation && constructorValue(statement->values.data[0]))
            {
                allowed.insert(unwrapGroup(statement->values.data[0]));
                aliases.insert(statement->vars.data[0]);
            }
            return true;
        }

        bool visit(AstExprGlobal* expression) override
        {
            if (!visit(static_cast<AstNode*>(expression)))
                return false;
            if (constructorValue(expression))
                values.push_back(expression);
            return true;
        }

        bool visit(AstExprLocal* expression) override
        {
            if (!visit(static_cast<AstNode*>(expression)))
                return false;
            if (constructorValue(expression))
                values.push_back(expression);
            locals.push_back(expression);
            return true;
        }

        bool visit(AstExprCall* call) override
        {
            if (!visit(static_cast<AstNode*>(call)))
                return false;
            const auto original = module.astOriginalCallTypes.find(call->func);
            if (!original || !constructorHook(*original))
                return true;
            allowed.insert(unwrapGroup(call->func));
            const auto argument = call->args.size == 1 ? call->args.data[0]->location : call->location;
            // Pinned parser end at closing token for parentheses, at the
            // sole argument for table/string sugar. Comments stay outside
            // argumentSpan.
            const bool parenthesized = argument.end < call->location.end;
            if (call->self || call->args.size != 1)
            {
                unqualified(call->location, argument, parenthesized, "spriteSheet expects one configuration table");
                return true;
            }
            const auto spec = Spec::read(call->args.data[0], module.root);
            Json fact{{"callSpan", span(call->location)}, {"argumentSpan", span(argument)},
                      {"parenthesized", parenthesized},
                      {"configSpan", span(spec.config ? spec.config->location : argument)},
                      {"animationKeys", Json::array()}, {"childKeys", Json::array()}, {"markers", Json::array()},
                      {"qualified", spec.qualified()}};
            if (!spec.qualified())
                fact["reason"] = spec.reason;
            for (const auto& entry : spec.animations)
                fact["animationKeys"].push_back({{"name", entry.name}, {"span", span(entry.location)}});
            for (const auto& entry : spec.children)
                fact["childKeys"].push_back({{"name", entry.name}, {"span", span(entry.location)}});
            for (const auto& marker : spec.markers)
                fact["markers"].push_back({{"name", marker.name}, {"animation", marker.animation}, {"span", span(marker.location)}});
            output.push_back(std::move(fact));
            return true;
        }

        void verifyOwnedAliases()
        {
            for (auto local : locals)
                if (aliases.count(local->local))
                    values.push_back(local);
            std::set<AstExpr*> rejected;
            for (auto expression : values)
                if (!allowed.count(expression) && rejected.insert(expression).second)
                    unqualified(expression->location, expression->location, false,
                        "spriteSheet constructor value escapes its source-owned calls");
            if (!remaining)
                unqualified(module.root->location, module.root->location, false,
                    "Sprite constructor ownership exceeds its source traversal bound");
        }
    } visitor(module);
    // Fast prefilter using actual checked bindings, including values that
    // escape rather than reach a constructor call.
    bool present = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
        if (constructorHook(type)) { present = true; break; }
    if (!present)
        for (const auto& [_, type] : module.astTypes)
            if (constructorHook(type)) { present = true; break; }
    if (!present)
        return Json::array();
    source.root->visit(&visitor);
    visitor.verifyOwnedAliases();
    return visitor.output;
}

// Literal operand occurrences are tied to actual specialized receiver
// origins, so adapters can join with the retained construction keys. No
// spelling-only match to user methods or unrelated sheets is possible.
inline Json nameUses(const SourceModule& source, const Module& module)
{
    bool present = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
        if (auto fn = get<FunctionType>(follow(type)); fn && fn->magic &&
            (dynamic_cast<const Constructor*>(fn->magic.get()) ||
             dynamic_cast<const NameMethod*>(fn->magic.get()) ||
             dynamic_cast<const Child*>(fn->magic.get())))
        {
            present = true;
            break;
        }
    if (!present)
        return Json::array();
    struct Visitor final : AstVisitor
    {
        const Module& module;
        Json output = Json::array();
        size_t remaining = 131072;
        explicit Visitor(const Module& module) : module(module) {}
        bool visit(AstNode*) override { if (!remaining) return false; --remaining; return true; }
        void add(TypeId owner, AstExpr* expression, const char* kind)
        {
            const auto table = get<TableType>(follow(owner));
            if (!table || (!hasTag(follow(owner), kSheet) && !hasTag(follow(owner), kPlayer)))
                return;
            if (auto value = literal(expression))
                try
                {
                    (void)Json(*value).dump();
                    output.push_back({{"name", *value}, {"kind", kind}, {"span", span(expression->location)},
                                      {"ownerModule", table->definitionModuleName}, {"ownerSpan", span(table->definitionLocation)}});
                }
                catch (const Json::type_error&) {}
        }
        bool visit(AstExprCall* call) override
        {
            if (!visit(static_cast<AstNode*>(call)))
                return false;
            const auto original = module.astOriginalCallTypes.find(call->func);
            if (!original)
                return true;
            const char* kind = nullptr;
            if (auto fn = get<FunctionType>(follow(*original)); fn && fn->magic)
            {
                if (auto named = dynamic_cast<const NameMethod*>(fn->magic.get()))
                    kind = named->kind;
                else if (dynamic_cast<const Child*>(fn->magic.get()))
                    kind = "child";
            }
            if (kind)
            {
                AstExpr* receiver = nullptr;
                const size_t index = call->self ? 0 : 1;
                if (call->self)
                {
                    if (auto member = call->func->as<AstExprIndexName>())
                        receiver = member->expr;
                }
                else if (call->args.size)
                    receiver = call->args.data[0];
                if (receiver && index < call->args.size)
                    if (const auto owner = module.astTypes.find(unwrapGroup(receiver)))
                        add(*owner, call->args.data[index], kind);
            }
            if (constructorHook(*original) && !call->self && call->args.size == 1)
            {
                const auto spec = Spec::read(call->args.data[0], module.root);
                if (spec.qualified())
                    if (auto config = module.astTypes.find(unwrapGroup(call->args.data[0])))
                        for (const auto& entry : spec.children)
                            if (auto initial = field(ownedLiteral(entry.value, module.root), "initial"))
                                if (auto owner = actualChildSheet(module, entry, *config))
                                    add(*owner, initial, "animation");
            }
            return true;
        }
    } visitor(module);
    source.root->visit(&visitor);
    return visitor.output;
}
} // namespace tua_sprite
