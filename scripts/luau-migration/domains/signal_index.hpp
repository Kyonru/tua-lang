// M2 trusted Signal domain index. Ordinary expression types are never
// inferred here: lexical bus identity and source-backed operation sites are
// domain facts. Nonliteral payloads use upstream typeof and typed imports.
#pragma once

#include "projection.hpp"
#include "signal_consensus.hpp"

#include <functional>
#include <queue>

namespace tua_domain_spike
{
namespace signal_index
{
inline const std::string bundledModule = "@tua-host-modules/tuasignal.luau";

// Lua strings are byte strings. Decimal escapes preserve non-ASCII and
// arbitrary decoded bytes without inserting invalid UTF-8 into the virtual
// source/JSON boundary (including an event containing an escaped NUL).
inline std::string luaString(const std::string& value)
{
    std::string result = "\"";
    for (unsigned char byte : value)
    {
        if (byte == '"' || byte == '\\')
        {
            result += '\\';
            result += char(byte);
        }
        else if (byte >= 0x20 && byte < 0x7f)
            result += char(byte);
        else
        {
            result += '\\';
            result += char('0' + byte / 100);
            result += char('0' + (byte / 10) % 10);
            result += char('0' + byte % 10);
        }
    }
    return result + "\"";
}

inline std::string eventLabel(const std::string& value)
{
    // Preserve the real human-readable event name when valid UTF-8; an
    // arbitrary Lua byte string still has a lossless escaped presentation.
    try
    {
        Json(value).dump();
        return value;
    }
    catch (const Json::type_error&)
    {
        return luaString(value);
    }
}

struct Value
{
    enum Kind
    {
        Unknown,
        Factory,
        Require,
        Bus,
        Record,
        RuntimeModule,
    };
    Kind kind = Unknown;
    std::string bus;
    std::shared_ptr<std::map<std::string, Value>> members;
    std::map<std::string, std::string> exportedTypes;

    Json fingerprint() const
    {
        size_t budget = 4096;
        return fingerprint(budget, 0);
    }

    Json fingerprint(size_t& budget, size_t depth) const
    {
        if (budget == 0 || depth > 64)
            throw std::runtime_error("Signal exported record index exceeds bound");
        --budget;
        Json children = Json::object();
        if (members)
            for (const auto& [name, member] : *members)
                children[luaString(name)] = member.fingerprint(budget, depth + 1);
        return Json::array({int(kind), bus, children, exportedTypes});
    }
};

struct Constructor
{
    std::string id;
    Location callee;
};

struct Operation
{
    std::string module;
    std::string bus;
    std::string method;
    std::string event;
    Location eventSpan;
    Location call;
    Location receiver;
    Location throughOpen;
    Location methodName;
    Position statement;
    bool moduleScope = false;
    bool inlineCallback = false;
    bool annotatedCallback = false;
    bool tailPack = false;
    bool parenthesized = true;
    bool incompleteArguments = false;
    std::optional<Position> unannotatedVarargAt;
    size_t fixedCallbackParameters = 0;
    std::vector<std::string> callbackNames;
    std::vector<std::pair<Position, size_t>> unannotatedCallbackParameters;
    size_t argumentCount = 0;
    std::optional<std::vector<std::string>> explicitPayload;
    std::optional<std::vector<std::string>> knownPayload;
    std::vector<Location> arguments;
};

struct ModuleFacts
{
    Value exported;
    std::vector<Constructor> constructors;
    std::vector<Operation> operations;
    std::map<std::string, Json> dependencies;
    bool unresolvedModuleCycle = false;
    bool singleModuleReturn = false;
};

struct CachedModule
{
    std::string source;
    std::map<std::string, std::string> edges;
    ModuleFacts facts;
    bool bundledSignalModule = false;
};

inline std::string sourceText(const std::string& text, const Location& span)
{
    const size_t begin = offset(text, span.begin);
    const size_t end = offset(text, span.end);
    if (end < begin || !boundary(text, begin) || !boundary(text, end))
        throw std::runtime_error("Invalid Signal source anchor");
    return text.substr(begin, end - begin);
}

// Module-local extraction owns the parser allocator. Cached facts contain
// only owned values, canonical identities, and original coordinates.
class Extractor
{
public:
    using Resolve = std::function<const ModuleFacts*(const std::string&)>;
    Extractor(std::string module, const std::string& source,
        const std::map<std::string, std::string>& edges, Resolve resolve, bool allowIncomplete, bool globalFactory)
        : module(std::move(module))
        , source(source)
        , edges(edges)
        , resolve(std::move(resolve))
        , allowIncomplete(allowIncomplete)
        , factoryEnabled(globalFactory)
    {
    }

    ModuleFacts run()
    {
        Allocator allocator;
        AstNameTable names(allocator);
        auto parsed = Parser::parse(source.data(), source.size(), names, allocator);
        if (!parsed.root || (!parsed.errors.empty() && !allowIncomplete))
            throw std::runtime_error("Signal index requires validated complete source");
        recovering = !parsed.errors.empty();
        for (const auto& error : parsed.errors)
            if (error.getMessage() == "Expected expression after ',' but got ')' instead")
                missingArgumentClosers.insert(error.getLocation().end);
        block(parsed.root, true);
        // A synthetic type-only import still goes through upstream require
        // checking. It is only legal when the authored producer already
        // has a guaranteed single module return. Returnless game scripts,
        // multi-result tails and conditional/early non-single returns keep
        // their ordinary runtime/module semantics via checked capture.
        struct ModuleReturns : AstVisitor
        {
            bool single = true;
            bool visit(AstStatReturn* returned) override
            {
                single &= returned->list.size == 1 && !returned->list.data[0]->is<AstExprCall>() &&
                    !returned->list.data[0]->is<AstExprVarargs>();
                return false;
            }
            bool visit(AstExprFunction*) override { return false; }
            bool visit(AstType*) override { return false; }
        } returns;
        if (parsed.errors.empty() && parsed.root->body.size && parsed.root->body.data[parsed.root->body.size - 1]->is<AstStatReturn>())
        {
            parsed.root->visit(&returns);
            facts.singleModuleReturn = returns.single;
        }
        facts.exported.exportedTypes = std::move(exportedTypes);
        return std::move(facts);
    }

private:
    std::string module;
    const std::string& source;
    const std::map<std::string, std::string>& edges;
    Resolve resolve;
    bool allowIncomplete;
    bool factoryEnabled;
    ModuleFacts facts;
    std::map<const AstLocal*, Value> bindings;
    std::map<std::string, Value> namedBindings;
    std::map<const AstLocal*, std::string> annotatedLocals;
    std::map<std::string, std::string> types;
    std::map<std::string, std::string> exportedTypes;
    std::set<const AstExpr*> seen;
    std::map<const AstExpr*, Value> expressionCache;
    bool requireEnabled = true;
    bool recovering = false;
    std::set<Position> missingArgumentClosers;
    unsigned nestedDepth = 0;

