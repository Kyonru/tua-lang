#pragma once

// Dialogue factories reuse the concrete, actual Save.shape payload TypeIds.
// The ordinary language checker never reads dialogue prose and no project
// Lua is executed. Authored registry identities survive module interfaces.
#include "save_magic.hpp"
#include "pool_magic.hpp"
#include "audio_magic.hpp"
#include "readonly_magic.hpp"
#include <Luau/AstQuery.h>
#include <Luau/Frontend.h>
#include <Luau/Subtyping.h>
#include <Luau/TypeFunctionRuntime.h>
#include <Luau/Normalize.h>
#include <Luau/ToString.h>
#include <nlohmann/json.hpp>

namespace tua_dialogue
{
using namespace Luau;
using tua_pool::property;
using tua_pool::nullable;

inline constexpr const char* kContext = "tua/dialogue/context";
inline constexpr const char* kEvents = "tua/dialogue/events";
inline constexpr const char* kActions = "tua/dialogue/actions";
inline constexpr const char* kReadonly = tua_readonly::kTag;
inline constexpr size_t kMaxNames = 128;

TypeId hostType(GlobalTypes& globals, const char* name)
{
    const auto alias = globals.globalScope->lookupType(name);
    if (!alias)
        throw std::runtime_error(std::string("Missing trusted dialogue contract ") + name);
    return follow(alias->type);
}

inline TypeId singleton(TypeArena& arena, const std::string& value)
{
    return arena.addType(SingletonType{StringSingleton{value}});
}

inline TypeId table(TypeArena& arena, TableType::Props fields)
{
    return arena.addType(TableType{std::move(fields), std::nullopt, TypeLevel{}, TableState::Sealed});
}

inline TypeId array(TypeArena& arena, NotNull<BuiltinTypes> builtins, TypeId value)
{
    return arena.addType(TableType{{}, TableIndexer{builtins->numberType, value}, TypeLevel{}, TableState::Sealed});
}

inline TypeId unionOf(TypeArena& arena, std::vector<TypeId> alternatives)
{
    if (alternatives.size() == 1)
        return alternatives.front();
    return arena.addType(UnionType{std::move(alternatives)});
}

// Dialogue contract views share the trusted general borrowed value
// projection. Nothing changes the actual Save-owned payload TypeIds.
inline TypeId readOnly(TypeArena& arena, TypeId source)
{
    return tua_readonly::view(arena, source);
}

struct Host
{
    TypeId player, options, document, fired, event, presentation, snapshot, checkpoint, actionRequest, actionHandle, effect, argumentValue;
    static Host read(GlobalTypes& globals)
    {
        const auto arguments = get<TableType>(hostType(globals, "DialogueArguments"));
        if (!arguments || !arguments->indexer)
            throw std::runtime_error("Missing trusted Dialogue argument value contract");
        return {hostType(globals, "DialoguePlayer"), hostType(globals, "DialogueOptions"),
                hostType(globals, "DialogueDocument"), hostType(globals, "DialogueFiredEvent"),
                hostType(globals, "DialogueEvent"), hostType(globals, "DialoguePresentationNode"),
                hostType(globals, "DialogueSnapshot"), hostType(globals, "DialogueCheckpoint"),
                hostType(globals, "DialogueActionRequest"), hostType(globals, "DialogueActionHandle"),
                hostType(globals, "DialogueActionEffect"), arguments->indexer->indexResultType};
    }
};

struct Identity
{
    ModuleName module;
    Location site;
    bool operator==(const Identity& other) const { return module == other.module && site == other.site; }
};

inline std::optional<Identity> identity(TypeId type, const char* tag)
{
    type = follow(type);
    const auto registry = get<TableType>(type);
    if (!registry || !hasTag(type, tag))
        return std::nullopt;
    return Identity{registry->definitionModuleName, registry->definitionLocation};
}

using Payloads = std::map<std::string, TypeId>;

inline Payloads payloads(TypeId value, const char* tag)
{
    Payloads result;
    if (!identity(value, tag))
        return result;
    const auto registry = get<TableType>(follow(value));
    if (registry->instantiatedTypeParams.size() != 1)
        return result;
    if (auto payload = get<TableType>(follow(registry->instantiatedTypeParams.front())))
        for (const auto& [name, field] : payload->props)
            if (field.readTy)
                result.emplace(name, *field.readTy);
    return result;
}

inline TypeId payloadRecord(TypeArena& arena, const Payloads& payloads, TypeId actualConfig)
{
    TableType::Props fields;
    auto source = get<TableType>(follow(actualConfig));
    for (const auto& [name, payload] : payloads)
    {
        fields[name] = Property::readonly(payload);
        if (source)
            if (auto actual = source->props.find(name); actual != source->props.end())
            {
                fields[name].location = actual->second.location;
                fields[name].documentationSymbol = actual->second.documentationSymbol;
            }
    }
    auto result = table(arena, std::move(fields));
    if (source)
    {
        getMutable<TableType>(result)->definitionModuleName = source->definitionModuleName;
        getMutable<TableType>(result)->definitionLocation = source->definitionLocation;
    }
    return result;
}

inline TypeId specializeNotifications(TypeArena& arena, TypeId base, const Payloads& payloads)
{
    if (payloads.empty())
        return base;
    const auto record = get<TableType>(follow(base));
    if (!record)
        throw std::runtime_error("Missing trusted Dialogue notification record");
    std::vector<TypeId> alternatives{base};
    for (const auto& [name, payload] : payloads)
    {
        TableType::Props fields = record->props;
        const auto kind = singleton(arena, name);
        fields["kind"] = Property::rw(kind);
        fields["name"] = Property::rw(kind);
        fields["payload"] = Property::rw(payload);
        alternatives.push_back(table(arena, std::move(fields)));
    }
    return unionOf(arena, std::move(alternatives));
}

inline TypeId makeOptions(TypeArena& arena, NotNull<BuiltinTypes> builtins, const Host& host, const Payloads& actions)
{
    if (actions.empty())
        return host.options;
    TableType::Props fields = get<TableType>(host.options)->props;
    TableType::Props handlers;
    const auto outcome = unionOf(arena, {builtins->booleanType, host.actionHandle});
    for (const auto& [name, payload] : actions)
    {
        // The request argument is always a real owned record at dispatch.
        auto callback = makeFunction(arena, std::nullopt, {payload, host.actionRequest}, {"payload", "request"}, {outcome});
        handlers[name] = Property::readonly(nullable(arena, builtins, callback));
    }
    fields["handlers"] = Property::readonly(nullable(arena, builtins, table(arena, std::move(handlers))));
    return table(arena, std::move(fields));
}

inline std::optional<TypeId> expectedArgument(const MagicFunctionTypeCheckContext& call, size_t index)
{
    const auto original = call.typechecker->module->astOriginalCallTypes.find(call.callSite->func);
    if (!original)
        return std::nullopt;
    const auto function = get<FunctionType>(follow(*original));
    if (!function)
        return std::nullopt;
    const auto args = flatten(function->argTypes).first;
    return index < args.size() ? std::optional<TypeId>{args[index]} : std::nullopt;
}

// Ordinary upstream call checking owns required field and leaf type
// validation. Save's records additionally reject known extra fields even
// where structural width subtyping would accept them. Check only that
// relational rule here to avoid duplicating ordinary type diagnostics.
inline void closedExtras(const MagicFunctionTypeCheckContext& call, TypeId actual, TypeId expected,
    AstExpr* expression, Location location, size_t depth, size_t& budget)
{
    if (depth >= 32 || !budget)
    {
        call.typechecker->reportError(GenericError{"Dialogue value validation exceeds its static bound"}, location);
        return;
    }
    --budget;
    actual = follow(actual);
    expected = follow(expected);
    if (auto members = get<UnionType>(expected))
    {
        TypeId concrete = nullptr;
        for (auto member : members->options)
            if (!isNil(follow(member)))
            {
                if (concrete)
                    return;
                concrete = follow(member);
            }
        if (concrete)
            expected = concrete;
    }
    const auto wanted = get<TableType>(expected);
    const auto record = get<TableType>(actual);
    if (!wanted || !record)
        return;
    std::set<std::string> visited;
    if (auto data = expression ? unwrapGroup(expression)->as<AstExprTable>() : nullptr)
    {
        for (const auto& item : data->items)
        {
            auto actualValue = call.typechecker->module->astTypes.find(unwrapGroup(item.value));
            if (!actualValue)
                continue;
            if (item.key)
                if (auto key = tua_ecs_spike::literal(unwrapGroup(item.key)))
                {
                    visited.insert(*key);
                    if (auto field = wanted->props.find(*key); field != wanted->props.end() && field->second.readTy)
                        closedExtras(call, *actualValue, *field->second.readTy, item.value, item.value->location, depth + 1, budget);
                    else if (wanted->indexer)
                        closedExtras(call, *actualValue, wanted->indexer->indexResultType, item.value, item.value->location, depth + 1, budget);
                    else
                        call.typechecker->reportError(GenericError{"Dialogue value contains unknown field '" + *key + "'"}, item.key->location);
                    continue;
                }
            if (wanted->indexer)
                closedExtras(call, *actualValue, wanted->indexer->indexResultType, item.value, item.value->location, depth + 1, budget);
        }
    }
    for (const auto& [name, field] : record->props)
        if (field.readTy && !visited.count(name))
        {
            if (auto target = wanted->props.find(name); target != wanted->props.end() && target->second.readTy)
                closedExtras(call, *field.readTy, *target->second.readTy, nullptr, location, depth + 1, budget);
            else if (wanted->indexer)
                closedExtras(call, *field.readTy, wanted->indexer->indexResultType, nullptr, location, depth + 1, budget);
            else
                call.typechecker->reportError(GenericError{"Dialogue value contains unknown field '" + name + "'"}, location);
        }
    if (record->indexer && wanted->indexer && !expression)
        closedExtras(call, record->indexer->indexResultType, wanted->indexer->indexResultType, nullptr, location, depth + 1, budget);
}

inline void validateClosed(const MagicFunctionTypeCheckContext& call, size_t sourceIndex, size_t signatureIndex)
{
    if (call.callSite->args.size <= sourceIndex)
        return;
    const auto expression = unwrapGroup(call.callSite->args.data[sourceIndex]);
    const auto value = call.typechecker->module->astTypes.find(expression);
    const auto expected = expectedArgument(call, signatureIndex);
    if (!value || !expected)
        return;
    size_t budget = 8192;
    closedExtras(call, *value, *expected, expression, expression->location, 0, budget);
}

struct ContextValue final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext&) override { return false; }
    bool typeCheck(const MagicFunctionTypeCheckContext& call) override
    {
        validateClosed(call, call.callSite->self ? 0 : 1, 1);
        return false;
    }
};

