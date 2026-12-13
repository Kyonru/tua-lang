#pragma once

// Trusted source/configuration relations for the bundled audio factory.
// All ordinary expression types come from the retained upstream Frontend.
#include "ecs_magic.hpp"
#include "pool_magic.hpp"
#include "input_magic.hpp"

namespace tua_audio
{
using namespace Luau;
using tua_input::field;
using tua_input::literal;
using tua_input::tableExpr;
using Names = std::map<std::string, Location>;
inline constexpr size_t kMaxNames = 1024;

// Recover a source-static table from an exact local binding. Other uses
// disqualify it unless the caller proves they preserve the relevant data.
inline AstExprTable* ownedLiteral(AstExpr* source, AstStatBlock* root,
    const std::function<AstExpr*(AstNode*)>& preservingUse = {})
{
    if (auto table = tableExpr(source))
        return table;
    if (!source || !root)
        return nullptr;
    auto variable = unwrapGroup(source)->as<AstExprLocal>();
    if (!variable)
        return nullptr;
    struct Visitor final : AstVisitor
    {
        const AstExprLocal* original;
        AstLocal* binding;
        const std::function<AstExpr*(AstNode*)>& preservingUse;
        std::set<const AstExprLocal*> preserved;
        AstExprTable* initializer = nullptr;
        size_t references = 0;
        size_t budget = 131072;
        Visitor(const AstExprLocal* original, const std::function<AstExpr*(AstNode*)>& preservingUse)
            : original(original), binding(original->local), preservingUse(preservingUse) {}
        bool visit(AstNode* node) override
        {
            if (!budget)
                return false;
            --budget;
            if (preservingUse)
                if (auto use = preservingUse(node))
                    if (auto local = unwrapGroup(use)->as<AstExprLocal>(); local && local->local == binding)
                        preserved.insert(local);
            return references < 2;
        }
        bool visit(AstStatLocal* statement) override
        {
            if (!visit(static_cast<AstNode*>(statement)))
                return false;
            if (statement->vars.size == 1 && statement->values.size == 1 && statement->vars.data[0] == binding)
                initializer = tableExpr(statement->values.data[0]);
            return true;
        }
        bool visit(AstExprLocal* expression) override
        {
            if (!visit(static_cast<AstNode*>(expression)))
                return false;
            if (expression->local == binding && (expression == original || !preserved.count(expression)))
                ++references;
            return true;
        }
    } visitor(variable, preservingUse);
    root->visit(&visitor);
    return visitor.budget && visitor.references == 1 ? visitor.initializer : nullptr;
}

struct NameSet
{
    Names keys;
    bool exact = true;
};

struct Spec
{
    NameSet buses, cues, effects, scenes, layers;
    bool exceeded = false;