    std::string annotation(AstType* type)
    {
        if (!type)
            return {};
        if (auto reference = type->as<AstTypeReference>())
        {
            if (reference->hasParameterList)
                return {};
            const std::string name = reference->name.value;
            if (reference->prefix)
            {
                auto imported = namedBindings.find(reference->prefix->value);
                if (imported != namedBindings.end())
                    if (auto found = imported->second.exportedTypes.find(name); found != imported->second.exportedTypes.end())
                        return found->second;
                return {};
            }
            if (primitive(name) || name == "nil" || name == "unknown" || name == "never" || name == "any")
                return name;
            if (auto found = types.find(name); found != types.end())
                return found->second;
            return {};
        }
        if (auto singleton = type->as<AstTypeSingletonString>())
            return luaString(std::string(singleton->value.data, singleton->value.size));
        if (auto singleton = type->as<AstTypeSingletonBool>())
            return singleton->value ? "true" : "false";
        auto aggregate = [&](const auto& parts, const char* delimiter) -> std::string {
            std::vector<std::string> rendered;
            for (AstType* part : parts)
            {
                auto value = annotation(part);
                if (value.empty())
                    return {};
                rendered.push_back(std::move(value));
            }
            return "(" + join(rendered, delimiter) + ")";
        };
        if (auto either = type->as<AstTypeUnion>())
            return aggregate(either->types, " | ");
        if (auto both = type->as<AstTypeIntersection>())
            return aggregate(both->types, " & ");
        if (auto table = type->as<AstTypeTable>())
        {
            if (table->indexer)
                return {};
            std::map<std::string, std::string> properties;
            for (const auto& property : table->props)
            {
                const std::string name = property.name.value;
                auto value = annotation(property.type);
                if (value.empty() || property.access != AstTableAccess::ReadWrite)
                    return {};
                if (!safeName(name))
                    return {}; // quoted structural property syntax remains unqualified
                properties.emplace(name, std::move(value));
            }
            std::vector<std::string> fields;
            for (const auto& [name, value] : properties)
                fields.push_back(name + ": " + value);
            return "{ " + join(fields, ", ") + " }";
        }
        // Unsupported explicit annotations are not guessed. A production
        // schema extractor must preserve arbitrary upstream type syntax.
        return {};
    }

    std::string knownType(AstExpr* expression)
    {
        if (expression->is<AstExprConstantBool>())
            return "boolean";
        if (expression->is<AstExprConstantNumber>())
            return "number";
        if (expression->is<AstExprConstantString>())
            return "string";
        if (expression->is<AstExprConstantNil>())
            return "nil";
        if (auto local = expression->as<AstExprLocal>())
            if (auto found = annotatedLocals.find(local->local); found != annotatedLocals.end())
                return found->second;
        return {};
    }

    Value imported(const std::string& literal)
    {
        auto edge = edges.find(literal);
        if (edge == edges.end())
            return {};
        const auto* dependency = resolve(edge->second);
        if (!dependency)
        {
            facts.unresolvedModuleCycle = true;
            facts.dependencies[edge->second] = nullptr;
            return {};
        }
        facts.dependencies[edge->second] = dependency->exported.fingerprint();
        return dependency->exported;
    }

    void binding(AstLocal* local, Value value)
    {
        if (local->annotation)
        {
            auto type = annotation(local->annotation);
            if (!type.empty())
                annotatedLocals[local] = std::move(type);
        }
        namedBindings[local->name.value] = value;
        bindings[local] = std::move(value);
    }

    void invalidateAssignment(AstExpr* target)
    {
        if (auto global = target->as<AstExprGlobal>())
        {
            if (std::string_view(global->name.value) == "signal")
                factoryEnabled = false;
            else if (std::string_view(global->name.value) == "require")
                requireEnabled = false;
        }
        else if (auto local = target->as<AstExprLocal>())
        {
            bindings.erase(local->local);
            namedBindings.erase(local->local->name.value);
            annotatedLocals.erase(local->local);
        }
        else if (auto member = target->as<AstExprIndexName>())
            invalidateAssignment(member->expr);
        else if (auto member = target->as<AstExprIndexExpr>())
            invalidateAssignment(member->expr);
    }

    Value expression(AstExpr* expr, Position statement, bool moduleScope)
    {
        if (auto found = expressionCache.find(expr); found != expressionCache.end())
            return found->second;
        auto result = resolveExpression(expr, statement, moduleScope);
        expressionCache.emplace(expr, result);
        return result;
    }