inline TypeId makePlayer(TypeArena& arena, NotNull<BuiltinTypes> builtins, const Host& host,
    const Payloads& events, std::optional<TypeId> facts, std::optional<TypeId> locals, bool hasActions)
{
    auto result = table(arena, {});
    const auto record = getMutable<TableType>(result);
    auto snapshot = host.snapshot;
    if (!events.empty())
    {
        auto presentation = get<TableType>(host.presentation)->props;
        presentation["events"] = Property::rw(nullable(arena, builtins,
            array(arena, builtins, specializeNotifications(arena, host.event, events))));
        auto fields = get<TableType>(snapshot)->props;
        fields["node"] = Property::rw(nullable(arena, builtins, table(arena, std::move(presentation))));
        snapshot = table(arena, std::move(fields));
    }
    auto checkpoint = host.checkpoint;
    if (locals || !hasActions)
    {
        auto fields = get<TableType>(checkpoint)->props;
        if (locals)
            fields["locals"] = Property::rw(*locals);
        if (!hasActions)
            fields.erase("actionState");
        checkpoint = table(arena, std::move(fields));
    }
    const auto notification = specializeNotifications(arena, host.fired, events);
    for (const auto& [name, property] : get<TableType>(host.player)->props)
    {
        const auto method = property.readTy ? get<FunctionType>(follow(*property.readTy)) : nullptr;
        if (!method)
            throw std::runtime_error("Invalid trusted Dialogue player method");
        FunctionType fn = *method;
        auto [parameters, tail] = flatten(fn.argTypes);
        if (parameters.empty() || tail)
            throw std::runtime_error("Invalid Dialogue player method signature");
        parameters[0] = result;
        if (name == "update")
            fn.retTypes = arena.addTypePack({array(arena, builtins, notification)});
        else if (name == "snapshot")
            fn.retTypes = arena.addTypePack({snapshot});
        else if (name == "checkpoint")
            fn.retTypes = arena.addTypePack({checkpoint});
        else if (name == "restore")
            parameters[1] = readOnly(arena, checkpoint);
        fn.argTypes = arena.addTypePack(std::move(parameters));
        record->props[name] = Property::rw(arena.addType(std::move(fn)));
    }
    if (facts && locals)
    {
        record->props["getContext"] = Property::rw(makeFunction(arena, std::nullopt, {result}, {"self"}, {readOnly(arena, *facts)}));
        record->props["getLocals"] = Property::rw(makeFunction(arena, std::nullopt, {result}, {"self"}, {readOnly(arena, *locals)}));
        record->props["updateContext"] = Property::rw(makeFunction(arena, std::nullopt, {result, readOnly(arena, *facts)}, {"self", "value"}, {}));
        record->props["setLocals"] = Property::rw(makeFunction(arena, std::nullopt, {result, readOnly(arena, *locals)}, {"self", "value"}, {}));
        for (const auto name : {"updateContext", "setLocals", "restore"})
            attachMagicFunction(*record->props[name].readTy, std::make_shared<ContextValue>());
    }
    return result;
}

