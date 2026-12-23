#pragma once

// Source-static Baton control/pair names are domain facts. Ordinary
// expression types, overload resolution, callback-free method packs and
// the checked project remain owned by the single upstream Frontend.
#include <Luau/GlobalTypes.h>
#include <Luau/TypeUtils.h>
#include "ecs_magic.hpp"
#include "pool_magic.hpp"
#include <map>
#include <set>
#include <cmath>
#include <charconv>
#include <functional>
#include <string_view>

namespace tua_input
{
using namespace Luau;
inline constexpr const char* kInput = "tua/input";
inline constexpr size_t kMaxNames = 1024;

inline AstExprTable* tableExpr(AstExpr* expression)
{
    return expression ? unwrapGroup(expression)->as<AstExprTable>() : nullptr;
}

inline std::optional<std::string> literal(AstExpr* expression)
{
    return expression ? tua_ecs_spike::literal(unwrapGroup(expression)) : std::nullopt;
}

inline AstExpr* field(AstExprTable* table, const char* name)
{
    AstExpr* result = nullptr;
    if (table)
        for (const auto& item : table->items)
            if (literal(item.key) == std::optional<std::string>{name})
                result = item.value;
    return result;
}

inline AstExprTable* config(const AstExprCall& call)
{
    return !call.self && call.args.size == 1 ? tableExpr(call.args.data[0]) : nullptr;
}

struct Spec
{
    std::map<std::string, Location> controls;
    std::map<std::string, Location> pairs;
    bool exact = true;
    bool controlsExact = true;
    bool exceeded = false;
    static Spec read(AstExprTable* config)
    {
        Spec spec;
        if (!config)
        {
            spec.exact = spec.controlsExact = false;
            return spec;
        }
        auto names = [&](AstExpr* expression, auto& output, bool optional) {
            if (!expression || unwrapGroup(expression)->is<AstExprConstantNil>())
            {
                if (!optional)
                    spec.exact = false;
                return;
            }
            auto table = tableExpr(expression);
            if (!table)
            {
                spec.exact = false;
                return;
            }
            if (table->items.size > kMaxNames)
            {
                spec.exceeded = true;
                return;
            }
            for (const auto& item : table->items)
                if (auto name = literal(item.key))
                    output[*name] = item.key->location;
                else
                    spec.exact = false;
        };
        names(field(config, "controls"), spec.controls, false);
        spec.controlsExact = spec.exact;
        names(field(config, "pairs"), spec.pairs, true);
        return spec;
    }
};

inline TypeId unionNames(TypeArena& arena, NotNull<BuiltinTypes> builtins, const std::map<std::string, Location>& names)
{
    if (names.empty())
        return builtins->neverType;
    std::vector<TypeId> types;
    for (const auto& [name, _] : names)
        types.push_back(arena.addType(SingletonType{StringSingleton{name}}));
    return types.size() == 1 ? types.front() : arena.addType(UnionType{std::move(types)});
}

inline TypeId namedTable(TypeArena& arena, NotNull<BuiltinTypes> builtins,
                         const std::map<std::string, Location>& names, TypeId value, ModuleName module, Location location)
{
    TableType::Props fields;
    for (const auto& [name, origin] : names)
    {
        auto property = Property::rw(value);
        property.location = origin;
        fields.emplace(name, std::move(property));
    }
    auto result = arena.addType(TableType{std::move(fields), std::nullopt, TypeLevel{}, TableState::Sealed});
    auto table = getMutable<TableType>(result);
    table->definitionModuleName = std::move(module);
    table->definitionLocation = location;
    return result;
}

inline bool contains(TypeId type, std::string_view value)
{
    type = follow(type);
    if (const auto singleton = get<SingletonType>(type))
        if (const auto string = get<StringSingleton>(singleton))
            return string->value == value;
    if (const auto alternatives = get<UnionType>(type))
        for (auto part : alternatives->options)
            if (contains(part, value))
                return true;
    return false;
}

// The pinned ordinary intersection-overload solver does not push singleton
// context into a literal when the overload parameters overlap. This
// trusted read operation uses the actual resolved receiver name TypeIds,
// while ordinary name/arity checking still applies to its one signature.
struct Read final : tua_ecs_spike::NewSolverMagic
{
    static std::pair<bool, bool> classes(TypeId name, TypeId controls, TypeId pairs, size_t depth = 0)
    {
        if (depth > 16)
            return {true, true};
        name = follow(name);
        if (auto singleton = get<SingletonType>(name))
            if (auto text = get<StringSingleton>(singleton))
                return {contains(controls, text->value), contains(pairs, text->value)};
        if (auto alternatives = get<UnionType>(name))
        {
            std::pair<bool, bool> result{false, false};
            for (auto part : alternatives->options)
            {
                auto value = classes(part, controls, pairs, depth + 1);
                result.first |= value.first;
                result.second |= value.second;
            }
            return result;
        }
        return {!get<NeverType>(follow(controls)), !get<NeverType>(follow(pairs))};
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (tail || args.size() != 2)
            return false;
        const auto receiver = follow(args.front());
        const auto player = get<TableType>(receiver);
        if (!player || !hasTag(receiver, kInput) || player->instantiatedTypeParams.size() < 4)
            return false;
        const auto controls = player->instantiatedTypeParams[0];
        const auto pairs = player->instantiatedTypeParams[1];
        const size_t sourceIndex = context.callSite->self ? 0 : 1;
        if (sourceIndex >= context.callSite->args.size)
            return false;
        auto shape = classes(args[1], controls, pairs);
        if (const auto name = literal(context.callSite->args.data[sourceIndex]))
            shape = {contains(controls, *name), contains(pairs, *name)};
        if (!shape.first && !shape.second)
            return false; // actual invalid name is rejected by ordinary signature
        auto& arena = *context.solver->arena;
        auto builtins = context.solver->builtinTypes;
        std::vector<TypeId> results{builtins->numberType};
        if (shape.second)
            results.push_back(shape.first ? tua_pool::nullable(arena, builtins, builtins->numberType) : builtins->numberType);
        asMutable(context.result)->ty.emplace<BoundTypePack>(arena.addTypePack(std::move(results)));
        return true;
    }
};

inline bool isRead(TypeId type)
{
    const auto function = get<FunctionType>(follow(type));
    return function && function->magic && dynamic_cast<const Read*>(function->magic.get());
}

// Actual generated signature variants for the upstream editor signature
// formatter. The native call itself uses the precise read hook above.
inline std::optional<TypeId> editorReadSignature(const Module& module, const AstExprCall& call)
{
    const auto original = module.astOriginalCallTypes.find(call.func);
    if (!original || !isRead(*original))
        return std::nullopt;
    AstExpr* receiver = nullptr;
    if (call.self)
    {
        if (auto member = call.func->as<AstExprIndexName>())
            receiver = member->expr;
    }
    else if (call.args.size)
        receiver = call.args.data[0];
    if (receiver)
        if (const auto type = module.astTypes.find(unwrapGroup(receiver)))
            if (const auto table = get<TableType>(follow(*type)); table && hasTag(follow(*type), kInput) && table->instantiatedTypeParams.size() == 5)
                return table->instantiatedTypeParams[4];
    return std::nullopt;
}

inline TypeId makePlayer(TypeArena& arena, NotNull<BuiltinTypes> builtins, const Spec& spec,
                         TypeId joystick, TypeId suggestions, TypeId device, ModuleName module, Location location)
{
    const auto controls = unionNames(arena, builtins, spec.controls);
    const auto pairs = unionNames(arena, builtins, spec.pairs);
    auto all = spec.controls;
    all.insert(spec.pairs.begin(), spec.pairs.end());
    const auto names = unionNames(arena, builtins, all);
    auto player = arena.addType(TableType{{}, std::nullopt, TypeLevel{}, TableState::Sealed});
    auto table = getMutable<TableType>(player);
    table->definitionLocation = location;
    table->definitionModuleName = module;
    table->instantiatedTypeParams = {controls, pairs, names, suggestions};
    attachTag(player, kInput);
    const auto array = [&](TypeId value) {
        return arena.addType(TableType{{}, TableIndexer{builtins->numberType, value}, TypeLevel{}, TableState::Sealed});
    };
    auto config = arena.addType(TableType{
        {{"controls", Property::rw(namedTable(arena, builtins, spec.controls, array(builtins->stringType), module, location))},
         {"pairs", Property::rw(namedTable(arena, builtins, spec.pairs, array(controls), module, location))},
         {"joystick", Property::rw(tua_pool::nullable(arena, builtins, joystick))},
         {"deadzone", Property::rw(builtins->numberType)},
         {"squareDeadzone", Property::rw(builtins->booleanType)},
         {"pointer", Property::rw(builtins->booleanType)}},
        std::nullopt, TypeLevel{}, TableState::Sealed});
    table->props.emplace("config", Property::rw(config));
    table->props.emplace("update", Property::rw(makeFunction(arena, player, {}, {})));
    const auto scancode = tua_pool::nullable(arena, builtins, builtins->stringType);
    const auto repeated = tua_pool::nullable(arena, builtins, builtins->booleanType);
    table->props.emplace("keypressed", Property::rw(makeFunction(arena, player,
        {builtins->stringType, scancode, repeated}, {"key", "scancode", "repeated"}, {})));
    table->props.emplace("keyreleased", Property::rw(makeFunction(arena, player,
        {builtins->stringType, scancode}, {"key", "scancode"}, {})));
    for (const auto* name : {"mousepressed", "mousereleased"})
        table->props.emplace(name, Property::rw(makeFunction(arena, player, {builtins->numberType}, {"button"}, {})));
    for (const auto* name : {"gamepadpressed", "gamepadreleased"})
        table->props.emplace(name, Property::rw(makeFunction(arena, player,
            {joystick, builtins->stringType}, {"joystick", "button"}, {})));
    for (const auto* name : {"joystickpressed", "joystickreleased"})
        table->props.emplace(name, Property::rw(makeFunction(arena, player,
            {joystick, builtins->numberType}, {"joystick", "button"}, {})));
    table->props.emplace("wheelmoved", Property::rw(makeFunction(arena, player,
        {builtins->numberType, builtins->numberType}, {"x", "y"}, {})));
    for (const auto* name : {"attach", "detach"})
        table->props.emplace(name, Property::rw(makeFunction(arena, player, {}, {})));
    std::vector<TypeId> reads;
    if (!spec.controls.empty() || spec.pairs.empty())
        reads.push_back(makeFunction(arena, player, {controls}, {"name"}, {builtins->numberType}));
    if (!spec.pairs.empty())
        reads.push_back(makeFunction(arena, player, {pairs}, {"name"}, {builtins->numberType, builtins->numberType}));
    if (!spec.controls.empty() && !spec.pairs.empty())
        reads.push_back(makeFunction(arena, player, {names}, {"name"},
            {builtins->numberType, tua_pool::nullable(arena, builtins, builtins->numberType)}));
    const auto signature = reads.size() == 1 ? reads.front() : arena.addType(IntersectionType{std::move(reads)});
    table->instantiatedTypeParams.push_back(signature);
    const auto get = spec.pairs.empty()
        ? makeFunction(arena, player, {names}, {"name"}, {builtins->numberType})
        : spec.controls.empty()
            ? makeFunction(arena, player, {names}, {"name"}, {builtins->numberType, builtins->numberType})
            : makeFunction(arena, player, {names}, {"name"},
                {builtins->numberType, tua_pool::nullable(arena, builtins, builtins->numberType)});
    attachMagicFunction(get, std::make_shared<Read>());
    table->props.emplace("get", Property::rw(get));
    table->props.emplace("getRaw", Property::rw(get));
    for (const auto* name : {"down", "pressed", "released"})
        table->props.emplace(name, Property::rw(makeFunction(arena, player, {names}, {"name"}, {builtins->booleanType})));
    table->props.emplace("getActiveDevice", Property::rw(makeFunction(arena, player, {}, {device})));
    for (const auto* name : {"pointer", "pointerDelta", "wheelDelta"})
        table->props.emplace(name, Property::rw(makeFunction(arena, player, {}, {builtins->numberType, builtins->numberType})));
    return player;
}


inline bool positiveInteger(std::string_view value)
{
    if (!value.empty() && value.front() == '+')
        value.remove_prefix(1);
    if (value.empty())
        return false;
    uint32_t number = 0;
    const auto result = std::from_chars(value.data(), value.data() + value.size(), number);
    return !value.empty() && result.ec == std::errc{} && result.ptr == value.data() + value.size() && number > 0;
}

struct SourceEnums
{
    TypeId key;
    TypeId scancode;
    TypeId axis;
    TypeId button;
    TypeId hat;
    bool valid(std::string_view source) const
    {
        const auto colon = source.find(':');
        if (colon == source.npos || colon == 0 || colon + 1 == source.size())
            return false;
        auto kind = source.substr(0, colon);
        auto value = source.substr(colon + 1);
        if (kind == "key") return contains(key, value);
        if (kind == "sc") return contains(scancode, value);
        if (kind == "mouse") return positiveInteger(value);
        if (kind == "wheel") return value == "up" || value == "down" || value == "left" || value == "right";
        if (kind == "axis")
            return value.size() > 1 && (value.back() == '+' || value.back() == '-') &&
                (positiveInteger(value.substr(0, value.size() - 1)) || contains(axis, value.substr(0, value.size() - 1)));
        if (kind == "button") return positiveInteger(value) || contains(button, value);
        if (kind == "hat")
            return value.size() > 1 && positiveInteger(value.substr(0, 1)) && contains(hat, value.substr(1));
        return false;
    }
};

inline std::optional<double> numberLiteral(AstExpr* expression)
{
    if (!expression)
        return std::nullopt;
    expression = unwrapGroup(expression);
    if (auto value = expression->as<AstExprConstantNumber>())
        return value->value;
    if (auto unary = expression->as<AstExprUnary>(); unary && unary->op == AstExprUnary::Minus)
        if (auto value = unwrapGroup(unary->expr)->as<AstExprConstantNumber>())
            return -value->value;
    return std::nullopt;
}

struct Constructor final : tua_ecs_spike::NewSolverMagic
{
    TypeId base;
    TypeId joystick;
    TypeId suggestions;
    TypeId device;
    TypeId configType;
    TypeId signature;
    SourceEnums enums;
    Constructor(TypeId base, TypeId joystick, TypeId suggestions, TypeId device, TypeId configType, TypeId signature, SourceEnums enums)
        : base(base), joystick(joystick), suggestions(suggestions), device(device), configType(configType), signature(signature), enums(enums) {}