    Value resolveExpression(AstExpr* expr, Position statement, bool moduleScope)
    {
        if (auto global = expr->as<AstExprGlobal>())
        {
            if (factoryEnabled && std::string_view(global->name.value) == "signal")
                return {Value::Factory};
            if (requireEnabled && std::string_view(global->name.value) == "require")
                return {Value::Require};
        }
        if (auto local = expr->as<AstExprLocal>())
        {
            if (auto found = bindings.find(local->local); found != bindings.end())
                return found->second;
        }
        if (auto table = expr->as<AstExprTable>())
        {
            Value value{Value::Record};
            value.members = std::make_shared<std::map<std::string, Value>>();
            for (const auto& item : table->items)
            {
                auto member = expression(item.value, statement, moduleScope);
                if (item.kind == AstExprTable::Item::Record && item.key)
                    if (auto key = literal(item.key))
                        value.members->emplace(*key, std::move(member));
            }
            return value;
        }
        if (auto member = expr->as<AstExprIndexName>())
        {
            auto receiver = expression(member->expr, statement, moduleScope);
            if (receiver.kind == Value::RuntimeModule && member->index == "new")
                return {Value::Factory};
            if (receiver.kind == Value::Record && receiver.members)
                if (auto found = receiver.members->find(member->index.value); found != receiver.members->end())
                    return found->second;
        }
        if (auto member = expr->as<AstExprIndexExpr>())
        {
            auto receiver = expression(member->expr, statement, moduleScope);
            if (receiver.kind == Value::RuntimeModule && literal(member->index) == "new")
                return {Value::Factory};
            if (receiver.kind == Value::Record && receiver.members)
                if (auto name = literal(member->index))
                    if (auto found = receiver.members->find(*name); found != receiver.members->end())
                        return found->second;
        }
        if (auto function = expr->as<AstExprFunction>())
        {
            // Lexical capture of an existing bus is safe; function-local
            // assignments don't mutate our module-level static environment.
            auto oldBindings = bindings;
            auto oldNamed = namedBindings;
            auto oldTypes = types;
            auto oldAnnotated = annotatedLocals;
            for (auto arg : function->args)
                binding(arg, {});
            block(function->body, false);
            for (auto it = oldBindings.begin(); it != oldBindings.end();)
                if (!bindings.count(it->first))
                {
                    oldNamed.erase(it->first->name.value);
                    oldAnnotated.erase(it->first);
                    it = oldBindings.erase(it);
                }
                else
                    ++it;
            bindings = std::move(oldBindings);
            namedBindings = std::move(oldNamed);
            types = std::move(oldTypes);
            annotatedLocals = std::move(oldAnnotated);
            return {};
        }
        if (auto call = expr->as<AstExprCall>())
        {
            auto callee = expression(call->func, statement, moduleScope);
            if (callee.kind == Value::Require && call->args.size == 1)
                if (auto path = literal(call->args.data[0]))
                    return imported(*path);
            if ((callee.kind == Value::Factory || callee.kind == Value::RuntimeModule) &&
                !call->self && call->args.size == 0)
            {
                // The source-order construction ordinal is stable across
                // unrelated ordinary edits. Full persistent AST identity
                // across constructor insertions/reordering remains M4 work.
                std::string id = module + "#" + std::to_string(facts.constructors.size());
                facts.constructors.push_back({id, call->func->location});
                return {Value::Bus, std::move(id)};
            }
            if (auto member = call->func->as<AstExprIndexName>())
            {
                auto receiver = expression(member->expr, statement, moduleScope);
                if (receiver.kind == Value::Bus && call->self && call->args.size >= 1 && seen.insert(expr).second)
                    operation(receiver.bus, member, call, statement, moduleScope);
            }
            for (auto argument : call->args)
                expression(argument, statement, false);
        }
        return {};
    }

    void operation(const std::string& bus, AstExprIndexName* member, AstExprCall* call, Position statement, bool moduleScope)
    {
        std::string method = member->index.value;
        if (method == "register")
            method = "on";
        if (method == "remove")
            method = "off";
        auto event = literal(call->args.data[0]);
        if (!event || call->args.size > 16)
            return; // documented dynamic event boundary
        const size_t afterOpen = offset(source, call->argLocation.begin);
        const bool parenthesized = afterOpen != 0 && source[afterOpen - 1] == '(';
        // Standard Lua string-argument shorthand is a genuine one-argument
        // call. The projection adds the missing closing parenthesis privately.
        if (!parenthesized && (call->args.size != 1 || !call->args.data[0]->is<AstExprConstantString>()))
            return;
        const Position end = parenthesized ? positionAt(source, afterOpen) : call->args.data[0]->location.begin;
        Operation operation{module, bus, method, *event, call->args.data[0]->location,
            call->location, member->expr->location, Location(member->opPosition, end),
            member->indexLocation, statement, moduleScope};
        operation.parenthesized = parenthesized;
        operation.argumentCount = call->args.size;
        // A recovered emit remains a checked use of the event. Its
        // incomplete argument pack cannot establish the event contract.
        if (method == "emit" && parenthesized && recovering)
        {
            const size_t end = offset(source, call->argLocation.end);
            operation.incompleteArguments = end == 0 || source[end - 1] != ')' ||
                missingArgumentClosers.count(call->argLocation.end) ||
                std::any_of(call->args.begin(), call->args.end(), [](const AstExpr* argument) {
                    return argument->is<AstExprError>();
                });
        }
        if (call->args.size > 1)
        {
            auto tail = call->args.data[call->args.size - 1];
            operation.tailPack = tail->is<AstExprCall>() || tail->is<AstExprVarargs>();
        }
        if (method == "emit")
        {
            std::vector<std::string> payload;
            bool known = true;
            for (size_t i = 1; i < call->args.size; ++i)
            {
                operation.arguments.push_back(call->args.data[i]->location);
                auto type = knownType(call->args.data[i]);
                if (type.empty())
                    known = false;
                payload.push_back(std::move(type));
            }
            if (known)
                operation.knownPayload = std::move(payload);
        }
        else if ((method == "on" || method == "once" || method == "declare" || method == "off") && call->args.size == 2)
        {
            if (auto callback = call->args.data[1]->as<AstExprFunction>())
            {
                operation.inlineCallback = true;
                operation.fixedCallbackParameters = callback->args.size;
                if (callback->vararg && !callback->varargAnnotation)
                    operation.unannotatedVarargAt = callback->varargLocation.end;
                // off/remove does not establish a schema; its callback
                // still receives the established event's exact context.
                const bool establishing = method != "off";
                // A partially annotated listener is not an establishing
                // schema. Its remaining parameters receive the same
                // contextual payload as a wholly unannotated listener.
                operation.annotatedCallback = establishing && (!callback->vararg || bool(callback->varargAnnotation));
                std::vector<std::string> payload;
                bool known = establishing && !callback->vararg;
                size_t index = 0;
                for (auto arg : callback->args)
                {
                    if (establishing)
                        operation.callbackNames.emplace_back(arg->name.value);
                    if (!arg->annotation)
                        operation.unannotatedCallbackParameters.emplace_back(arg->location.end, index);
                    ++index;
                    operation.annotatedCallback &= bool(arg->annotation);
                    auto type = annotation(arg->annotation);
                    if (type.empty())
                        known = false;
                    payload.push_back(std::move(type));
                }
                if (known)
                    operation.explicitPayload = std::move(payload);
            }
        }
        facts.operations.push_back(std::move(operation));
    }

    void nested(AstStatBlock* body)
    {
        auto oldBindings = bindings;
        auto oldNamed = namedBindings;
        auto oldTypes = types;
        auto oldAnnotated = annotatedLocals;
        block(body, false);
        // Assignments conservatively invalidate any previously known binding
        // killed in a branch. Never invent a bus alias from branch values.
        for (auto it = oldBindings.begin(); it != oldBindings.end();)
            if (!bindings.count(it->first))
            {
                oldNamed.erase(it->first->name.value);
                oldAnnotated.erase(it->first);
                it = oldBindings.erase(it);
            }
            else
                ++it;
        bindings = std::move(oldBindings);
        namedBindings = std::move(oldNamed);
        types = std::move(oldTypes);
        annotatedLocals = std::move(oldAnnotated);
    }