inline std::optional<TypeId> nonNilProperty(TypeId type, const char* name)
{
    auto value = property(type, name);
    if (!value || isNil(follow(*value)))
        return std::nullopt;
    return value;
}

// The pinned solver can contextualize an inline dictionary before checking
// its actual named leaf values. Preserve the copied scalar-only argument
// contract using the resolved host alias and actual checked TypeIds. The
// ordinary checker still owns options shape, dictionary keys and arity.
inline void validateArgumentMap(const MagicFunctionTypeCheckContext& call,
    TypeId expectedValue, TypeId options, AstExpr* expression)
{
    const auto& module = *call.typechecker->module;
    size_t budget = 8192;
    auto consume = [&](Location location) {
        if (!budget)
            return false;
        if (--budget == 0)
            call.typechecker->reportError(GenericError{"Dialogue argument map exceeds its static qualification bound"}, location);
        return budget != 0;
    };
    AstExpr* argsExpression = tua_audio::field(tua_audio::tableExpr(expression), "args");
    if (auto literal = tua_audio::tableExpr(argsExpression))
    {
        // Use each authored value's checked type, not a contextualized
        // dictionary indexer that may have hidden one invalid named field.
        for (const auto& item : literal->items)
        {
            if (!consume(item.value->location))
                return;
            if (auto value = module.astTypes.find(unwrapGroup(item.value)))
                call.typechecker->testIsSubtype(*value, expectedValue, item.value->location);
        }
        return;
    }
    std::set<TypeId> seenMaps;
    auto checkMap = [&](TypeId type) {
        std::vector<TypeId> pending{type};
        const auto location = argsExpression ? argsExpression->location : expression->location;
        while (!pending.empty())
        {
            type = follow(pending.back());
            pending.pop_back();
            if (!seenMaps.insert(type).second)
                continue;
            if (!consume(location))
                return;
            if (auto variants = get<UnionType>(type))
                pending.insert(pending.end(), variants->options.begin(), variants->options.end());
            else if (auto record = get<TableType>(type))
            {
                for (const auto& [name, field] : record->props)
                    if (field.readTy)
                    {
                        if (!consume(location))
                            return;
                        call.typechecker->testIsSubtype(*field.readTy, expectedValue, location);
                    }
                if (record->indexer)
                    call.typechecker->testIsSubtype(record->indexer->indexResultType, expectedValue, location);
            }
        }
    };
    std::set<TypeId> seen;
    std::vector<TypeId> pending{options};
    while (!pending.empty())
    {
        const auto type = follow(pending.back());
        pending.pop_back();
        if (!seen.insert(type).second)
            continue;
        if (!consume(expression->location))
            return;
        if (auto variants = get<UnionType>(type))
            pending.insert(pending.end(), variants->options.begin(), variants->options.end());
        else if (auto args = nonNilProperty(type, "args"))
            checkMap(*args);
    }
}