    static Spec read(AstExprTable* config, std::optional<TypeId> resolved = std::nullopt)
    {
        Spec spec;
        size_t budget = kMaxNames;
        auto member = [](std::optional<TypeId> record, const char* name) -> std::optional<TypeId> {
            return record ? tua_pool::property(*record, name) : std::nullopt;
        };
        auto names = [&](AstExpr* expression, std::optional<TypeId> actual, NameSet& result) {
            if (expression && unwrapGroup(expression)->is<AstExprConstantNil>())
                return;
            if (auto table = tableExpr(expression))
            {
                if (table->items.size > budget)
                {
                    spec.exceeded = true;
                    return;
                }
                budget -= table->items.size;
                for (const auto& item : table->items)
                    if (auto key = literal(item.key))
                        result.keys.emplace(*key, item.key->location);
                    else
                        result.exact = false;
            }
            else if (actual)
            {
                // A computed/imported record can still have actual finite
                // upstream keys. A genuine indexer/open type is dynamic,
                // rather than pretending that its known fields are exhaustive.
                if (const auto record = get<TableType>(follow(*actual)); record && !record->indexer && record->state != TableState::Free)
                {
                    if (record->props.size() > budget)
                    {
                        spec.exceeded = true;
                        return;
                    }
                    budget -= record->props.size();
                    for (const auto& [name, property] : record->props)
                        if (property.readTy)
                            result.keys.emplace(name, property.location.value_or(Location{}));
                }
                else if (!isNil(follow(*actual)))
                    result.exact = false;
            }
            else if (expression || (!config && (!resolved || !get<TableType>(follow(*resolved)))))
                result.exact = false;
        };
        names(field(config, "buses"), member(resolved, "buses"), spec.buses);
        // The runtime always creates master even if omitted.
        spec.buses.keys.emplace("master", config ? config->location : Location{});
        names(field(config, "cues"), member(resolved, "cues"), spec.cues);
        names(field(config, "effects"), member(resolved, "effects"), spec.effects);
        const auto actualMusic = member(resolved, "music");
        names(field(config, "music"), actualMusic, spec.scenes);
        spec.layers.exact = spec.scenes.exact;
        if (const auto music = tableExpr(field(config, "music")))
        {
            for (const auto& item : music->items)
            {
                auto name = literal(item.key);
                const auto actualScene = name && actualMusic ? tua_pool::property(*actualMusic, name->c_str()) : std::nullopt;
                if (const auto scene = tableExpr(item.value))
                    names(field(scene, "layers"), member(actualScene, "layers"), spec.layers);
                else if (actualScene)
                    names(nullptr, member(actualScene, "layers"), spec.layers);
                else
                    spec.layers.exact = false;
            }
        }
        else if (actualMusic)
        {
            if (const auto music = get<TableType>(follow(*actualMusic)))
                for (const auto& [_, scene] : music->props)
                    if (scene.readTy)
                        names(nullptr, member(scene.readTy, "layers"), spec.layers);
        }
        return spec;
    }
};

inline TypeId nameType(TypeArena& arena, NotNull<BuiltinTypes> builtins, const NameSet& names)
{
    return names.exact ? tua_input::unionNames(arena, builtins, names.keys) : builtins->stringType;
}

inline TypeId hostType(GlobalTypes& globals, const char* name)
{
    const auto alias = globals.globalScope->lookupType(name);
    if (!alias)
        throw std::runtime_error(std::string("Missing trusted audio contract ") + name);
    return follow(alias->type);
}

struct EventHook final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments
{
    std::map<std::string, TypeId> payloads;
    std::map<std::string, TypeId> callbacks;
    TypeId broadCallback;
    NotNull<BuiltinTypes> builtins;

    EventHook(TypeArena& arena, NotNull<BuiltinTypes> builtins, std::map<std::string, TypeId> payloads, TypeId broad)
        : payloads(std::move(payloads)),
          broadCallback(makeFunction(arena, std::nullopt, {broad}, {"event"}, {})),
          builtins(builtins)
    {
        for (const auto& [name, payload] : this->payloads)
            callbacks.emplace(name, makeFunction(arena, std::nullopt, {payload}, {"event"}, {}));
    }

    bool infer(const MagicFunctionCallContext&) override { return false; }

    size_t eventIndex(const AstExprCall& call) const { return call.self ? 0 : 1; }

    std::optional<TypeId> callback(TypeArena& arena, const AstExprCall& call, TypePackId args,
                                  std::optional<TypeId> actualEvent = std::nullopt) const
    {
        const size_t index = eventIndex(call);
        if (call.args.size <= index + 1)
            return std::nullopt;
        if (const auto key = literal(call.args.data[index]))
        {
            const auto it = callbacks.find(*key);
            return it == callbacks.end() ? std::nullopt : std::optional<TypeId>{it->second};
        }
        if (!actualEvent)
        {
            if (!args)
                return std::nullopt;
            const auto arguments = flatten(args).first;
            if (arguments.size() < 2)
                return std::nullopt;
            actualEvent = arguments[1];
        }
        const auto event = follow(*actualEvent);
        if (get<AnyType>(event) || get<ErrorType>(event))
            return broadCallback; // explicitly dynamic/error-suppressed event
        std::set<std::string> names;
        size_t budget = 64;
        std::function<bool(TypeId)> collect = [&](TypeId type) {
            if (!budget)
                return false;
            --budget;
            type = follow(type);
            if (const auto single = get<SingletonType>(type))
                if (const auto name = get<StringSingleton>(single); name && payloads.count(name->value))
                {
                    names.insert(name->value);
                    return true;
                }
            if (const auto alternatives = get<UnionType>(type))
                return std::all_of(alternatives->options.begin(), alternatives->options.end(), collect);
            return false;
        };
        if (!collect(event) || names.empty())
            return std::nullopt; // ordinary event signature rejects a broad/invalid string
        if (names.size() == 1)
            return callbacks.at(*names.begin());

        // A real computed finite event union gets the exact set of possible
        // payload fields, nullable only when absent from an alternative.
        // This preserves ordinary field guards without introducing an
        // unrelated event's payload or guessing a discriminant.
        std::map<std::string, std::pair<size_t, std::vector<TypeId>>> fields;
        for (const auto& name : names)
            if (const auto record = get<TableType>(follow(payloads.at(name))))
                for (const auto& [member, property] : record->props)
                    if (property.readTy)
                    {
                        auto& entry = fields[member];
                        ++entry.first;
                        auto type = follow(*property.readTy);
                        if (std::find(entry.second.begin(), entry.second.end(), type) == entry.second.end())
                            entry.second.push_back(type);
                    }
        TableType::Props members;
        for (auto& [name, field] : fields)
        {
            if (field.first != names.size())
                field.second.push_back(builtins->nilType);
            auto type = field.second.size() == 1 ? field.second.front() : arena.addType(UnionType{std::move(field.second)});
            members.emplace(name, Property::rw(type));
        }
        auto payload = arena.addType(TableType{std::move(members), std::nullopt, TypeLevel{}, TableState::Sealed});
        return makeFunction(arena, std::nullopt, {payload}, {"event"}, {});
    }