    void statement(AstStat* stat, bool moduleScope)
    {
        const Position anchor = stat->location.begin;
        if (auto alias = stat->as<AstStatTypeAlias>())
        {
            if (alias->generics.size == 0 && alias->genericPacks.size == 0)
                if (auto type = annotation(alias->type); !type.empty())
                {
                    types[alias->name.value] = type;
                    if (moduleScope && alias->exported)
                        exportedTypes[alias->name.value] = std::move(type);
                }
        }
        else if (auto local = stat->as<AstStatLocal>())
        {
            std::vector<Value> values;
            for (auto value : local->values)
                values.push_back(expression(value, anchor, moduleScope));
            for (size_t i = 0; i < local->vars.size; ++i)
                binding(local->vars.data[i], i < values.size() ? std::move(values[i]) : Value{});
        }
        else if (auto expr = stat->as<AstStatExpr>())
            expression(expr->expr, anchor, moduleScope);
        else if (auto fn = stat->as<AstStatLocalFunction>())
        {
            binding(fn->name, {});
            expression(fn->func, anchor, false);
        }
        else if (auto fn = stat->as<AstStatFunction>())
        {
            invalidateAssignment(fn->name);
            expression(fn->func, anchor, false);
        }
        else if (auto returned = stat->as<AstStatReturn>())
        {
            for (size_t i = 0; i < returned->list.size; ++i)
            {
                auto value = expression(returned->list.data[i], anchor, moduleScope);
                if (moduleScope && returned->list.size == 1)
                    facts.exported = std::move(value);
            }
        }
        else if (auto assigned = stat->as<AstStatAssign>())
        {
            for (auto value : assigned->values)
                expression(value, anchor, moduleScope);
            for (auto target : assigned->vars)
                invalidateAssignment(target);
        }
        else if (auto assigned = stat->as<AstStatCompoundAssign>())
        {
            expression(assigned->value, anchor, moduleScope);
            invalidateAssignment(assigned->var);
        }
        else if (auto body = stat->as<AstStatBlock>())
            nested(body);
        else if (auto branch = stat->as<AstStatIf>())
        {
            expression(branch->condition, anchor, false);
            nested(branch->thenbody);
            if (branch->elsebody)
                statement(branch->elsebody, false);
        }
        else if (auto loop = stat->as<AstStatWhile>())
        {
            expression(loop->condition, anchor, false);
            nested(loop->body);
        }
        else if (auto loop = stat->as<AstStatRepeat>())
            nested(loop->body);
        else if (auto loop = stat->as<AstStatFor>())
            nested(loop->body);
        else if (auto loop = stat->as<AstStatForIn>())
            nested(loop->body);
    }

    void block(AstStatBlock* body, bool moduleScope)
    {
        if (++nestedDepth > 128)
            throw std::runtime_error("Signal lexical extraction exceeded depth bound");
        for (auto stat : body->body)
            statement(stat, moduleScope);
        --nestedDepth;
    }
};
} // namespace signal_index

class SignalIndexCache
{
public:
    using Facts = signal_index::ModuleFacts;
    size_t scanned = 0;
    size_t reused = 0;
    size_t moduleCycles = 0;
    std::set<std::string> scannedModules;
    using EventIdentity = std::pair<std::string, std::string>;
    struct PackBinding
    {
        EventIdentity event;
        std::string name;
        size_t fixedParameters;
        // Static explicit schema aliases refer to a real generated host
        // FunctionType; inferred aliases use the checked contract arena.
        std::string staticSchema;
    };
    std::set<EventIdentity> capturedEvents, capturedExplicitEvents;
    std::map<std::string, std::pair<std::string, std::string>> busDefinitions;
    std::map<EventIdentity, std::vector<std::string>> editorPayloadNames;
    std::map<std::string, EventIdentity> editorEmitters;
    std::map<std::string, std::vector<PackBinding>> packBindings;
    struct ParameterBinding
    {
        EventIdentity event;
        std::string name;
        size_t parameter;
    };
    std::map<std::string, std::vector<ParameterBinding>> parameterBindings;
    size_t projectionGeneration = 0;

    void beginProjection()
    {
        ++projectionGeneration;
        capturedEvents.clear();
        capturedExplicitEvents.clear();
        busDefinitions.clear();
        editorPayloadNames.clear();
        editorEmitters.clear();
        packBindings.clear();
        parameterBindings.clear();
    }

    void update(const Json& request)
    {
        allowIncomplete = request.value("allowIncomplete", false);
        bundledSignalModule = request.value("bundledSignalModule", std::string{});
        // Cached extractions of every module depend on who owns this name.
        if (const bool available = !request.value("signalGlobalOwned", false); available != globalFactory)
        {
            globalFactory = available;
            modules.clear();
        }
        scanned = reused = moduleCycles = 0;
        scannedModules.clear();
        done.clear();
        active.clear();
        sources.clear();
        edges.clear();
        for (const auto& [module, text] : request.at("sources").items())
            sources.emplace(module, text.get<std::string>());
        for (const auto& edge : request.at("edges"))
            edges[edge.at("from")][edge.at("literal")] = edge.at("to");
        for (auto it = modules.begin(); it != modules.end();)
            if (!sources.count(it->first))
                it = modules.erase(it);
            else
                ++it;
        for (const auto& [module, _] : sources)
            resolve(module);
        sources.clear();
        edges.clear();
    }

    const std::map<std::string, signal_index::CachedModule>& facts() const
    {
        return modules;
    }

private:
    std::map<std::string, std::string> sources;
    std::map<std::string, std::map<std::string, std::string>> edges;
    std::map<std::string, signal_index::CachedModule> modules;
    std::set<std::string> active, done;
    bool allowIncomplete = false;
    bool globalFactory = true;
    std::string bundledSignalModule;

