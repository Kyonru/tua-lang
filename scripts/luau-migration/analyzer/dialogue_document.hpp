#pragma once

#include "dialogue_magic.hpp"
#include <Luau/TimeTrace.h>

namespace tua_dialogue
{
using Json = nlohmann::json;

struct DocumentFacts
{
    ErrorVec errors;
    Json contextFields = Json::array();
    Json events = Json::object();
    Json actions = Json::object();
    Json origins = Json::object();
};

inline Json documentSpan(const Location& location)
{
    return {{"start", {location.begin.line, location.begin.column}},
            {"end", {location.end.line, location.end.column}}};
}

inline std::string label(TypeId type)
{
    ToStringOptions options;
    options.maxTableLength = 4096;
    options.maxTypeLength = 4096;
    return toString(type, options);
}

inline AstExpr* field(AstExpr* value, const char* name)
{
    return tua_save::namedField(value, name);
}

inline std::optional<std::string> fieldString(AstExpr* value, const char* name)
{
    const auto member = field(value, name);
    return member ? tua_ecs_spike::literal(unwrapGroup(member)) : std::nullopt;
}

inline AstExprTable* asTable(AstExpr* value)
{
    return value ? unwrapGroup(value)->as<AstExprTable>() : nullptr;
}

enum class Scalar { Number, String, Boolean, Nil, Invalid };

inline Scalar category(TypeId type)
{
    type = follow(type);
    if (isNumber(type))
        return Scalar::Number;
    if (isString(type))
        return Scalar::String;
    if (isBoolean(type))
        return Scalar::Boolean;
    if (isNil(type))
        return Scalar::Nil;
    if (auto singleton = get<SingletonType>(type))
    {
        if (get<StringSingleton>(singleton))
            return Scalar::String;
        if (get<BooleanSingleton>(singleton))
            return Scalar::Boolean;
    }
    if (auto alternatives = get<UnionType>(type))
    {
        std::optional<Scalar> result;
        for (auto member : alternatives->options)
        {
            auto kind = category(member);
            if (kind == Scalar::Nil)
                continue;
            if (kind == Scalar::Invalid || (result && *result != kind))
                return Scalar::Invalid;
            result = kind;
        }
        return result.value_or(Scalar::Nil);
    }
    return Scalar::Invalid;
}

inline bool validSpeechProfile(TypeId value)
{
    value = follow(value);
    const auto record = get<TableType>(value);
    const auto sampleSet = property(value, "sampleSet");
    if (!record || record->indexer || !sampleSet || isOptional(follow(*sampleSet)) || category(*sampleSet) != Scalar::String)
        return false;
    const std::set<std::string> fields{"sampleSet", "pitchMin", "pitchMax", "variation", "gain", "minCueInterval", "cadence"};
    if (!std::all_of(record->props.begin(), record->props.end(), [&](const auto& field) { return fields.count(field.first); }))
        return false;
    for (auto name : {"pitchMin", "pitchMax", "variation", "gain", "minCueInterval"})
    {
        const auto number = property(value, name);
        if (!number || isOptional(follow(*number)) || category(*number) != Scalar::Number)
            return false;
    }
    const auto cadence = property(value, "cadence");
    if (!cadence || isOptional(follow(*cadence)))
        return false;
    std::function<bool(TypeId)> validCadence = [&](TypeId type) {
        type = follow(type);
        if (const auto alternatives = get<UnionType>(type))
            return std::all_of(alternatives->options.begin(), alternatives->options.end(), validCadence);
        if (const auto singleton = get<SingletonType>(type))
            if (const auto word = get<StringSingleton>(singleton))
                return word->value == "character" || word->value == "word";
        return false;
    };
    return validCadence(*cadence);
}

struct ResolvedPath
{
    TypeId type;
    bool optional = false;
};

class DocumentCheck
{
    const Module& module;
    NotNull<BuiltinTypes> builtins;
    std::shared_ptr<FrontendCancellationToken> cancellation;
    TypeArena scratch;
    InternalErrorReporter ice;
    UnifierSharedState shared{&ice};
    Normalizer normalizer{&scratch, builtins, NotNull{&shared}, SolverMode::New};
    TypeCheckLimits limits;
    TypeFunctionRuntime runtime{NotNull{&ice}, NotNull{&limits}};
    Subtyping subtyping{builtins, NotNull{&scratch}, NotNull{&normalizer}, NotNull{&runtime}, NotNull{&ice}};
    size_t budget = 131072;
    std::optional<TypeId> facts, locals;
    Payloads eventPayloads, actionPayloads;
    bool strictCharacters = false;