    void expectedArguments(NotNull<ConstraintSolver> solver, NotNull<const Constraint>,
        const FunctionCheckConstraint& call, std::vector<TypeId>& expected) const override
    {
        if (expected.size() >= 3)
            if (const auto type = callback(*solver->arena, *call.callSite, call.argsPack))
                expected[2] = *type;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const size_t index = eventIndex(*context.callSite);
        if (context.callSite->args.size <= index + 1)
        {
            // The unknown declaration gate is intentionally not a nilable
            // callback. Preserve the actual required listener arity.
            if (context.callSite->args.size == index + 1)
                context.typechecker->reportError(GenericError{"Audio event subscription requires a listener"}, context.callSite->location);
            return false;
        }
        auto& module = *context.typechecker->module;
        const auto event = module.astTypes.find(unwrapGroup(context.callSite->args.data[index]));
        if (const auto expected = callback(module.internalTypes, *context.callSite, context.arguments,
                                            event ? std::optional<TypeId>{*event} : std::nullopt))
        {
            auto operand = unwrapGroup(context.callSite->args.data[index + 1]);
            if (const auto type = module.astTypes.find(operand))
                context.typechecker->testIsSubtype(*type, *expected, operand->location);
        }
        return false; // preserve ordinary event and receiver arity checking
    }
};

inline const EventHook* eventHook(TypeId type)
{
    const auto fn = get<FunctionType>(follow(type));
    return fn && fn->magic ? dynamic_cast<const EventHook*>(fn->magic.get()) : nullptr;
}

inline TypeId specializePlay(TypeArena& arena, NotNull<BuiltinTypes> builtins, TypeId options, TypeId effects)
{
    const auto original = get<TableType>(follow(options));
    if (!original)
        throw std::runtime_error("Invalid trusted audio play options");
    TableType record = *original;
    record.props["effect"] = Property::readonly(tua_pool::nullable(arena, builtins, effects));
    return tua_pool::nullable(arena, builtins, arena.addType(std::move(record)));
}

inline TypeId makeSystem(TypeArena& arena, NotNull<BuiltinTypes> builtins, TypeId base, TypeId playOptions,
    const Spec& spec, ModuleName module, Location location)
{
    const auto origin = get<TableType>(follow(base));
    if (!origin)
        throw std::runtime_error("Invalid trusted AudioSystem record");
    const auto bus = nameType(arena, builtins, spec.buses);
    const auto cue = nameType(arena, builtins, spec.cues);
    const auto effect = nameType(arena, builtins, spec.effects);
    const auto scene = nameType(arena, builtins, spec.scenes);
    const auto layer = nameType(arena, builtins, spec.layers);
    auto result = arena.addType(TableType{{}, std::nullopt, TypeLevel{}, TableState::Sealed});
    auto table = getMutable<TableType>(result);
    table->definitionModuleName = std::move(module);
    table->definitionLocation = location;
    table->instantiatedTypeParams = {bus, cue, effect, scene, layer};
    attachTag(result, "tua/audio");
    for (const auto& [name, property] : origin->props)
    {
        const auto method = property.readTy ? get<FunctionType>(follow(*property.readTy)) : nullptr;
        if (!method)
            throw std::runtime_error("Invalid trusted audio method");
        FunctionType fn = *method;
        auto [parameters, tail] = flatten(fn.argTypes);
        if (parameters.empty() || tail)
            throw std::runtime_error("Invalid trusted audio method parameters");
        parameters[0] = result;
        if (name == "play")
        {
            parameters[1] = cue;
            parameters[2] = specializePlay(arena, builtins, playOptions, effect);
        }
        else if (name == "setBusVolume" || name == "setBusMuted" || name == "pauseBus" ||
                 name == "resumeBus" || name == "stopBus")
            parameters[1] = bus;
        else if (name == "setMusicState")
            parameters[1] = scene;
        else if (name == "setMusicLayer")
            parameters[1] = layer;
        fn.argTypes = arena.addTypePack(std::move(parameters));
        table->props.emplace(name, Property::rw(arena.addType(std::move(fn))));
    }
    return result;
}

// Some documented options accept a scalar or one record (e.g. Fade).
// For a real table operand, only that unique record alternative can match.
// Do not choose between two competing record shapes or broad dynamic types.
inline std::optional<TypeId> soleRecordAlternative(TypeId type)
{
    TypeId record = nullptr;
    size_t budget = 32;
    std::function<bool(TypeId)> visit = [&](TypeId candidate) {
        if (!budget)
            return false;
        --budget;
        candidate = follow(candidate);
        if (get<TableType>(candidate))
        {
            if (record && record != candidate)
                return false;
            record = candidate;
            return true;
        }
        if (const auto alternatives = get<UnionType>(candidate))
            return std::all_of(alternatives->options.begin(), alternatives->options.end(), visit);
        return get<PrimitiveType>(candidate) || get<SingletonType>(candidate) || get<NeverType>(candidate);
    };
    return visit(type) && record ? std::optional<TypeId>{record} : std::nullopt;
}

// Check the trusted options shape against upstream-resolved record facts.
// Dictionary members and omitted optional properties are checked one by one
// because the pinned structural indexer otherwise hides some invalid named
// values. All leaf compatibility checking remains upstream.
struct ConfigCheck
{
    const MagicFunctionTypeCheckContext& context;
    Module& module;
    size_t remaining = 4096;
    bool exhausted = false;
    std::string domain;
    std::string_view diagnosticCode;
    bool strictFields;
    TypeId opaqueRecord;