    const Facts* resolve(const std::string& module)
    {
        if (!sources.count(module))
            return nullptr;
        if (done.count(module))
            return &modules.at(module).facts;
        if (!active.insert(module).second)
        {
            ++moduleCycles;
            return nullptr;
        }
        if (active.size() > 256)
            throw std::runtime_error("Signal module dependency depth exceeds bound");
        auto old = modules.find(module);
        const bool bundled = module == bundledSignalModule;
        bool valid = old != modules.end() && old->second.source == sources.at(module) &&
            old->second.edges == edges[module] && old->second.bundledSignalModule == bundled;
        if (valid)
        {
            for (const auto& [dependency, fingerprint] : old->second.facts.dependencies)
            {
                const auto* facts = resolve(dependency);
                const Json current = facts ? facts->exported.fingerprint() : Json(nullptr);
                if (current != fingerprint)
                    valid = false;
            }
        }
        if (valid)
            ++reused;
        else
        {
            signal_index::Extractor extract(module, sources.at(module), edges[module],
                [&](const std::string& dependency) { return resolve(dependency); }, allowIncomplete, globalFactory);
            auto facts = extract.run();
            if (bundled)
                facts.exported = {signal_index::Value::RuntimeModule};
            modules[module] = {sources.at(module), edges[module], std::move(facts), bundled};
            ++scanned;
            scannedModules.insert(module);
        }
        active.erase(module);
        done.insert(module);
        return &modules.at(module).facts;
    }
};

namespace signal_index
{
using EventIdentity = std::pair<std::string, std::string>;

class Projection
{
public:
    Projection(Json& request, ProjectionMapping& mapping, SignalIndexCache& cache)
        : request(request)
        , mapping(mapping)
        , cache(cache)
    {
    }

    void run()
    {
        mapping.requested = true;
        mapping.sourceAwareSignalIndex = true;
        const bool production = request.value("production", false);
        const size_t sourceLimit = production ? 4096 : 128;
        const size_t sourceBytes = production ? 32 * 1024 * 1024 : 1024 * 1024;
        const size_t definitionLimit = production ? 8 * 1024 * 1024 : 1024 * 1024;
        const size_t projectionLimit = production ? 32 * 1024 * 1024 : 2 * 1024 * 1024;
        const size_t busLimit = production ? 1024 : 128;
        const size_t operationLimit = production ? 8192 : 512;
        const size_t eventLimit = production ? 4096 : 512;
        const size_t editLimit = production ? 32768 : 4096;
        if (request.at("sources").size() > sourceLimit)
            throw std::runtime_error("Signal index source count exceeds bound");
        size_t originalBytes = 0;
        for (auto& [module, text] : request.at("sources").items())
        {
            std::string source = text.get<std::string>();
            originalBytes += source.size();
            if (originalBytes > sourceBytes || source.find(prefix) != std::string::npos)
                throw std::runtime_error("Signal index source bound or reserved name collision");
            mapping.modules[module].original = std::move(source);
            moduleNumbers.emplace(module, moduleNumbers.size());
        }
        for (const auto& edge : request.at("edges"))
            graph[edge.at("from")].insert(edge.at("to"));
        // Host lifecycle facts use the same authored-range projection
        // and source-owner mapping as Signal contracts, with no second
        // analyzer or emitted helper.
        size_t loveConfigEdits = 0;
        if (request.contains("loveConfigEdits"))
            for (const auto& [module, edits] : request.at("loveConfigEdits").items())
                for (const auto& edit : edits)
                {
                    const auto at = edit.at("at").get<size_t>();
                    if (!mapping.modules.count(module) || !boundary(mapping.modules.at(module).original, at)
                        || ++loveConfigEdits > editLimit)
                        throw std::runtime_error("Invalid or excessive LÖVE configuration projection");
                    insertions[module][at] += edit.at("text").get<std::string>();
                }
        cache.update(request);
        cache.beginProjection();
        size_t operations = 0;
        for (const auto& [module, record] : cache.facts())
        {
            for (const auto& constructor : record.facts.constructors)
            {
                size_t id = busNames.size();
                if (id >= busLimit)
                    throw std::runtime_error("Signal bus index exceeds bound");
                const std::string name = prefix + "IndexedBus" + std::to_string(id);
                busNames.emplace(constructor.id, name);
                const std::string factory = prefix + "IndexedFactory" + std::to_string(id);
                cache.busDefinitions[constructor.id] = {name, factory};
                definitions += busDefinition(name);
                // Keep the original constructor expression and its binding
                // occurrence in the upstream AST. v2 lowering depends on
                // real global/local usage, not a guessed implicit import.
                definitions += "declare function " + factory + "<T>(factory: T): () -> " + name + "\n";
                insert(module, constructor.callee.begin, factory + "(");
                insert(module, constructor.callee.end, ")");
            }
            for (const auto& operation : record.facts.operations)
            {
                if (++operations > operationLimit)
                    throw std::runtime_error("Signal operation index exceeds bound");
                groups[{operation.bus, operation.event}].push_back(&operation);
            }
        }
        if (groups.size() > eventLimit)
            throw std::runtime_error("Signal event index exceeds bound");
        mapping.stats = {
            {"modulesScanned", cache.scanned}, {"modulesReused", cache.reused},
            {"scannedModules", cache.scannedModules}, {"moduleCycles", cache.moduleCycles},
            {"originalBytes", originalBytes}, {"projectedBytes", originalBytes}, {"buses", busNames.size()},
            {"events", groups.size()}, {"sourceEdits", 0}, {"generatedDefinitionBytes", 0},
            {"syntheticEdges", 0}, {"nonliteralEvents", 0}, {"capturedEvents", 0}, {"inferredConflicts", Json::array()},
            {"unqualifiedEvents", Json::array()},
        };
        mapping.stats["loveConfigEdits"] = loveConfigEdits;
        if (busNames.empty() && loveConfigEdits == 0)
            return;
        // Explicitly generated site constructors preserve the real resolved
        // bus identities. Source aliases still refer to the ordinary host
        // constructor; the dynamic signature follows the documented
        // unresolved-bus contract, not a fallback for known static sites.
        std::vector<std::string> all;
        for (const auto& [_, bus] : busNames)
            all.push_back(bus);
        if (!busNames.empty() && !request.value("signalHostDefined", false))
            definitions += "declare function signal(): " + join(all, " | ") + "\n";
        size_t eventId = 0;
        for (const auto& [identity, sites] : groups)
            event(identity, sites, eventId++);
        mapping.stats["syntheticEdges"] = syntheticEdges.size();
        mapping.stats["capturedEvents"] = cache.capturedEvents.size();
        for (const auto& [edge, target] : syntheticEdges)
            request["edges"].push_back({{"from", edge.first}, {"literal", edge.second}, {"to", target}});
        if (definitions.size() > definitionLimit)
            throw std::runtime_error("Signal index definitions exceed bound");
        for (const auto& [module, edits] : insertions)
        {
            auto& source = mapping.modules.at(module);
            for (const auto& [at, inserted] : edits)
                source.edits.push_back({at, at, inserted});
        }
        mapping.entry = request.at("entry").get<std::string>();
        mapping.applied = true;
        size_t projectedBytes = 0, edits = 0;
        for (auto& [module, source] : mapping.modules)
        {
            source.finish();
            projectedBytes += source.projected.size();
            edits += source.edits.size();
            if (projectedBytes > projectionLimit || edits > editLimit)
                throw std::runtime_error("Signal projection exceeds bound");
            request["sources"][module] = source.projected;
        }
        request["definitions"] = request.at("definitions").get<std::string>() + "\n" + definitions;
        mapping.stats["projectedBytes"] = projectedBytes;
        mapping.stats["sourceEdits"] = edits;
        mapping.stats["generatedDefinitionBytes"] = definitions.size();
        auto& entry = mapping.modules.at(mapping.entry);
        for (auto& query : request.at("queries"))
        {
            Position original(query.at("line"), query.at("column"));
            Position projected = positionAt(entry.projected, entry.toProjected(offset(entry.original, original)));
            query["line"] = projected.line;
            query["column"] = projected.column;
        }
    }

private:
    Json& request;
    ProjectionMapping& mapping;
    SignalIndexCache& cache;
    std::string definitions;
    std::map<std::string, std::string> busNames;
    std::map<EventIdentity, std::vector<const Operation*>> groups;
    std::map<std::string, std::map<size_t, std::string>> insertions;
    std::map<std::string, std::set<std::string>> graph;
    std::map<std::pair<std::string, std::string>, std::string> syntheticEdges;
    std::map<std::string, size_t> moduleNumbers;
    size_t selectorCount = 0;