    bool step()
    {
        if (cancellation && cancellation->requested())
            return false;
        if (!budget)
            throw std::runtime_error("Dialogue document contract exceeds static qualification bound");
        --budget;
        return true;
    }

    void report(AstExpr* expression, std::string message)
    {
        if (expression)
            result.errors.emplace_back(expression->location, module.name, GenericError{std::move(message)});
    }

    std::optional<TypeId> actual(AstExpr* expression) const
    {
        if (!expression)
            return std::nullopt;
        if (const auto type = module.astTypes.find(unwrapGroup(expression)))
            return follow(*type);
        return std::nullopt;
    }

    std::optional<TypeId> nonnil(TypeId input, bool& optional)
    {
        input = follow(input);
        if (isNil(input))
        {
            optional = true;
            return std::nullopt;
        }
        if (const auto alternatives = get<UnionType>(input))
        {
            std::vector<TypeId> values;
            for (auto value : alternatives->options)
                if (isNil(follow(value)))
                    optional = true;
                else
                    values.push_back(follow(value));
            if (values.empty())
                return std::nullopt;
            return unionOf(scratch, std::move(values));
        }
        return input;
    }

    std::optional<ResolvedPath> resolvePath(const std::string& path, AstExpr* origin)
    {
        const auto dot = path.find('.');
        const auto root = path.substr(0, dot);
        auto type = root == "context" ? facts : root == "locals" ? locals : std::nullopt;
        if (!type || dot == std::string::npos)
        {
            report(origin, "Dialogue context path requires an actual Dialogue.context definition");
            return std::nullopt;
        }
        bool optional = false;
        size_t start = dot + 1, depth = 0;
        while (start < path.size() && depth++ < 32)
        {
            if (!step()) return std::nullopt;
            auto nonNil = nonnil(*type, optional);
            auto finish = path.find('.', start);
            const auto name = path.substr(start, finish == std::string::npos ? std::string::npos : finish - start);
            type = nonNil ? property(*nonNil, name.c_str()) : std::nullopt;
            if (!type)
            {
                report(origin, "Unknown dialogue context field '" + path + "'");
                return std::nullopt;
            }
            if (finish == std::string::npos)
            {
                auto value = nonnil(*type, optional);
                if (!value)
                {
                    report(origin, "Dialogue context field has no usable value '" + path + "'");
                    return std::nullopt;
                }
                return ResolvedPath{*value, optional};
            }
            start = finish + 1;
        }
        report(origin, "Dialogue context path exceeds its checked bound");
        return std::nullopt;
    }

    std::optional<TypeId> literalType(AstExpr* expression)
    {
        if (!expression)
            return std::nullopt;
        expression = unwrapGroup(expression);
        if (auto string = tua_ecs_spike::literal(expression))
            return singleton(scratch, *string);
        if (expression->is<AstExprConstantNumber>() || tua_save::numericLiteral(expression))
            return builtins->numberType;
        if (auto boolean = expression->as<AstExprConstantBool>())
            return scratch.addType(SingletonType{BooleanSingleton{boolean->value}});
        if (expression->is<AstExprConstantNil>())
            return builtins->nilType;
        return actual(expression);
    }