    explicit ConfigCheck(const MagicFunctionTypeCheckContext& context, std::string domain = "Audio",
                         std::string_view diagnosticCode = "TL5009", bool strictFields = false, TypeId opaqueRecord = nullptr)
        : context(context), module(*context.typechecker->module), domain(std::move(domain)),
          diagnosticCode(diagnosticCode), strictFields(strictFields), opaqueRecord(opaqueRecord) {}

    void report(std::string message, Location location)
    {
        context.typechecker->reportError(tua_domain_diagnostics::error(diagnosticCode, message), location);
    }

    TypeId actual(AstExpr* source, TypeId type)
    {
        if (source)
            if (auto resolved = module.astTypes.find(unwrapGroup(source)))
                return follow(*resolved);
        return follow(type);
    }

    void check(TypeId expected, TypeId value, AstExpr* source, Location location, size_t depth = 0)
    {
        if (remaining == 0 || depth >= 32)
        {
            if (!exhausted)
                report(domain + " configuration exceeds its static contract qualification bound", location);
            exhausted = true;
            return;
        }
        --remaining;
        expected = follow(expected);
        value = actual(source, value);
        if (get<AnyType>(value) || get<ErrorType>(value))
            return;
        if (const auto alternatives = get<UnionType>(value))
        {
            for (auto part : alternatives->options)
                check(expected, part, nullptr, location, depth + 1);
            return;
        }
        if (auto key = literal(source))
            value = module.internalTypes.addType(SingletonType{StringSingleton{*key}});
        if (isNil(value))
        {
            context.typechecker->testIsSubtype(value, expected, location);
            return;
        }
        const auto record = get<TableType>(value);
        if (record)
            if (auto alternative = soleRecordAlternative(expected))
                expected = *alternative;
        const auto target = get<TableType>(follow(expected));
        if (!target || !record || (opaqueRecord && follow(expected) == follow(opaqueRecord)))
        {
            context.typechecker->testIsSubtype(value, expected, location);
            return;
        }
        // Sprite's source ownership proof also permits nested single-use
        // configuration maps. Their actual literal leaves must keep
        // singleton context after ordinary local table inference widens
        // strings. Audio's existing checking path is unchanged.
        auto sourceTable = strictFields ? ownedLiteral(source, module.root) : tableExpr(source);
        for (const auto& [name, property] : target->props)
            if (property.readTy && !record->props.count(name) && !isOptional(*property.readTy))
                report(domain + " configuration needs field '" + name + "'", location);
        for (const auto& [name, property] : record->props)
        {
            if (!property.readTy)
                continue;
            std::optional<TypeId> targetType;
            if (auto it = target->props.find(name); it != target->props.end())
                targetType = it->second.readTy;
            else if (target->indexer)
            {
                targetType = target->indexer->indexResultType;
                context.typechecker->testIsSubtype(
                    module.internalTypes.addType(SingletonType{StringSingleton{name}}), target->indexer->indexType, location);
            }
            if (targetType)
            {
                auto member = field(sourceTable, name.c_str());
                check(*targetType, *property.readTy, member, member ? member->location : location, depth + 1);
            }
            else if (strictFields)
                report(domain + " configuration has unknown field '" + name + "'", property.location.value_or(location));
        }
        if (strictFields && record->indexer && !target->indexer)
            report(domain + " configuration has unexpected indexed fields", location);
        if (record->indexer && target->indexer)
        {
            context.typechecker->testIsSubtype(record->indexer->indexType, target->indexer->indexType, location);
            check(target->indexer->indexResultType, record->indexer->indexResultType, nullptr, location, depth + 1);
        }
    }