    std::string busDefinition(const std::string& name)
    {
        // All methods exist for dynamic calls. Every known static schema uses
        // a source-backed exact selector, including emit, so permissive
        // unknown tails cannot accept an incorrect statically typed payload.
        const std::string generic = "<T...>(" + name + ", string, (T...) -> ()) -> ((T...) -> ())";
        const std::string optional = "<T...>(" + name + ", string, ((T...) -> ())?) -> ()";
        const std::string patternArgs = "self: " + name + ", pattern: string";
        const std::string patternHandler = "<T...>(" + patternArgs + ", handler: (T...) -> ()) -> ((T...) -> ())";
        const std::string optionalPatternHandler =
            "<T...>(" + patternArgs + ", handler: ((T...) -> ())?) -> ()";
        return "export type " + name + " = { emit: (" + name + ", string, ...unknown) -> (), on: " +
            generic + ", once: " + generic + ", register: " + generic + ", off: " + optional +
            ", remove: " + optional + ", clear: (" + name + ", string?) -> (), has: (" + name +
            ", string) -> boolean, listeners: (" + name + ", string) -> { (...unknown) -> () }, declare: ((" +
            name + ", string) -> " + name + ") & (" + generic + "), onPattern: " + patternHandler +
            ", registerPattern: " + patternHandler + ", emitPattern: (" + patternArgs + ", ...unknown) -> (), offPattern: " +
            optionalPatternHandler + ", removePattern: " + optionalPatternHandler +
            ", clearPattern: (" + patternArgs + ") -> () }\n";
    }

    static bool reaches(const std::map<std::string, std::set<std::string>>& graph,
        const std::string& from, const std::string& to)
    {
        std::set<std::string> visited;
        std::queue<std::string> pending;
        pending.push(from);
        while (!pending.empty())
        {
            auto module = pending.front();
            pending.pop();
            if (module == to)
                return true;
            if (!visited.insert(module).second)
                continue;
            if (auto found = graph.find(module); found != graph.end())
                for (const auto& neighbor : found->second)
                    pending.push(neighbor);
        }
        return false;
    }

    static Json eventLocation(const EventIdentity& identity, const Operation& site)
    {
        return {{"bus", identity.first}, {"event", eventLabel(identity.second)}, {"module", site.module},
            {"span", {{"start", {site.eventSpan.begin.line, site.eventSpan.begin.column}},
                {"end", {site.eventSpan.end.line, site.eventSpan.end.column}}}}};
    }

    void unqualified(const EventIdentity& identity, const Operation& site, const char* reason)
    {
        auto value = eventLocation(identity, site);
        value["reason"] = reason;
        mapping.stats["unqualifiedEvents"].push_back(std::move(value));
    }

    void conflict(const EventIdentity& identity, const Operation& site)
    {
        auto value = eventLocation(identity, site);
        mapping.diagnostics.push_back({
            {"module", site.module}, {"origin", "domain"}, {"code", "TL5005"}, {"span", value["span"]},
            {"message", "Conflicting static signal payload schema for " + eventLabel(identity.second)},
        });
    }

    void insert(const std::string& module, Position at, std::string text)
    {
        auto& source = mapping.modules.at(module);
        const size_t position = offset(source.original, at);
        if (!boundary(source.original, position))
            throw std::runtime_error("Signal index invalid insertion boundary");
        insertions[module][position] += std::move(text);
    }

    void replaceCall(const Operation& operation, const std::string& function)
    {
        auto& source = mapping.modules.at(operation.module);
        insert(operation.module, operation.receiver.begin, function + "(");
        source.replace(operation.throughOpen, ", ");
        if (!operation.parenthesized)
            insert(operation.module, operation.call.end, ")");
        mapping.editorMethods[operation.module].emplace(function, operation.methodName);
        if (operation.method == "emit")
        {
            EventIdentity event{operation.bus, operation.event};
            if (cache.editorPayloadNames.count(event))
                cache.editorEmitters.emplace(function, std::move(event));
        }
    }

    struct Signature
    {
        std::vector<std::string> arguments;
        std::string result;
    };

    std::optional<Signature> signature(const Operation& site, const std::vector<std::string>& payload)
    {
        const auto& name = busNames.at(site.bus);
        const std::string handler = "(" + join(payload, ", ") + ") -> ()";
        Signature sig{{name, luaString(site.event)}, "()"};
        if (site.method == "emit")
            sig.arguments.insert(sig.arguments.end(), payload.begin(), payload.end());
        else if ((site.method == "on" || site.method == "once" || site.method == "declare") && site.argumentCount == 2)
        {
            sig.arguments.push_back(handler);
            sig.result = "(" + handler + ")";
        }
        else if (site.method == "off" && site.argumentCount == 2)
            sig.arguments.push_back(handler);
        else if (site.method == "listeners")
            sig.result = "{ " + handler + " }";
        else
            return std::nullopt;
        return sig;
    }