    void scalarValue(AstExpr* expression, TypeId expected, const std::string& detail)
    {
        if (auto type = literalType(expression))
        {
            auto scope = module.getModuleScope();
            if (!scope)
            {
                report(expression, "Dialogue document has no checked module scope");
                return;
            }
            const auto equivalent = subtyping.isSubtype(*type, expected, NotNull{scope.get()});
            if (equivalent.normalizationTooComplex || !equivalent.assumedConstraints.empty())
                report(expression, "Dialogue " + detail + " type comparison exceeds its checked bound");
            else if (!equivalent.isSubtype)
                report(expression, "Dialogue " + detail + " expected " + label(expected) + ", found " + label(*type));
        }
        else
            report(expression, "Dialogue " + detail + " has no checked value");
    }

    void data(AstExpr* expression, TypeId expected, const std::string& path, size_t depth = 0)
    {
        if (!expression || !step())
            return;
        if (depth >= 32)
        {
            report(expression, "Dialogue JSON payload nesting exceeds checked bound");
            return;
        }
        auto value = unwrapGroup(expression);
        bool optional = false;
        auto type = nonnil(expected, optional);
        if (!type)
        {
            report(value, "Dialogue " + path + " cannot contain a value");
            return;
        }
        if (auto record = get<TableType>(follow(*type)))
        {
            const auto literal = value->as<AstExprTable>();
            if (!literal)
            {
                report(value, "Dialogue " + path + " requires a record or array");
                return;
            }
            std::set<std::string> seen;
            for (const auto& item : literal->items)
            {
                if (auto name = item.key ? tua_ecs_spike::literal(unwrapGroup(item.key)) : std::nullopt)
                {
                    seen.insert(*name);
                    auto child = property(*type, name->c_str());
                    if (!child && record->indexer && isString(follow(record->indexer->indexType)))
                        child = record->indexer->indexResultType;
                    if (!child)
                        report(item.key, "Dialogue " + path + " contains unknown payload field '" + *name + "'");
                    else
                        data(item.value, *child, path + "." + *name, depth + 1);
                }
                else if (!item.key && record->indexer && isNumber(follow(record->indexer->indexType)))
                    data(item.value, record->indexer->indexResultType, path + "[]", depth + 1);
                else
                    report(item.value, "Dialogue " + path + " has incompatible JSON record/array shape");
            }
            for (const auto& [name, member] : record->props)
                if (member.readTy && !seen.count(name) && !isOptional(follow(*member.readTy)) && !isNil(follow(*member.readTy)))
                    report(value, "Dialogue " + path + " is missing required payload field '" + name + "'");
            return;
        }
        scalarValue(value, expected, path);
    }

    bool scalar(TypeId type)
    {
        type = follow(type);
        if (auto alternatives = get<UnionType>(type))
            return std::all_of(alternatives->options.begin(), alternatives->options.end(),
                [&](TypeId member) { return scalar(member); });
        const auto value = category(type);
        return value == Scalar::Number || value == Scalar::String || value == Scalar::Boolean;
    }

    void bindings(AstExpr* expression)
    {
        auto list = asTable(expression);
        if (!list)
            return;
        for (const auto& item : list->items)
            if (auto path = fieldString(item.value, "path"))
            {
                auto origin = field(item.value, "path");
                auto resolved = resolvePath(*path, origin);
                if (!resolved)
                    continue;
                if (!scalar(resolved->type))
                    report(origin, "Dialogue placeholder needs a scalar field, found " + label(resolved->type));
                const auto fallback = field(item.value, "fallback");
                if (resolved->optional && !fallback)
                    report(origin, "Optional dialogue field requires a default");
                if (fallback)
                    scalarValue(fallback, resolved->type, "binding default");
            }
    }