    void relationships(AstExprTable* config, const Spec& spec)
    {
        if (!config)
            return;
        auto limit = [&](AstExprTable* table) {
            auto expression = field(table, "maxVoices");
            if (const auto number = tua_input::numberLiteral(expression); number &&
                (*number < 1 || std::floor(*number) != *number))
                report("Audio voice limit must be a positive integer", expression->location);
        };
        auto reference = [&](AstExprTable* table, const char* name, const NameSet& target, const char* kind) {
            if (auto expression = field(table, name); expression && target.exact)
            {
                if (const auto key = literal(expression); key && !target.keys.count(*key))
                    report(std::string("Audio configuration references unknown ") + kind + " '" + *key + "'", expression->location);
            }
        };
        limit(config);
        std::map<std::string, std::pair<std::string, Location>> parents;
        if (auto buses = tableExpr(field(config, "buses")))
            for (const auto& item : buses->items)
                if (auto bus = tableExpr(item.value))
                {
                    reference(bus, "parent", spec.buses, "parent bus");
                    reference(bus, "effect", spec.effects, "effect");
                    limit(bus);
                    if (auto name = literal(item.key); name)
                        if (auto parent = field(bus, "parent"); parent)
                            if (auto key = literal(parent))
                                parents[*name] = {*key, parent->location};
                }
        for (const auto& [name, edge] : parents)
        {
            std::set<std::string> seen;
            auto node = name;
            while (parents.count(node))
            {
                if (!seen.insert(node).second)
                {
                    report("Audio bus hierarchy contains a cycle through '" + name + "'", edge.second);
                    break;
                }
                node = parents.at(node).first;
            }
        }
        if (auto cues = tableExpr(field(config, "cues")))
            for (const auto& item : cues->items)
                if (auto cue = tableExpr(item.value))
                {
                    reference(cue, "bus", spec.buses, "bus");
                    reference(cue, "effect", spec.effects, "effect");
                    limit(cue);
                }
        if (auto music = tableExpr(field(config, "music")))
            for (const auto& item : music->items)
                if (auto scene = tableExpr(item.value))
                {
                    reference(scene, "bus", spec.buses, "bus");
                    if (auto layers = tableExpr(field(scene, "layers")))
                        for (const auto& layer : layers->items)
                            if (auto options = tableExpr(layer.value))
                                reference(options, "bus", spec.buses, "bus");
                }
    }
};

struct Constructor final : tua_ecs_spike::NewSolverMagic
{
    TypeId base, options, playOptions, signature;
    Constructor(TypeId base, TypeId options, TypeId playOptions, TypeId signature)
        : base(base), options(options), playOptions(playOptions), signature(signature) {}