// The upstream checker can publish the expected type of a read-only
// dictionary before checking its actual entries. Check authored nodes
// individually with upstream subtyping and the trusted node contract.
inline void validateDocumentNodes(const MagicFunctionTypeCheckContext& call, TypeId argument, AstExpr* expression,
    AstExprTable* document)
{
    const auto expected = expectedArgument(call, 0);
    const auto expectedNodes = expected ? property(*expected, "nodes") : std::nullopt;
    const auto expectedMap = expectedNodes ? get<TableType>(follow(*expectedNodes)) : nullptr;
    if (!expectedMap || !expectedMap->indexer)
        return;

    auto& module = *call.typechecker->module;
    tua_audio::ConfigCheck checker(call, "Dialogue", "TL5012");
    const auto nodes = tua_audio::ownedLiteral(tua_audio::field(document, "nodes"), module.root);
    if (!nodes)
    {
        if (const auto actualNodes = property(argument, "nodes"))
            checker.check(*expectedNodes, *actualNodes, nullptr, expression->location);
        return;
    }

    const auto expectedNode = follow(expectedMap->indexer->indexResultType);
    const auto alternatives = get<UnionType>(expectedNode);
    for (const auto& entry : nodes->items)
    {
        if (!checker.remaining)
        {
            if (!checker.exhausted)
                checker.report("Dialogue nodes exceed the static contract qualification bound", nodes->location);
            return;
        }
        --checker.remaining;
        const auto value = unwrapGroup(entry.value);
        const auto actual = module.astTypes.find(value);
        if (!actual)
            continue;
        const auto kindExpression = tua_audio::field(tua_audio::tableExpr(value), "kind");
        const auto kind = tua_audio::literal(kindExpression);
        if (!kind || !alternatives)
        {
            checker.check(expectedNode, *actual, value, value->location);
            continue;
        }
        const auto branch = std::find_if(alternatives->options.begin(), alternatives->options.end(), [&](TypeId type) {
            const auto field = property(type, "kind");
            const auto singleton = field ? get<SingletonType>(follow(*field)) : nullptr;
            const auto tag = singleton ? get<StringSingleton>(singleton) : nullptr;
            return tag && tag->value == *kind;
        });
        if (branch == alternatives->options.end())
            checker.report("Unknown Dialogue node kind '" + *kind + "'", kindExpression->location);
        else
            checker.check(*branch, *actual, value, value->location);
    }
}