    Scalar condition(const AstArray<AstExprTable::Item>& items, size_t& cursor, size_t depth)
    {
        if (cursor >= items.size || depth >= 32 || !step())
            return Scalar::Invalid;
        const auto row = items.data[cursor++].value;
        const auto op = fieldString(row, "op").value_or("");
        if (op == "nil")
            return Scalar::Nil;
        if (op == "value")
        {
            const auto value = literalType(field(row, "value"));
            return value ? category(*value) : Scalar::Invalid;
        }
        if (op == "path")
        {
            const auto path = fieldString(row, "path");
            const auto resolved = path ? resolvePath(*path, field(row, "path")) : std::nullopt;
            return resolved ? category(resolved->type) : Scalar::Invalid;
        }
        auto logical = [](Scalar value) { return value == Scalar::Boolean || value == Scalar::Nil; };
        const auto left = condition(items, cursor, depth + 1);
        if (op == "not")
        {
            if (!logical(left))
                report(row, "Dialogue condition '" + op + "' requires a boolean or nil");
            return Scalar::Boolean;
        }
        const auto right = condition(items, cursor, depth + 1);
        const bool valid = op == "and" || op == "or" ? logical(left) && logical(right)
            : op == "==" || op == "~=" || op == "!=" ? left == Scalar::Nil || right == Scalar::Nil ||
                (left != Scalar::Invalid && left == right)
            : left == Scalar::Number && right == Scalar::Number;
        if (!valid)
            report(row, "Invalid dialogue condition operands for '" + op + "'");
        return Scalar::Boolean;
    }

    void checkCondition(AstExpr* expression)
    {
        if (auto code = asTable(expression))
        {
            size_t cursor = 0;
            const auto result = condition(code->items, cursor, 0);
            if (result != Scalar::Boolean && result != Scalar::Nil)
                report(expression, "Dialogue condition must produce a boolean or nil");
            if (cursor != code->items.size)
                report(expression, "Dialogue condition has invalid checked instruction shape");
        }
    }

    bool requiredString(TypeId record, const char* name)
    {
        const auto value = property(record, name);
        return value && !isOptional(follow(*value)) && !isNil(follow(*value)) && category(*value) == Scalar::String;
    }

    bool optionalString(TypeId record, const char* name)
    {
        const auto value = property(record, name);
        return !value || isNil(follow(*value)) || category(*value) == Scalar::String;
    }

    bool validExpression(TypeId value)
    {
        value = follow(value);
        const auto record = get<TableType>(value);
        return record && !record->indexer && requiredString(value, "portrait") &&
            optionalString(value, "animation") &&
            std::all_of(record->props.begin(), record->props.end(), [](const auto& field) {
                return field.first == "portrait" || field.first == "animation";
            });
    }


    void characters(AstExpr* node)
    {
        if (auto name = fieldString(node, "expression"))
        {
            const auto expressions = actual(field(node, "expressions"));
            const auto selected = expressions ? property(*expressions, name->c_str()) : std::nullopt;
            if (!selected || !validExpression(*selected))
                report(field(node, "expression"), "Dialogue character needs a declared expression '" + *name +
                    "' with a required string portrait and optional string animation");
        }
        if (strictCharacters)
            if (auto speech = field(node, "speech"))
                if (auto assertion = unwrapGroup(speech)->as<AstExprCall>(); assertion && assertion->args.size)
                {
                    // The trusted source emitter uses assert(actualCharacter.speech,...)
                    // only for @speech character. Validate the original operand
                    // before assert's ordinary nil elimination, so optional or
                    // wrongly typed profiles do not acquire a static guarantee.
                    const auto original = actual(assertion->args.data[0]);
                    if (!original || !validSpeechProfile(*original))
                        report(speech, "Dialogue character needs a required typed speech profile; use Dialogue.speechProfile");
                }
    }