    bool infer(const MagicFunctionCallContext& context) override
    {
        auto spec = Spec::read(config(*context.callSite));
        if (spec.exceeded)
        {
            context.solver->reportError(GenericError{"Input configuration exceeds its static name qualification bound"}, context.callSite->location);
            return false;
        }
        auto result = spec.exact ? makePlayer(*context.solver->arena, context.solver->builtinTypes,
            spec, joystick, suggestions, device, context.solver->module->name, context.callSite->location) : base;
        tua_ecs_spike::bindResult(context, result);
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (context.callSite->self || tail || args.size() != 1 || context.callSite->args.size != 1)
            return false;
        const auto spec = Spec::read(config(*context.callSite));
        if (spec.exceeded)
            return false; // infer already reports this explicit bound
        auto& module = *context.typechecker->module;
        auto builtins = context.builtinTypes;
        auto source = context.callSite->args.data[0];
        auto table = tableExpr(source);
        auto actual = [&](AstExpr* e, TypeId fallback) {
            if (e)
                if (const auto type = module.astTypes.find(unwrapGroup(e)))
                    return follow(*type);
            return follow(fallback);
        };
        auto report = [&](std::string message, Location location) {
            context.typechecker->reportError(tua_domain_diagnostics::error("TL5008", message), location);
        };
        auto dynamic = [](TypeId type) {
            return get<AnyType>(follow(type)) || get<ErrorType>(follow(type));
        };
        const auto actualConfig = actual(source, args.front());
        if (!get<TableType>(actualConfig) && !get<UnionType>(actualConfig))
            return false; // upstream ordinary config/arity checks
        size_t budget = 4096;
        auto validateValue = [&](std::string_view value, bool pair, Location loc) {
            if (pair && spec.controlsExact && !spec.controls.count(std::string(value)))
                report("Input pair references unknown control '" + std::string(value) + "'", loc);
            if (!pair && !enums.valid(value))
                report("Invalid Baton source '" + std::string(value) + "'", loc);
        };
        std::function<void(TypeId, bool, Location)> validateType;
        validateType = [&](TypeId type, bool pair, Location loc) {
            if (!budget)
            {
                report("Input configuration exceeds its static value qualification bound", loc);
                return;
            }
            --budget;
            type = follow(type);
            if (auto singleton = get<SingletonType>(type))
                if (auto string = get<StringSingleton>(singleton))
                {
                    validateValue(string->value, pair, loc);
                    return;
                }
            if (auto alternatives = get<UnionType>(type))
            {
                for (auto part : alternatives->options)
                    validateType(part, pair, loc);
                return;
            }
            context.typechecker->testIsSubtype(type, builtins->stringType, loc);
        };
        std::function<void(TypeId, AstExpr*, bool, Location)> array;
        array = [&](TypeId type, AstExpr* expression, bool pair, Location location) {
            if (!budget)
            {
                report("Input configuration exceeds its static value qualification bound", location);
                return;
            }
            --budget;
            type = follow(type);
            if (dynamic(type) || (!expression && isNil(type)))
                return;
            if (const auto alternatives = get<UnionType>(type))
            {
                for (auto option : alternatives->options)
                    array(option, nullptr, pair, location);
                return;
            }
            const auto row = get<TableType>(type);
            if (!row)
            {
                report(pair ? "Input pair needs a control array" : "Input control sources need an array", location);
                return;
            }
            if (const auto literalArray = tableExpr(expression))
            {
                if (literalArray->items.size > budget / 2)
                {
                    report("Input array exceeds its static value qualification bound", location);
                    return;
                }
                if (pair && literalArray->items.size != 4)
                    report("Input pair requires exactly four controls in left, right, up, down order", location);
                size_t listIndex = 0;
                std::set<double> keys;
                bool known = true;
                for (const auto& item : literalArray->items)
                {
                    auto index = item.kind == AstExprTable::Item::List ? std::optional<double>{double(++listIndex)} : numberLiteral(item.key);
                    if (index)
                    {
                        if (!std::isfinite(*index) || *index < 1 || std::floor(*index) != *index)
                            report("Input source/pair array needs positive integer keys", item.key ? item.key->location : item.value->location);
                        else
                            keys.insert(*index);
                    }
                    else
                    {
                        known = false;
                        if (item.key)
                            if (const auto type = module.astTypes.find(item.key))
                                context.typechecker->testIsSubtype(*type, builtins->numberType, item.key->location);
                    }
                    if (const auto value = literal(item.value))
                        validateValue(*value, pair, item.value->location);
                    else if (auto type = module.astTypes.find(item.value))
                        validateType(*type, pair, item.value->location);
                    if (!budget)
                        break;
                    --budget;
                }
                if (known && !keys.empty() && *keys.rbegin() != double(keys.size()))
                    report("Input source/pair array must be dense", location);
                if (pair && known && literalArray->items.size == 4 && keys.size() != 4)
                    report("Input pair requires exactly four controls in left, right, up, down order", location);
            }
            else
            {
                if (!row->props.empty())
                    report("Input source/pair values must be arrays", location);
                if (row->indexer)
                {
                    context.typechecker->testIsSubtype(row->indexer->indexType, builtins->numberType, location);
                    validateType(row->indexer->indexResultType, pair, location);
                }
            }
        };
        size_t configBudget = 64;
        std::function<void(TypeId, AstExprTable*, Location)> validateConfig;
        validateConfig = [&](TypeId actualConfig, AstExprTable* table, Location configLocation) {
            if (!configBudget)
            {
                report("Input configuration exceeds its static record qualification bound", configLocation);
                return;
            }
            --configBudget;
            actualConfig = follow(actualConfig);
            if (dynamic(actualConfig))
                return;
            if (const auto alternatives = get<UnionType>(actualConfig))
            {
                for (auto part : alternatives->options)
                    validateConfig(part, nullptr, configLocation);
                return;
            }
            if (!get<TableType>(actualConfig))
            {
                report("Input expects a configuration table", configLocation);
                return;
            }
            for (const auto& [name, pair] : {std::pair{"controls", false}, {"pairs", true}})
            {
                const auto operand = tua_pool::property(actualConfig, name);
                auto expression = field(table, name);
                const auto where = expression ? expression->location : configLocation;
                if (!operand || isNil(*operand))
                {
                    if (!pair)
                        report("Input config requires a controls table", where);
                    continue;
                }
                auto type = actual(expression, *operand);
                if (dynamic(type))
                    continue;
                if (auto literalMap = tableExpr(expression))
                {
                    for (const auto& item : literalMap->items)
                    {
                        if (!budget)
                        {
                            report("Input configuration exceeds its static value qualification bound", where);
                            break;
                        }
                        const auto key = literal(item.key);
                        if (!key && item.key)
                        {
                            if (auto type = module.astTypes.find(item.key))
                                context.typechecker->testIsSubtype(*type, builtins->stringType, item.key->location);
                        }
                        else if (!key)
                            report("Input config names must be string keys", item.value->location);
                        if (pair && key && spec.controls.count(*key))
                            report("Input name '" + *key + "' cannot be both a control and a pair", item.key->location);
                        if (const auto value = module.astTypes.find(unwrapGroup(item.value)))
                            array(*value, item.value, pair, item.value->location);
                    }
                }
                else
                {
                    std::vector<TypeId> maps{type};
                    for (size_t i = 0; i < maps.size() && i < 64; ++i)
                    {
                        auto current = follow(maps[i]);
                        if (dynamic(current) || (pair && isNil(current)))
                            continue;
                        if (const auto alternatives = get<UnionType>(current))
                            maps.insert(maps.end(), alternatives->options.begin(), alternatives->options.end());
                        else if (auto map = get<TableType>(current))
                        {
                            for (const auto& [key, property] : map->props)
                            {
                                if (!budget)
                                {
                                    report("Input configuration exceeds its static value qualification bound", where);
                                    break;
                                }
                                if (property.readTy)
                                    array(*property.readTy, nullptr, pair, where);
                            }
                            if (map->indexer)
                            {
                                context.typechecker->testIsSubtype(map->indexer->indexType, builtins->stringType, where);
                                array(map->indexer->indexResultType, nullptr, pair, where);
                            }
                        }
                        else
                            report("Input controls/pairs need a table", where);
                    }
                    if (maps.size() > 64)
                        report("Input configuration exceeds its static map qualification bound", where);
                }
            }
            for (const auto* name : {"joystick", "deadzone", "squareDeadzone", "pointer"})
                if (const auto value = tua_pool::property(actualConfig, name))
                {
                    const auto expected = tua_pool::property(configType, name);
                    const auto expression = field(table, name);
                    if (expected)
                        context.typechecker->testIsSubtype(actual(expression, *value), *expected,
                            expression ? expression->location : configLocation);
                }
        };
        validateConfig(actualConfig, table, source->location);
        if (auto value = numberLiteral(field(table, "deadzone")); value && !(*value >= 0 && *value <= 1))
            report("Input deadzone must be between 0 and 1", field(table, "deadzone")->location);
        return false; // ordinary fixed option/receiver types also checked
    }
};

inline const Constructor* constructorHook(TypeId type)
{
    const auto function = get<FunctionType>(follow(type));
    return function && function->magic ? dynamic_cast<const Constructor*>(function->magic.get()) : nullptr;
}

inline std::optional<TypeId> editorSignature(const Module& module, const AstExprCall& call)
{
    if (const auto original = module.astOriginalCallTypes.find(call.func))
        if (const auto hook = constructorHook(*original))
            return hook->signature;
    return editorReadSignature(module, call);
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
    // These are actual trusted catalog TypeIds and actual inferred player
    // name TypeIds. Finite source suggestions do not limit the ordinary
    // InputSource string contract (numeric sources are unbounded).
    struct Visitor final : AstVisitor
    {
        Module& module;
        size_t restored = 0;
        explicit Visitor(Module& module): module(module) {}
        bool visit(AstType*) override { return true; }
        bool visit(AstExprCall* call) override
        {
            const auto original = module.astOriginalCallTypes.find(call->func);
            const auto hook = original ? constructorHook(*original) : nullptr;
            auto options = config(*call);
            if (!hook || !options)
                return true;
            module.astExpectedTypes[options] = hook->configType;
            std::optional<TypeId> actual;
            if (const auto type = module.astTypes.find(call))
                actual = *type;
            if (!actual || !hasTag(follow(*actual), kInput))
                if (const auto pack = module.astTypePacks.find(call))
                {
                    const auto values = flatten(*pack).first;
                    if (!values.empty())
                        actual = values.front();
                }
            std::optional<TypeId> controlNames;
            if (actual)
                if (const auto player = get<TableType>(follow(*actual)); player && hasTag(follow(*actual), kInput) &&
                    player->instantiatedTypeParams.size() == 5)
                    controlNames = player->instantiatedTypeParams[0];
            size_t remaining = 4096;
            for (const auto& [name, expected] : {std::pair{"controls", std::optional<TypeId>{hook->suggestions}}, {"pairs", controlNames}})
            {
                if (!expected)
                    continue;
                if (auto map = tableExpr(field(options, name)); map && map->items.size <= kMaxNames)
                    for (const auto& entry : map->items)
                        if (auto row = tableExpr(entry.value); row && row->items.size <= 4096)
                            for (const auto& value : row->items)
                            {
                                if (!remaining)
                                    return true;
                                --remaining;
                                if (unwrapGroup(value.value)->is<AstExprConstantString>())
                                {
                                    module.astExpectedTypes[unwrapGroup(value.value)] = *expected;
                                    ++restored;
                                }
                            }
            }
            return true;
        }
    } visitor(module);
    source.root->visit(&visitor);
    return visitor.restored;
}

inline void registerHooks(GlobalTypes& globals)
{
    const auto function = tua_ecs_spike::lookupHostBinding(globals, "input");
    if (!function)
        return;
    auto type = [&](const char* name) {
        const auto alias = globals.globalScope->lookupType(name);
        if (!alias)
            throw std::runtime_error(std::string("Missing trusted Input alias ") + name);
        return alias->type;
    };
    attachMagicFunction(*function, std::make_shared<Constructor>(type("Input"), type("TuaInputJoystick"),
        type("TuaInputSourceSuggestions"), type("InputDevice"), type("InputConfig"), type("TuaInputConstructorSignature"), SourceEnums{type("TuaInputKey"), type("TuaInputScancode"),
            type("TuaInputAxis"), type("TuaInputButton"), type("TuaInputHat")}));
}
} // namespace tua_input