inline bool ignoresFirstArgument(const Module& module, const FunctionType& function)
{
    if (!function.definition || function.definition->definitionModuleName != module.name)
        return false;
    const auto location = function.definition->definitionLocation;
    for (const auto node : findAstAncestryOfPosition(module.root, location.begin))
        if (const auto body = node->as<AstExprFunction>(); body && body->location == location && body->args.size)
        {
            struct ArgumentRead final : AstVisitor
            {
                const AstLocal* parameter;
                size_t remaining = 4096;
                bool used = false;
                explicit ArgumentRead(const AstLocal* parameter) : parameter(parameter) {}
                bool visit(AstNode*) override
                {
                    if (used || !remaining)
                        return false;
                    --remaining;
                    return true;
                }
                bool visit(AstExprLocal* local) override
                {
                    if (visit(static_cast<AstNode*>(local)))
                        used = local->local == parameter;
                    return false;
                }
            } read(body->args.data[0]);
            body->body->visit(&read);
            return !read.used && read.remaining;
        }
    return false;
}

struct NewPlayer final : tua_ecs_spike::NewSolverMagic
{
    std::optional<Identity> context, events, actions;
    std::set<std::string> handlerNames;
    TypeId argumentValue;
    NewPlayer(TypeId argumentValue, std::optional<Identity> context, std::optional<Identity> events,
        std::optional<Identity> actions, std::set<std::string> names = {})
        : context(std::move(context)), events(std::move(events)), actions(std::move(actions)),
          handlerNames(std::move(names)), argumentValue(argumentValue) {}
    bool infer(const MagicFunctionCallContext&) override { return false; }
    bool typeCheck(const MagicFunctionTypeCheckContext& call) override
    {
        if (call.callSite->self || call.callSite->args.size == 0)
            return false;
        const auto expression = unwrapGroup(call.callSite->args.data[0]);
        const auto argument = call.typechecker->module->astTypes.find(expression);
        if (!argument)
            return false;
        const auto& module = *call.typechecker->module;
        const auto local = expression->as<AstExprLocal>();
        std::map<const FunctionType*, bool> ignoresDocument;
        const auto document = tua_audio::ownedLiteral(expression, module.root, [&](AstNode* node) -> AstExpr* {
            if (const auto index = node->as<AstExprIndexName>(); index && index->index == "entry")
                return index->expr; // Scalar metadata cannot expose the node dictionary.
            const auto invoke = node->as<AstExprCall>();
            if (!invoke || invoke->self || !invoke->args.size)
                return nullptr;
            const auto supplied = unwrapGroup(invoke->args.data[0])->as<AstExprLocal>();
            if (!supplied || !local || supplied->local != local->local)
                return nullptr;
            const auto original = module.astOriginalCallTypes.find(invoke->func);
            const auto function = original ? get<FunctionType>(follow(*original)) : nullptr;
            if (!function)
                return nullptr;
            if (dynamic_cast<const NewPlayer*>(function->magic.get()))
                return invoke->args.data[0]; // The trusted constructor copies the source.
            const auto [result, added] = ignoresDocument.try_emplace(function, false);
            if (added)
                result->second = ignoresFirstArgument(module, *function);
            return result->second ? invoke->args.data[0] : nullptr;
        });
        validateDocumentNodes(call, *argument, expression, document);
        auto report = [&](const std::string& field, const char* tag, const std::optional<Identity>& expected) {
            std::vector<TypeId> records{*argument};
            size_t budget = 128;
            while (!records.empty() && budget--)
            {
                auto current = follow(records.back());
                records.pop_back();
                if (auto alternatives = get<UnionType>(current))
                {
                    records.insert(records.end(), alternatives->options.begin(), alternatives->options.end());
                    continue;
                }
                if (get<AnyType>(current) || get<ErrorType>(current))
                    continue;
                const auto member = nonNilProperty(current, field.c_str());
                const auto actual = member ? identity(*member, tag) : std::nullopt;
                if (actual && (!expected || !(*actual == *expected)))
                {
                    call.typechecker->reportError(GenericError{"Dialogue document uses a different " + field + " definition"}, expression->location);
                    return;
                }
                if (expected && !actual)
                {
                    call.typechecker->reportError(GenericError{"Dialogue document requires matching " + field + " definition"}, expression->location);
                    return;
                }
            }
            if (!records.empty())
                call.typechecker->reportError(GenericError{"Dialogue document alternatives exceed the static qualification bound"}, expression->location);
        };
        report("context", kContext, context);
        report("events", kEvents, events);
        report("actions", kActions, actions);
        if (context)
            validateClosed(call, 1, 1);
        const size_t optionsIndex = context ? 2 : 1;
        if (call.callSite->args.size > optionsIndex)
        {
            const auto options = unwrapGroup(call.callSite->args.data[optionsIndex]);
            if (const auto type = call.typechecker->module->astTypes.find(options))
            {
                validateArgumentMap(call, argumentValue, *type, options);
                if (auto handlers = nonNilProperty(*type, "handlers"))
                    if (auto record = get<TableType>(follow(*handlers)))
                        for (const auto& [name, _] : record->props)
                            if (!handlerNames.count(name))
                                call.typechecker->reportError(GenericError{"Unknown Dialogue action handler '" + name + "'"}, options->location);
            }
        }
        return false;
    }
};