    bool infer(const MagicFunctionCallContext& context) override
    {
        if (context.callSite->self || context.callSite->args.size != 1)
            return false;
        const auto config = tableExpr(context.callSite->args.data[0]);
        const auto args = flatten(context.arguments).first;
        const auto spec = Spec::read(config, args.size() == 1 ? std::optional<TypeId>{args[0]} : std::nullopt);
        if (spec.exceeded)
        {
            context.solver->reportError(GenericError{"Audio configuration exceeds its static name qualification bound"}, context.callSite->location);
            return false;
        }
        const auto result = makeSystem(*context.solver->arena, context.solver->builtinTypes,
            base, playOptions, spec, context.solver->module->name, context.callSite->location);
        tua_ecs_spike::bindResult(context, result);
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (!context.callSite->self && context.callSite->args.size == 0)
            context.typechecker->reportError(GenericError{"audioSystem expects one options table"}, context.callSite->location);
        if (tail || args.size() != 1 || context.callSite->self || context.callSite->args.size != 1)
            return false;
        auto source = context.callSite->args.data[0];
        auto config = ownedLiteral(source, context.typechecker->module->root);
        ConfigCheck check(context);
        const auto actual = check.actual(source, args.front());
        const auto spec = Spec::read(config, actual);
        if (spec.exceeded)
            return false;
        check.check(options, args.front(), config ? static_cast<AstExpr*>(config) : source,
                    config ? config->location : source->location);
        check.relationships(config, spec);
        return false;
    }
};

inline const Constructor* constructorHook(TypeId type)
{
    const auto fn = get<FunctionType>(follow(type));
    return fn && fn->magic ? dynamic_cast<const Constructor*>(fn->magic.get()) : nullptr;
}

inline std::optional<TypeId> editorSignature(const Module& module, const AstExprCall& call)
{
    const auto original = module.astOriginalCallTypes.find(call.func);
    if (original)
        if (const auto hook = constructorHook(*original))
            return hook->signature;
    return std::nullopt;
}

// TypeChecker2 resets expected operands to the ordinary signature after
// its specialized validation. Retain the exact already checked contextual
// contracts for upstream editor queries, only in freshly checked modules.
inline size_t restoreExpectedTypes(const SourceModule& source, Module& module, NotNull<BuiltinTypes> builtins)
{
    bool found = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
        if (constructorHook(type) || eventHook(type))
        {
            found = true;
            break;
        }
    if (!found)
        return 0;
    // Only editor-owned expectation TypeIds are allocated here. Existing
    // checked types and exported graphs are never mutated.
    struct Thaw
    {
        TypeArena& arena;
        explicit Thaw(TypeArena& arena): arena(arena) { unfreeze(arena); }
        ~Thaw() { freeze(arena); }
    } thaw(module.internalTypes);
    struct Visitor final : AstVisitor
    {
        Module& module;
        NotNull<BuiltinTypes> builtins;
        size_t restored = 0;
        size_t budget = 4096;
        Visitor(Module& module, NotNull<BuiltinTypes> builtins): module(module), builtins(builtins) {}
        bool visit(AstType*) override { return true; }

        void options(AstExpr* expression, TypeId expected, size_t depth = 0)
        {
            if (!expression || !budget || depth >= 32)
                return;
            --budget;
            expression = unwrapGroup(expression);
            module.astExpectedTypes[expression] = expected;
            ++restored;
            auto table = expression->as<AstExprTable>();
            if (!table)
                return;
            expected = follow(expected);
            if (auto alternative = soleRecordAlternative(expected))
                expected = *alternative;
            if (const auto record = get<TableType>(expected))
                for (const auto& item : table->items)
                {
                    const auto key = literal(item.key);
                    if (key)
                        if (const auto property = record->props.find(*key); property != record->props.end() && property->second.readTy)
                        {
                            options(item.value, *property->second.readTy, depth + 1);
                            continue;
                        }
                    if (record->indexer)
                        options(item.value, record->indexer->indexResultType, depth + 1);
                }
        }

        bool visit(AstExprCall* call) override
        {
            const auto original = module.astOriginalCallTypes.find(call->func);
            if (!original)
                return true;
            if (const auto event = eventHook(*original))
            {
                const auto index = event->eventIndex(*call);
                if (call->args.size > index + 1)
                    if (const auto actual = module.astTypes.find(unwrapGroup(call->args.data[index])))
                        if (const auto callback = event->callback(module.internalTypes, *call, nullptr, *actual))
                        {
                            module.astExpectedTypes[unwrapGroup(call->args.data[index + 1])] = *callback;
                            ++restored;
                        }
            }
            if (const auto constructor = constructorHook(*original); constructor && !call->self && call->args.size == 1)
            {
                auto expression = unwrapGroup(call->args.data[0]);
                options(expression, constructor->options);
                if (auto config = ownedLiteral(expression, module.root))
                {
                    if (config != expression)
                        options(config, constructor->options);
                    const auto actual = module.astTypes.find(expression);
                    const auto spec = Spec::read(config, actual ? std::optional<TypeId>{*actual} : std::nullopt);
                    if (spec.exceeded)
                        return true;
                    const auto bus = spec.buses.exact ? std::optional<TypeId>{nameType(module.internalTypes, builtins, spec.buses)} : std::nullopt;
                    const auto effect = spec.effects.exact ? std::optional<TypeId>{nameType(module.internalTypes, builtins, spec.effects)} : std::nullopt;
                    auto reference = [&](AstExprTable* row, const char* name, std::optional<TypeId> expected) {
                        if (auto expression = field(row, name); expression && expected)
                        {
                            module.astExpectedTypes[unwrapGroup(expression)] = *expected;
                            ++restored;
                        }
                    };
                    if (auto buses = tableExpr(field(config, "buses")))
                        for (const auto& row : buses->items)
                        {
                            reference(tableExpr(row.value), "parent", bus);
                            reference(tableExpr(row.value), "effect", effect);
                        }
                    if (auto cues = tableExpr(field(config, "cues")))
                        for (const auto& row : cues->items)
                        {
                            reference(tableExpr(row.value), "bus", bus);
                            reference(tableExpr(row.value), "effect", effect);
                        }
                    if (auto music = tableExpr(field(config, "music")))
                        for (const auto& row : music->items)
                            if (auto scene = tableExpr(row.value))
                            {
                                reference(scene, "bus", bus);
                                if (auto layers = tableExpr(field(scene, "layers")))
                                    for (const auto& layer : layers->items)
                                        reference(tableExpr(layer.value), "bus", bus);
                            }
                }
            }
            return true;
        }
    } visitor(module, builtins);
    source.root->visit(&visitor);
    return visitor.restored;
}

inline void registerHooks(GlobalTypes& globals, NotNull<BuiltinTypes> builtins)
{
    const auto constructor = tua_ecs_spike::lookupHostBinding(globals, "audioSystem");
    if (!constructor)
        return;
    const auto base = hostType(globals, "AudioSystem");
    const auto event = std::make_shared<EventHook>(globals.globalTypes, builtins, std::map<std::string, TypeId>{
        {"voiceStarted", hostType(globals, "AudioVoiceStartedEvent")},
        {"voiceStolen", hostType(globals, "AudioVoiceStolenEvent")},
        {"voiceRejected", hostType(globals, "AudioVoiceRejectedEvent")},
        {"voiceEnded", hostType(globals, "AudioVoiceEndedEvent")},
        {"fadeComplete", hostType(globals, "AudioFadeCompleteEvent")},
        {"busChanged", hostType(globals, "AudioBusChangedEvent")},
        {"musicTransitionScheduled", hostType(globals, "AudioMusicScheduledEvent")},
        {"musicTransitionStarted", hostType(globals, "AudioMusicTransitionEvent")},
        {"musicTransitionCompleted", hostType(globals, "AudioMusicTransitionEvent")},
        {"beat", hostType(globals, "AudioBeatEvent")},
        {"bar", hostType(globals, "AudioBarEvent")},
        {"effectUnsupported", hostType(globals, "AudioEffectUnsupportedEvent")},
        {"analysisReady", hostType(globals, "AudioAnalysisReadyEvent")},
        {"analysisFailed", hostType(globals, "AudioAnalysisFailedEvent")},
    }, hostType(globals, "AudioEventPayload"));
    for (auto name : {"on", "once"})
        attachMagicFunction(tua_ecs_spike::requiredMember(base, name), event);
    const auto options = hostType(globals, "AudioSystemOptions");
    const auto signature = makeFunction(globals.globalTypes, std::nullopt, {options}, {"options"}, {base});
    attachMagicFunction(follow(*constructor), std::make_shared<Constructor>(
        base, options, hostType(globals, "AudioPlayOptions"), signature));
}
} // namespace tua_audio