    void nodes(AstExpr* expression)
    {
        const auto list = asTable(expression);
        if (!list)
            return;
        for (const auto& entry : list->items)
        {
            if (!step())
                return;
            auto node = entry.value;
            const auto kind = fieldString(node, "kind");
            if (kind == std::optional<std::string>{"action"})
            {
                const auto name = fieldString(node, "name");
                if (name)
                {
                    const auto payload = actionPayloads.find(*name);
                    if (payload == actionPayloads.end())
                        report(field(node, "name"), "Unknown declared dialogue action '" + *name + "'");
                    else
                        data(field(node, "payload"), payload->second, "action '" + *name + "'");
                }
            }
            if (kind == std::optional<std::string>{"branch"})
                checkCondition(field(node, "condition"));
            if (auto options = asTable(field(node, "options")))
                for (const auto& option : options->items)
                {
                    checkCondition(field(option.value, "visible"));
                    checkCondition(field(option.value, "enabled"));
                }
            if (auto events = asTable(field(node, "events")))
            {
                for (const auto& event : events->items)
                    if (auto name = fieldString(event.value, "kind"))
                    {
                        if (auto eventName = fieldString(event.value, "name"); eventName && *eventName != *name)
                            report(field(event.value, "name"), "Typed dialogue event kind and name must match");
                        if (!field(event.value, "id"))
                            report(event.value, "Typed dialogue event requires an explicit ID");
                        const auto payload = eventPayloads.find(*name);
                        if (payload == eventPayloads.end())
                            report(field(event.value, "kind"), "Unknown declared dialogue event '" + *name + "'");
                        else
                            data(field(event.value, "payload"), payload->second, "event '" + *name + "'");
                    }
                    else if (!field(event.value, "kind") || field(event.value, "kind")->is<AstExprConstantNil>())
                    {
                        if (auto payload = field(event.value, "payload"))
                            scalarValue(payload, builtins->stringType, "legacy event payload");
                    }
            }
            characters(node);
        }
    }

    void fields(TypeId type, const std::string& prefix, Json& output, size_t depth = 0, bool optional = false)
    {
        if (depth > 32 || !step())
            return;
        auto payload = nonnil(type, optional);
        if (!payload)
            return;
        if (!prefix.empty())
        {
            if (output.size() >= 8192)
                throw std::runtime_error("Dialogue editor context field bound exceeded");
            output.push_back({{"path", prefix}, {"type", label(*payload)}, {"optional", optional},
                {"scalar", scalar(*payload)}});
        }
        if (auto record = get<TableType>(follow(*payload)))
            for (const auto& [name, field] : record->props)
                if (field.readTy)
                    fields(*field.readTy, prefix.empty() ? name : prefix + "." + name, output, depth + 1, optional);
    }

    void registryFields(const Payloads& payloads, Json& output)
    {
        for (const auto& [name, type] : payloads)
        {
            auto list = Json::array();
            fields(type, "", list);
            output[name] = {{"type", label(type)}, {"fields", std::move(list)}};
        }
    }

    std::optional<TypeId> registry(AstExpr* document, const char* name, const char* tag)
    {
        const auto expression = field(document, name);
        if (!expression)
            return std::nullopt;
        const auto value = actual(expression);
        if (value && isNil(follow(*value)))
            return std::nullopt;
        const auto origin = value ? identity(*value, tag) : std::nullopt;
        if (!origin)
        {
            report(expression, std::string("Dialogue ") + name + " module must export the matching Dialogue." + name + " definition");
            return std::nullopt;
        }
        result.origins[name] = {{"module", origin->module}, {"span", documentSpan(origin->site)}};
        return value;
    }

public:
    DocumentFacts result;

    DocumentCheck(const Module& module, NotNull<BuiltinTypes> builtins,
        std::shared_ptr<FrontendCancellationToken> cancellation, bool strictCharacters = false)
        : module(module), builtins(builtins), cancellation(std::move(cancellation)), strictCharacters(strictCharacters)
    {
        limits.finishTime = TimeTrace::getClock() + 0.2;
        limits.cancellationToken = this->cancellation;
        limits.unifierIterationLimit = 10000;
        limits.instantiationChildLimit = 10000;
        shared.counters.recursionLimit = 128;
        shared.counters.iterationLimit = 10000;
    }