enum class Builder { Context, Events, Actions };

struct Contract
{
    bool valid = true;
    std::optional<TypeId> facts, locals, eventsRegistry, actionsRegistry;
    Payloads events, actions;
    std::map<std::string, TypeId> effects;
};

inline Contract readContract(Builder builder, TypeId value, const Host& host, NotNull<BuiltinTypes> builtins,
    const std::function<void(std::string)>& report)
{
    Contract result;
    auto error = [&](const std::string& message) { result.valid = false; report(message); };
    const auto config = get<TableType>(follow(value));
    if (!config || config->indexer || config->props.size() > kMaxNames)
    {
        error("Dialogue definition requires a finite named record");
        return result;
    }
    if (builder == Builder::Context)
    {
        for (const auto& [name, _] : config->props)
            if (name != "facts" && name != "locals" && name != "events" && name != "actions")
                error("Unknown Dialogue context field '" + name + "'");
        auto shape = [&](const char* name) -> std::optional<TypeId> {
            auto field = property(value, name);
            auto payload = field ? tua_save::snapshot(*field) : std::nullopt;
            if (!payload || !get<TableType>(follow(*payload)))
                error(std::string("Dialogue context ") + name + " requires a Save.shape record");
            return payload;
        };
        result.facts = shape("facts");
        result.locals = shape("locals");
        if (auto field = nonNilProperty(value, "events"))
        {
            if (!identity(*field, kEvents))
                error("Dialogue context events require an actual Dialogue.events definition");
            else
            {
                result.eventsRegistry = *field;
                result.events = payloads(*field, kEvents);
            }
        }
        if (auto field = nonNilProperty(value, "actions"))
        {
            if (!identity(*field, kActions))
                error("Dialogue context actions require an actual Dialogue.actions definition");
            else
            {
                result.actionsRegistry = *field;
                result.actions = payloads(*field, kActions);
            }
        }
        return result;
    }
    if (config->props.empty())
        error("Dialogue registry requires at least one declared name");
    for (const auto& [name, field] : config->props)
    {
        if (!field.readTy || name.empty() || name.size() > 256 ||
            !(std::isalpha(static_cast<unsigned char>(name.front())) || name.front() == '_') ||
            !std::all_of(name.begin(), name.end(), [](unsigned char c) { return std::isalnum(c) || c == '_' || c == '.' || c == '-'; }))
        {
            error("Invalid Dialogue registry name '" + name + "'");
            continue;
        }
        auto shape = field.readTy;
        if (builder == Builder::Actions)
        {
            const auto spec = get<TableType>(follow(*shape));
            if (!spec)
            {
                error("Dialogue action '" + name + "' needs a payload shape and effect");
                continue;
            }
            for (const auto& [key, _] : spec->props)
                if (key != "payload" && key != "effect")
                    error("Unknown Dialogue action option '" + key + "'");
            const auto effect = property(*shape, "effect");
            if (!effect)
                error("Dialogue action '" + name + "' needs an effect");
            else
                result.effects[name] = *effect;
            shape = property(*shape, "payload");
        }
        const auto payload = shape ? tua_save::snapshot(*shape) : std::nullopt;
        if (!payload || !get<TableType>(follow(*payload)))
        {
            error("Dialogue registry '" + name + "' needs a Save.shape record");
            continue;
        }
        (builder == Builder::Events ? result.events : result.actions)[name] = *payload;
    }
    (void)host;
    (void)builtins;
    return result;
}