    void staticSite(const Operation& site, const std::vector<std::string>& payload)
    {
        if (auto sig = signature(site, payload))
        {
            const std::string selector = prefix + "IndexedUse" + std::to_string(selectorCount++);
            replaceCall(site, selector);
            definitions += "declare " + selector + ": (" + join(sig->arguments, ", ") + ") -> " + sig->result + "\n";
        }
    }

    std::string localSelector(const std::string& selector, const Signature& signature)
    {
        std::vector<std::string> arguments;
        for (size_t i = 0; i < signature.arguments.size(); ++i)
            arguments.push_back(prefix + "Param" + std::to_string(i) + ": " + signature.arguments[i]);
        // Nonliteral return signatures are real contextual types. The
        // generated functions are never executed or passed to Lua emission.
        std::string result = "local function " + selector + "(" + join(arguments, ", ") + ")";
        if (signature.result == "()")
            return result + "\nend\n";
        // A typed local expression can return the same handler argument
        // for subscriptions. listeners() returns the correctly typed list.
        if (signature.arguments.size() >= 3)
            return result + "\n  return " + prefix + "Param2\nend\n";
        return result + ": " + signature.result + "\n  return {}\nend\n";
    }

    void packBinding(const EventIdentity& identity, const Operation& site, const std::string& schema = {})
    {
        if (!site.unannotatedVarargAt)
            return;
        const auto at = *site.unannotatedVarargAt;
        const std::string alias = prefix + "SignalContractPack" + std::to_string(at.line) + "_" + std::to_string(at.column);
        insert(site.module, at, ": " + alias + "...");
        cache.packBindings[site.module].push_back({identity, alias, site.fixedCallbackParameters, schema});
    }

    void capturedEvent(const EventIdentity& identity, const std::vector<const Operation*>& sites)
    {
        cache.capturedEvents.insert(identity);
        for (const auto* site : sites)
        {
            packBinding(identity, *site);
            // The pinned constraint generator cannot contextually type
            // optional/intersection callback overloads before solving.
            // Bind the actual concrete parameter TypeId at the authored
            // unannotated parameter, not a printed/guessed type.
            if (site->method == "declare" || site->method == "off")
                for (const auto& [at, parameter] : site->unannotatedCallbackParameters)
                {
                    const std::string alias = prefix + "SignalContractParam" + std::to_string(at.line) + "_" + std::to_string(at.column);
                    insert(site->module, at, ": " + alias);
                    cache.parameterBindings[site->module].push_back({identity, alias, parameter});
                }
        }
    }

    void nonliteral(const EventIdentity& identity, const std::vector<const Operation*>& sites,
        const std::vector<const Operation*>& producers, size_t id)
    {
        const size_t arity = producers.front()->arguments.size();
        for (const auto* producer : producers)
            if (!producer->moduleScope || producer->tailPack)
            {
                capturedEvent(identity, sites);
                return;
            }
        // Plan the whole domain event's analysis edges atomically. A valid
        // authored runtime cycle is not a source error; this projection path
        // cannot qualify an additional cyclic type dependency yet.
        // Build one deduplicated dependency set, avoiding a graph-sized copy
        // for every resolved event and repeated reachability for listeners
        // within the same module.
        std::map<std::pair<std::string, std::string>, const Operation*> required;
        for (const auto* site : sites)
        {
            if ((site->method == "emit" && !site->incompleteArguments) ||
                !signature(*site, std::vector<std::string>(arity, "unknown")))
                continue;
            for (const auto* producer : producers)
            {
                if (producer->module == site->module)
                    continue;
                if (!cache.facts().at(producer->module).facts.singleModuleReturn)
                {
                    capturedEvent(identity, sites);
                    return;
                }
                required[{site->module, producer->module}] = site;
                if (required.size() > 131072)
                    throw std::runtime_error("Signal event dependency set exceeds bound");
            }
        }
        std::vector<std::pair<std::string, std::string>> insertedEdges;
        for (const auto& [edge, site] : required)
        {
            if (reaches(graph, edge.second, edge.first))
            {
                for (const auto& added : insertedEdges)
                    graph[added.first].erase(added.second);
                capturedEvent(identity, sites);
                return;
            }
            if (graph[edge.first].insert(edge.second).second)
                insertedEdges.push_back(edge);
        }
        for (const auto& [edge, _] : required)
        {
            const std::string literal = prefix + "Contract/" + std::to_string(moduleNumbers.at(edge.second));
            syntheticEdges[{edge.first, literal}] = edge.second;
        }
        if (syntheticEdges.size() > 131072)
            throw std::runtime_error("Signal synthetic dependency graph exceeds bound");
        mapping.stats["nonliteralEvents"] = mapping.stats.at("nonliteralEvents").get<size_t>() + 1;
        std::vector<std::vector<std::string>> aliases;
        std::vector<std::string> records;
        for (size_t i = 0; i < producers.size(); ++i)
        {
            const auto& producer = *producers[i];
            std::vector<std::string> payload;
            std::string declarations;
            for (size_t arg = 0; arg < arity; ++arg)
            {
                std::string alias = prefix + "IndexedArg" + std::to_string(id) + "_" + std::to_string(i) + "_" + std::to_string(arg);
                const std::string type = producer.knownPayload ? producer.knownPayload->at(arg) :
                    "typeof(" + sourceText(mapping.modules.at(producer.module).original, producer.arguments[arg]) + ")";
                declarations += "export type " + alias + " = " + type + "\n";
                mapping.editorTypes.emplace(alias, producer.module);
                payload.push_back(std::move(alias));
            }
            std::string record = prefix + "IndexedPack" + std::to_string(id) + "_" + std::to_string(i);
            mapping.editorTypes.emplace(record, producer.module);
            std::vector<std::string> fields;
            for (size_t arg = 0; arg < arity; ++arg)
                fields.push_back("arg" + std::to_string(arg) + ": " + payload[arg]);
            if (producers.size() > 1)
                declarations += "export type " + record + " = { " + join(fields, ", ") + " }\n";
            records.push_back(std::move(record));
            const std::string selector = prefix + "IndexedUse" + std::to_string(selectorCount++);
            declarations += localSelector(selector, *signature(producer, payload));
            insert(producer.module, producer.statement, std::move(declarations));
            replaceCall(producer, selector);
            aliases.push_back(std::move(payload));
        }
        for (const auto* site : sites)
        {
            if ((site->method == "emit" && !site->incompleteArguments) ||
                !signature(*site, std::vector<std::string>(arity, "unknown")))
                continue;
            std::string declarations;
            std::map<std::string, std::string> imports;
            std::vector<std::string> payload;
            const std::string selector = prefix + "IndexedUse" + std::to_string(selectorCount++);
            auto imported = [&](size_t i, std::string type) {
                const std::string& module = producers[i]->module;
                if (module != site->module)
                {
                    auto found = imports.find(module);
                    if (found == imports.end())
                    {
                        const std::string ns = selector + "Import" + std::to_string(imports.size());
                        declarations += "local " + ns + " = require(" +
                                luaString(prefix + "Contract/" + std::to_string(moduleNumbers.at(module))) + ")\n";
                        found = imports.emplace(module, ns).first;
                    }
                    type = found->second + "." + type;
                }
                return type;
            };
            if (producers.size() == 1)
            {
                for (const auto& alias : aliases.front())
                    payload.push_back(imported(0, alias));
            }
            else
            {
                std::string merged = imported(0, records[0]);
                for (size_t i = 1; i < records.size(); ++i)
                    merged = std::string(signalConsensusName) + "<" + merged + ", " + imported(i, records[i]) + ">";
                const std::string consensus = selector + "Consensus";
                declarations += "type " + consensus + " = " + merged + "\n";
                for (size_t arg = 0; arg < arity; ++arg)
                    payload.push_back(std::string(signalPayloadName) + "<" + consensus + ", " + luaString("arg" + std::to_string(arg)) + ">");
            }
            declarations += localSelector(selector, *signature(*site, payload));
            insert(site->module, site->statement, std::move(declarations));
            replaceCall(*site, selector);
        }
    }