    void run(AstExpr* document)
    {
        auto context = registry(document, "context", kContext);
        auto events = registry(document, "events", kEvents);
        auto actions = registry(document, "actions", kActions);
        if (events)
            eventPayloads = payloads(*events, kEvents);
        if (actions)
            actionPayloads = payloads(*actions, kActions);
        if (context)
        {
            const auto definition = get<TableType>(follow(*context));
            if (definition && definition->instantiatedTypeParams.size() == 4)
            {
                facts = definition->instantiatedTypeParams[0];
                locals = definition->instantiatedTypeParams[1];
                auto verify = [&](const char* name, const char* tag, std::optional<TypeId> actual, TypeId expected) {
                    const auto want = identity(expected, tag);
                    const auto have = actual ? identity(*actual, tag) : std::nullopt;
                    if (bool(want) != bool(have) || (want && have && !(*want == *have)))
                        report(field(document, name) ? field(document, name) : field(document, "context"),
                            std::string("Dialogue document uses a different ") + name + " registry from its context");
                };
                verify("events", kEvents, events, definition->instantiatedTypeParams[2]);
                verify("actions", kActions, actions, definition->instantiatedTypeParams[3]);
                fields(*facts, "context", result.contextFields);
                fields(*locals, "locals", result.contextFields);
            }
        }
        registryFields(eventPayloads, result.events);
        registryFields(actionPayloads, result.actions);
        bindings(field(document, "bindings"));
        nodes(field(document, "nodes"));
    }
};

inline DocumentFacts documentContractFacts(const SourceModule& source, const Module& module,
    NotNull<BuiltinTypes> builtins, const std::shared_ptr<FrontendCancellationToken>& cancellation = {})
{
    // Called only for the trusted dialogue-interface source role. The exact
    // synthetic declaration is generated by core, never authored game code.
    for (auto statement : source.root->body)
        if (auto local = statement->as<AstStatLocal>(); local && local->vars.size == 1 &&
            local->values.size == 1 && local->vars.data[0]->name == "__tuaDocument")
        {
            DocumentCheck checker(module, builtins, cancellation, true);
            checker.run(local->values.data[0]);
            return std::move(checker.result);
        }
    return {};
}
inline ErrorVec programmaticDocumentDiagnostics(const SourceModule& source, const Module& module,
    NotNull<BuiltinTypes> builtins, const std::shared_ptr<FrontendCancellationToken>& cancellation = {})
{
    // A direct authored data constructor can preserve its exact literal JSON
    // payload even when ordinary document input accepts both legacy and
    // registry events. Do not reinterpret arbitrary game expressions.
    if (std::none_of(module.astOriginalCallTypes.begin(), module.astOriginalCallTypes.end(),
        [](const auto& value) {
            const auto function = get<FunctionType>(follow(value.second));
            return function && function->magic && dynamic_cast<const NewPlayer*>(function->magic.get());
        }))
        return {};
    struct Visitor final : AstVisitor
    {
        const SourceModule& source;
        const Module& module;
        NotNull<BuiltinTypes> builtins;
        const std::shared_ptr<FrontendCancellationToken>& cancellation;
        ErrorVec errors;
        size_t budget = 131072;
        Visitor(const SourceModule& source, const Module& module, NotNull<BuiltinTypes> builtins,
            const std::shared_ptr<FrontendCancellationToken>& cancellation)
            : source(source), module(module), builtins(builtins), cancellation(cancellation) {}
        bool visit(AstNode*) override
        {
            if (!budget || (cancellation && cancellation->requested()))
                return false;
            --budget;
            return true;
        }
        bool visit(AstExprCall* call) override
        {
            if (!visit(static_cast<AstNode*>(call)))
                return false;
            const auto original = module.astOriginalCallTypes.find(call->func);
            const auto function = original ? get<FunctionType>(follow(*original)) : nullptr;
            if (!function || !function->magic || !dynamic_cast<const NewPlayer*>(function->magic.get()) ||
                call->self || !call->args.size)
                return true;
            const auto arg = unwrapGroup(call->args.data[0]);
            const auto document = tua_audio::ownedLiteral(arg, source.root);
            if (!document)
                return true;
            DocumentCheck check(module, builtins, cancellation);
            check.run(document);
            for (auto& error : check.result.errors)
                if (std::find(errors.begin(), errors.end(), error) == errors.end())
                    errors.push_back(std::move(error));
            return true;
        }
    } visitor(source, module, builtins, cancellation);
    source.root->visit(&visitor);
    if (!visitor.budget)
        throw std::runtime_error("Dialogue programmatic document check exceeds static qualification bound");
    return std::move(visitor.errors);
}

}