inline std::pair<TypeId, Location> actionEffect(TypeArena& arena, TypeId actual, const std::string& name, AstExpr* expression, AstStatBlock* root)
{
    auto at = expression->location;
    if (auto specs = tua_audio::ownedLiteral(expression, root))
        for (const auto& item : specs->items)
            if (item.key && tua_ecs_spike::literal(item.key) == std::optional<std::string>{name})
                if (auto spec = unwrapGroup(item.value)->as<AstExprTable>())
                    for (const auto& row : spec->items)
                        if (row.key && tua_ecs_spike::literal(row.key) == std::optional<std::string>{"effect"})
                        {
                            at = row.value->location;
                            if (auto value = tua_ecs_spike::literal(unwrapGroup(row.value)))
                                actual = singleton(arena, *value);
                        }
    return {actual, at};
}

struct Factory final : tua_ecs_spike::NewSolverMagic
{
    Builder builder;
    Host host;
    Factory(Builder builder, Host host): builder(builder), host(host) {}

    bool infer(const MagicFunctionCallContext& call) override
    {
        const auto args = flatten(call.arguments).first;
        if (call.callSite->self || args.size() != 1 || call.callSite->args.size != 1)
            return false;
        auto& arena = *call.solver->arena;
        const auto builtins = call.solver->builtinTypes;
        auto contract = readContract(builder, args.front(), host, builtins, [](std::string) {});
        for (auto& [name, type] : contract.effects)
            type = actionEffect(arena, type, name, unwrapGroup(call.callSite->args.data[0]), call.solver->module->root).first;
        if (!contract.valid)
            return false;
        const auto isContext = builder == Builder::Context;
        const auto isEvents = builder == Builder::Events;
        const auto tag = isContext ? kContext : isEvents ? kEvents : kActions;
        auto result = table(arena, {});
        const auto registry = getMutable<TableType>(result);
        registry->definitionModuleName = call.solver->module->name;
        registry->definitionLocation = call.callSite->location;
        attachTag(result, tag);
        const auto kind = singleton(arena, isContext ? "context" : isEvents ? "events" : "actions");
        registry->props["kind"] = Property::readonly(kind);
        if (isContext)
        {
            registry->props["facts"] = Property::readonly(readOnly(arena, *contract.facts));
            registry->props["locals"] = Property::readonly(readOnly(arena, *contract.locals));
            registry->instantiatedTypeParams = {*contract.facts, *contract.locals,
                contract.eventsRegistry.value_or(builtins->nilType), contract.actionsRegistry.value_or(builtins->nilType)};
        }
        else
        {
            const auto payload = payloadRecord(arena, isEvents ? contract.events : contract.actions, args.front());
            registry->instantiatedTypeParams = {payload};
            registry->props["payloads"] = Property::readonly(readOnly(arena, payload));
            if (isEvents)
            {
                TableType::Props readers;
                auto notification = specializeNotifications(arena, host.fired, contract.events);
                for (const auto& [name, type] : contract.events)
                    readers[name] = Property::readonly(makeFunction(arena, std::nullopt,
                        {notification}, {"event"}, {nullable(arena, builtins, type)}));
                registry->props["read"] = Property::readonly(table(arena, std::move(readers)));
            }
            else
            {
                TableType::Props effects;
                for (const auto& [name, value] : contract.effects)
                    effects[name] = Property::readonly(value);
                registry->props["effects"] = Property::readonly(table(arena, std::move(effects)));
            }
        }
        const auto player = makePlayer(arena, builtins, host, contract.events, contract.facts, contract.locals, !contract.actions.empty());
        const auto options = nullable(arena, builtins, makeOptions(arena, builtins, host, contract.actions));
        const auto create = isContext
            ? makeFunction(arena, std::nullopt, {host.document, readOnly(arena, *contract.facts), options}, {"source", "facts", "options"}, {player})
            : makeFunction(arena, std::nullopt, {host.document, options}, {"source", "options"}, {player});
        std::set<std::string> handlerNames;
        for (const auto& [name, _] : contract.actions)
            handlerNames.insert(name);
        attachMagicFunction(create, std::make_shared<NewPlayer>(host.argumentValue,
            isContext ? identity(result, kContext) : std::nullopt,
            isEvents ? identity(result, kEvents) : contract.eventsRegistry ? identity(*contract.eventsRegistry, kEvents) : std::nullopt,
            !isContext && !isEvents ? identity(result, kActions) : contract.actionsRegistry ? identity(*contract.actionsRegistry, kActions) : std::nullopt,
            std::move(handlerNames)));
        registry->props["new"] = Property::rw(create);
        tua_ecs_spike::bindResult(call, result);
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& call) override
    {
        if (call.callSite->self || call.callSite->args.size != 1)
            return false;
        const auto expression = unwrapGroup(call.callSite->args.data[0]);
        const auto argument = call.typechecker->module->astTypes.find(expression);
        if (!argument)
            return false;
        const auto contract = readContract(builder, *argument, host, call.builtinTypes, [&](std::string message) {
            call.typechecker->reportError(GenericError{std::move(message)}, expression->location);
        });
        if (builder == Builder::Actions)
        {
            // Literal effect strings are not widened to their primitive
            // inferred string type, but a computed typed singleton union is
            // validated using ordinary upstream subtyping.
            for (const auto& [name, value] : contract.effects)
            {
                const auto [actual, at] = actionEffect(call.typechecker->module->internalTypes, value, name, expression, call.typechecker->module->root);
                call.typechecker->testIsSubtype(actual, host.effect, at);
            }
        }
        return false;
    }
};

inline void registerHooks(GlobalTypes& globals)
{
    const auto module = tua_ecs_spike::lookupHostBinding(globals, "Dialogue");
    if (!module)
        return;
    const Host host = Host::read(globals);
    for (const auto& [name, builder] : std::map<std::string, Builder>{
        {"context", Builder::Context}, {"events", Builder::Events}, {"actions", Builder::Actions}})
    {
        const auto function = property(*module, name.c_str());
        if (!function || !get<FunctionType>(follow(*function)))
            throw std::runtime_error("Missing trusted Dialogue factory");
        attachMagicFunction(follow(*function), std::make_shared<Factory>(builder, host));
    }
    const auto create = property(*module, "new");
    if (create)
        attachMagicFunction(follow(*create), std::make_shared<NewPlayer>(host.argumentValue, std::nullopt, std::nullopt, std::nullopt));
}
inline std::vector<TypeError> readOnlyWrites(const SourceModule& source, const Module& module, GlobalTypes& globals)
{
    return tua_readonly::writes(source, module, globals, "Dialogue view is read-only");
}

}