    void event(const EventIdentity& identity, const std::vector<const Operation*>& sites, size_t id)
    {
        if (!busNames.count(identity.first))
            return; // unresolved runtime alias was not a static bus constructor
        std::vector<const Operation*> explicitSites, producers;
        bool dynamicExplicit = false, hasEmitter = false;
        for (const auto* site : sites)
        {
            if (site->explicitPayload)
                explicitSites.push_back(site);
            else if (site->annotatedCallback)
            {
                explicitSites.push_back(site);
                dynamicExplicit = true;
            }
            if (site->method == "emit")
            {
                hasEmitter = true;
                if (!site->incompleteArguments)
                    producers.push_back(site);
            }
        }
        if (hasEmitter)
        {
            // Names are presentation facts from the same callbacks that
            // establish the payload. Conflicting names leave the slot's
            // checked type visible on its own.
            std::optional<std::vector<std::string>> names;
            for (const auto* site : explicitSites.empty() ? sites : explicitSites)
            {
                if (!site->inlineCallback || site->method == "off")
                    continue;
                if (!names)
                    names = site->callbackNames;
                else
                {
                    names->resize(std::min(names->size(), site->callbackNames.size()));
                    for (size_t i = 0; i < names->size(); ++i)
                        if ((*names)[i] != site->callbackNames[i])
                            (*names)[i].clear();
                }
            }
            if (names && std::any_of(names->begin(), names->end(), [](const auto& name) {
                return !name.empty() && name != "_";
            }))
                cache.editorPayloadNames.emplace(identity, std::move(*names));
        }
        if (dynamicExplicit)
        {
            // Generic applications, function types and other concrete
            // upstream-resolved annotations cannot be represented by the
            // small source projection. Capture the actual checked argument
            // pack instead; never print a type or guess from syntax.
            cache.capturedExplicitEvents.insert(identity);
            capturedEvent(identity, sites);
            return;
        }
        if (!explicitSites.empty())
        {
            const auto& payload = *explicitSites.front()->explicitPayload;
            const bool conflicting = std::any_of(explicitSites.begin(), explicitSites.end(),
                [&](const auto* site) { return site->explicitPayload != payload; });
            if (conflicting)
            {
                for (const auto* site : explicitSites)
                    conflict(identity, *site);
                return; // legacy conflicting explicit declarations do not choose an arbitrary schema
            }
            std::string schema;
            if (std::any_of(sites.begin(), sites.end(), [](const auto* site) { return bool(site->unannotatedVarargAt); }))
            {
                schema = prefix + "SignalContractSchema" + std::to_string(id);
                definitions += "export type " + schema + " = (" + join(payload, ", ") + ") -> ()\n";
            }
            for (const auto* site : sites)
            {
                staticSite(*site, payload);
                packBinding(identity, *site, schema);
            }
            return;
        }
        if (producers.empty())
            return; // intentionally unresolved event, no establishing call
        if (std::any_of(producers.begin(), producers.end(), [](const auto* site) { return site->tailPack; }) ||
            std::any_of(sites.begin(), sites.end(), [](const auto* site) { return bool(site->unannotatedVarargAt); }))
        {
            capturedEvent(identity, sites);
            return;
        }
        std::optional<std::vector<std::string>> known;
        bool allKnown = true, contradictory = false;
        const size_t arity = producers.front()->arguments.size();
        for (const auto* producer : producers)
        {
            if (producer->arguments.size() != arity)
                contradictory = true;
            if (!producer->knownPayload)
                allKnown = false;
            else if (!known)
                known = producer->knownPayload;
            else if (*known != *producer->knownPayload)
                contradictory = true;
        }
        if (contradictory)
        {
            mapping.stats["inferredConflicts"].push_back(eventLocation(identity, *producers.front()));
            return; // no precise legacy schema for contradictory inferred producers
        }
        if (allKnown)
        {
            for (const auto* site : sites)
                staticSite(*site, *known);
        }
        else
            nonliteral(identity, sites, producers, id);
    }
};
} // namespace signal_index

inline void applyDomainProjection(Json& request, ProjectionMapping& mapping, SignalIndexCache* signalCache)
{
    if (request.value("domainProjection", "") != "signals-index")
    {
        applyDomainProjection(request, mapping);
        return;
    }
    if (!signalCache)
        throw std::runtime_error("Signal index requires session-owned cache");
    auto start = std::chrono::steady_clock::now();
    signal_index::Projection projection(request, mapping, *signalCache);
    projection.run();
    mapping.stats["projectionMicros"] =
        std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::now() - start).count();
}
} // namespace tua_domain_spike
