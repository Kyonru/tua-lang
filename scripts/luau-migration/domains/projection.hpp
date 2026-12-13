// M1 experiment: trusted, narrow domain facts from Luau syntax and the
// caller-owned module edges. Not a general type inference implementation.
#pragma once

#include <Luau/Allocator.h>
#include <Luau/Ast.h>
#include <Luau/Parser.h>
#include <nlohmann/json.hpp>

#include <algorithm>
#include <cctype>
#include <chrono>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace tua_domain_spike
{
using Json = nlohmann::json;
using namespace Luau;

struct CopiedTypeName
{
    size_t authored;
    size_t projected;
    size_t length;
};

struct Edit
{
    size_t begin;
    size_t end;
    std::string replacement;
    std::vector<CopiedTypeName> copiedTypeNames = {};
};

inline size_t offset(const std::string& text, const Position& position)
{
    size_t start = 0;
    for (unsigned line = 0; line < position.line; ++line)
    {
        size_t newline = text.find('\n', start);
        if (newline == std::string::npos)
            throw std::runtime_error("Domain projection position exceeds source");
        start = newline + 1;
    }
    const size_t end = text.find('\n', start);
    if (position.column > (end == std::string::npos ? text.size() : end) - start)
        throw std::runtime_error("Domain projection column exceeds source line");
    return start + position.column;
}

inline Position positionAt(const std::string& text, size_t at)
{
    if (at > text.size())
        throw std::runtime_error("Domain projection offset exceeds source");
    Position position{0, 0};
    for (size_t i = 0; i < at; ++i)
    {
        if (text[i] == '\n')
        {
            ++position.line;
            position.column = 0;
        }
        else
            ++position.column;
    }
    return position;
}

inline bool boundary(const std::string& text, size_t at)
{
    return at <= text.size() && (at == text.size() || (static_cast<unsigned char>(text[at]) & 0xc0) != 0x80);
}

struct ProjectedSource
{
    std::string original;
    std::string projected;
    std::vector<Edit> edits;
    std::vector<CopiedTypeName> copiedTypeNames;

    void replace(const Location& location, std::string replacement)
    {
        edits.push_back({offset(original, location.begin), offset(original, location.end), std::move(replacement)});
    }

    void finish()
    {
        std::sort(edits.begin(), edits.end(), [](const Edit& a, const Edit& b) {
            return a.begin < b.begin || (a.begin == b.begin && a.end < b.end);
        });
        size_t consumed = 0;
        copiedTypeNames.clear();
        for (const Edit& edit : edits)
        {
            if (edit.begin < consumed || edit.end < edit.begin || !boundary(original, edit.begin) || !boundary(original, edit.end))
                throw std::runtime_error("Overlapping or invalid domain source projection");
            projected += original.substr(consumed, edit.begin - consumed);
            for (const auto& copy : edit.copiedTypeNames)
                copiedTypeNames.push_back({copy.authored, projected.size() + copy.projected, copy.length});
            projected += edit.replacement;
            consumed = edit.end;
        }
        projected += original.substr(consumed);
    }

    size_t toProjected(size_t originalOffset) const
    {
        size_t source = 0;
        size_t target = 0;
        for (const Edit& edit : edits)
        {
            if (originalOffset < edit.begin)
                return target + originalOffset - source;
            target += edit.begin - source;
            if (originalOffset < edit.end)
                return target; // generated replacement anchored to the authored operation
            target += edit.replacement.size();
            source = edit.end;
        }
        return target + originalOffset - source;
    }

    size_t toOriginal(size_t projectedOffset, bool end) const
    {
        size_t source = 0;
        size_t target = 0;
        for (const Edit& edit : edits)
        {
            const size_t begin = target + edit.begin - source;
            const size_t finish = begin + edit.replacement.size();
            if (projectedOffset < begin)
                return source + projectedOffset - target;
            if (projectedOffset < finish || (end && projectedOffset == finish))
                return end ? edit.end : edit.begin;
            source = edit.end;
            target = finish;
        }
        return source + projectedOffset - target;
    }

    Json remap(const Json& span) const
    {
        Json originalSpan;
        for (const char* name : {"start", "end"})
        {
            const auto& value = span.at(name);
            Position virtualPosition(value.at(0), value.at(1));
            Position real = positionAt(original, toOriginal(offset(projected, virtualPosition), std::string_view(name) == "end"));
            originalSpan[name] = {real.line, real.column};
        }
        return originalSpan;
    }
};

struct ProjectionMapping
{
    std::string entry;
    std::map<std::string, ProjectedSource> modules;
    Json diagnostics = Json::array();
    Json stats = Json::object();
    bool requested = false;
    bool applied = false;
    // M2 index-generated cross-module type dependencies must never escape
    // as authored imports, occurrences, or runtime module edges.
    bool sourceAwareSignalIndex = false;
    // Source-backed trusted selector names for editor tokens. A generated
    // callable can represent an authored method whose token was erased by
    // the projection. The upstream checked callable still qualifies it.
    std::map<std::string, std::map<std::string, Location>> editorMethods;
    // Exact generated type identity -> authored producer module, for
    // displaying actual checked types in upstream diagnostics.
    std::map<std::string, std::string> editorTypes;
};

inline std::optional<std::string> literal(AstExpr* expression)
{
    if (auto value = expression->as<AstExprConstantString>())
        return std::string(value->value.data, value->value.size);
    return std::nullopt;
}

inline bool safeName(const std::string& name)
{
    return !name.empty() && (std::isalpha(static_cast<unsigned char>(name[0])) || name[0] == '_')
        && std::all_of(name.begin(), name.end(), [](unsigned char c) { return std::isalnum(c) || c == '_'; });
}

inline std::string quote(const std::string& value)
{
    // Limit this prototype to printable ASCII literals. JSON string escapes
    // for this alphabet are standard Luau escapes.
    if (!std::all_of(value.begin(), value.end(), [](unsigned char c) { return c >= 0x20 && c < 0x7f; }))
        throw std::runtime_error("Unsupported domain fixture literal");
    return Json(value).dump();
}

inline std::string join(const std::vector<std::string>& parts, const char* separator)
{
    std::string result;
    for (const auto& part : parts)
    {
        if (!result.empty())
            result += separator;
        result += part;
    }
    return result;
}

inline bool primitive(const std::string& name)
{
    return name == "number" || name == "string" || name == "boolean";
}

inline const std::string prefix = "__TuaM1Domain";

struct DomainValue
{
    enum Kind
    {
        Unknown,
        Ecs,
        SignalFactory,
        Require,
        World,
        Component,
        Reader,
        Query,
        Bus,
        Record,
    };
    Kind kind = Unknown;
    size_t id = 0;
    std::shared_ptr<std::map<std::string, DomainValue>> record;
    // This is namespace metadata from a statically resolved module, not a
    // fictional property of the runtime record.
    std::shared_ptr<std::map<std::string, std::string>> exportedTypes;

    DomainValue() = default;
    DomainValue(Kind kind, size_t id = 0)
        : kind(kind)
        , id(id)
    {
    }
};

struct ComponentFact
{
    std::string name;
    // The first value is the authored runtime schema string; the second
    // is the known structural payload type (which may name an alias).
    std::map<std::string, std::pair<std::string, std::string>> fields;
};

struct QueryFact
{
    std::vector<size_t> ordered;
    bool system;
};

struct EventFact
{
    std::optional<std::vector<std::string>> explicitSchema;
    std::optional<std::vector<std::string>> inferred;
    bool contradictory = false;

    std::optional<std::vector<std::string>> payload() const
    {
        if (explicitSchema)
            return explicitSchema;
        return contradictory ? std::nullopt : inferred;
    }
};

struct SignalUse
{
    std::string module;
    size_t bus;
    std::string method;
    std::string event;
    Location receiver;
    Location afterReceiverThroughOpen;
};

inline std::string componentName(size_t id)
{
    return prefix + "Component" + std::to_string(id);
}
inline std::string payloadName(size_t id)
{
    return prefix + "Payload" + std::to_string(id);
}
inline std::string queryName(size_t id)
{
    return prefix + "Query" + std::to_string(id);
}
inline std::string systemName(size_t id)
{
    return prefix + "System" + std::to_string(id);
}
inline std::string busName(size_t id)
{
    return prefix + "Bus" + std::to_string(id);
}

struct ModuleFacts
{
    std::map<const AstLocal*, DomainValue> bindings;
    std::map<std::string, std::string> aliases;
    std::map<std::string, std::string> exportedAliases;
    std::map<std::string, DomainValue> namedBindings;
    std::map<const AstLocal*, std::string> typedLocals;
    std::map<const AstExpr*, DomainValue> expressionFacts;
    DomainValue exported;
    bool active = false;
    bool done = false;
};

class DomainProjection
{
public:
    DomainProjection(Json& request, ProjectionMapping& mapping, std::string mode)
        : request(request)
        , mapping(mapping)
        , mode(std::move(mode))
    {
        for (const auto& edge : request.at("edges"))
            edges.emplace(std::make_pair(edge.at("from").get<std::string>(), edge.at("literal").get<std::string>()),
                edge.at("to").get<std::string>());
    }

    void run()
    {
        if (request.at("sources").size() > 128)
            throw std::runtime_error("Too many domain experiment modules");
        size_t originalBytes = 0;
        for (const auto& file : request.at("sources").items())
        {
            std::string source = file.value().get<std::string>();
            originalBytes += source.size();
            if (originalBytes > 1024 * 1024)
                throw std::runtime_error("Domain source experiment exceeds its byte bound");
            if (source.find(prefix) != std::string::npos)
                throw std::runtime_error("Authored source collides with reserved domain experiment names");
            mapping.modules[file.key()].original = std::move(source);
        }
        // Resolve dependencies through the caller's canonical snapshot edges.
        // No new disk resolver and no evaluation of project Lua.
        for (const auto& [module, _] : mapping.modules)
            moduleFacts(module);
        std::string definitions;
        if (mode == "ecs-context" && !components.empty())
            definitions = ecsDefinitions();
        if (mode == "signals-context" && !buses.empty())
            definitions = signalDefinitions();
        size_t events = 0;
        for (const auto& bus : buses)
            events += bus.size();
        mapping.stats = {
            {"modulesScanned", modules.size()}, {"originalBytes", originalBytes},
            {"components", components.size()}, {"queries", queries.size()},
            {"buses", buses.size()}, {"events", events}, {"generatedDefinitionBytes", definitions.size()},
            {"sourceEdits", 0}, {"projectedBytes", originalBytes},
        };
        if (definitions.empty())
            return;
        if (definitions.size() > 1024 * 1024)
            throw std::runtime_error("Domain experiment exceeds generated definition bound");

        mapping.entry = request.at("entry").get<std::string>();
        mapping.applied = true;
        size_t projectedBytes = 0;
        size_t edits = 0;
        for (auto& [module, projected] : mapping.modules)
        {
            projected.finish();
            projectedBytes += projected.projected.size();
            edits += projected.edits.size();
            if (projectedBytes > 2 * 1024 * 1024 || edits > 4096)
                throw std::runtime_error("Domain experiment exceeds source projection bound");
            request["sources"][module] = projected.projected;
        }
        mapping.stats["sourceEdits"] = edits;
        mapping.stats["projectedBytes"] = projectedBytes;
        request["definitions"] = request.at("definitions").get<std::string>() + "\n" + definitions;
        auto& entry = mapping.modules.at(mapping.entry);
        for (auto& query : request.at("queries"))
        {
            const Position originalPosition(query.at("line"), query.at("column"));
            const Position virtualPosition = positionAt(entry.projected, entry.toProjected(offset(entry.original, originalPosition)));
            query["line"] = virtualPosition.line;
            query["column"] = virtualPosition.column;
        }
    }

private:
    Json& request;
    ProjectionMapping& mapping;
    std::string mode;
    std::map<std::pair<std::string, std::string>, std::string> edges;
    std::map<std::string, ModuleFacts> modules;
    std::vector<ComponentFact> components;
    std::vector<QueryFact> queries;
    std::vector<std::map<std::string, EventFact>> buses;
    std::vector<SignalUse> signalUses;

    std::string annotation(AstType* type, const ModuleFacts& facts)
    {
        if (!type)
            return {};
        if (auto reference = type->as<AstTypeReference>())
        {
            if (reference->hasParameterList)
                return {};
            const std::string name = reference->name.value;
            if (reference->prefix)
                return importedAlias(facts, reference->prefix->value, name);
            if (primitive(name) || name == "nil")
                return name;
            if (auto alias = facts.aliases.find(name); alias != facts.aliases.end())
                return alias->second;
        }
        if (auto table = type->as<AstTypeTable>())
        {
            if (table->indexer)
                return {};
            std::vector<std::string> fields;
            for (const auto& prop : table->props)
            {
                const std::string name = prop.name.value;
                const std::string value = annotation(prop.type, facts);
                if (!safeName(name) || value.empty() || prop.access != AstTableAccess::ReadWrite)
                    return {};
                fields.push_back(name + ": " + value);
            }
            return "{ " + join(fields, ", ") + " }";
        }
        return {};
    }

    std::string importedAlias(const ModuleFacts& facts, const std::string& binding, const std::string& name) const
    {
        if (auto module = facts.namedBindings.find(binding); module != facts.namedBindings.end() && module->second.exportedTypes)
            if (auto found = module->second.exportedTypes->find(name); found != module->second.exportedTypes->end())
                return found->second;
        return {};
    }

    std::string schemaPayload(const std::string& schema, const ModuleFacts& facts) const
    {
        if (primitive(schema))
            return schema;
        if (auto alias = facts.aliases.find(schema); alias != facts.aliases.end())
            return alias->second;
        if (size_t dot = schema.find('.'); dot != std::string::npos)
            return importedAlias(facts, schema.substr(0, dot), schema.substr(dot + 1));
        return {};
    }

    std::string literalType(AstExpr* value, const ModuleFacts& facts)
    {
        if (value->is<AstExprConstantBool>())
            return "boolean";
        if (value->is<AstExprConstantNumber>())
            return "number";
        if (value->is<AstExprConstantString>())
            return "string";
        if (value->is<AstExprConstantNil>())
            return "nil";
        if (auto local = value->as<AstExprLocal>())
        {
            if (auto type = facts.typedLocals.find(local->local); type != facts.typedLocals.end())
                return type->second;
        }
        // Non-literal ordinary expression typing belongs to upstream. A
        // bounded upstream payload-fact phase is a separate experiment.
        return {};
    }

    std::optional<std::vector<std::string>> callbackTypes(AstExpr* value, const ModuleFacts& facts)
    {
        auto function = value->as<AstExprFunction>();
        if (!function || function->vararg)
            return std::nullopt;
        std::vector<std::string> result;
        for (auto arg : function->args)
        {
            std::string type = annotation(arg->annotation, facts);
            if (type.empty())
                return std::nullopt;
            result.push_back(std::move(type));
        }
        return result;
    }

    ModuleFacts& moduleFacts(const std::string& module)
    {
        ModuleFacts& facts = modules[module];
        if (facts.done || facts.active)
            return facts;
        auto source = mapping.modules.find(module);
        if (source == mapping.modules.end())
            return facts;
        facts.active = true;
        Allocator allocator;
        AstNameTable names(allocator);
        ParseResult result = Parser::parse(source->second.original.data(), source->second.original.size(), names, allocator);
        if (!result.root || !result.errors.empty())
            throw std::runtime_error("Domain projection requires a complete preflighted source");
        for (AstStat* stat : result.root->body)
        {
            if (auto alias = stat->as<AstStatTypeAlias>())
            {
                std::string type = annotation(alias->type, facts);
                if (!type.empty() && alias->generics.size == 0 && alias->genericPacks.size == 0)
                {
                    if (alias->exported)
                        facts.exportedAliases[alias->name.value] = type;
                    facts.aliases[alias->name.value] = std::move(type);
                }
            }
            else if (auto local = stat->as<AstStatLocal>())
            {
                for (size_t i = 0; i < local->vars.size; ++i)
                {
                    AstLocal* binding = local->vars.data[i];
                    if (binding->annotation)
                    {
                        auto type = annotation(binding->annotation, facts);
                        if (!type.empty())
                            facts.typedLocals[binding] = std::move(type);
                    }
                    DomainValue known;
                    if (i < local->values.size)
                        known = value(module, facts, local->values.data[i]);
                    facts.bindings[binding] = known;
                    facts.namedBindings[binding->name.value] = std::move(known);
                }
            }
            else if (auto expression = stat->as<AstStatExpr>())
                value(module, facts, expression->expr);
            else if (auto function = stat->as<AstStatLocalFunction>())
                readerWrapper(module, facts, function);
            else if (auto returned = stat->as<AstStatReturn>())
            {
                if (returned->list.size == 1)
                    facts.exported = value(module, facts, returned->list.data[0]);
            }
            else if (stat->is<AstStatAssign>() || stat->is<AstStatCompoundAssign>())
            {
                // Conservatively discard aliases on reassignment instead of
                // guessing dynamic domain values. This scoped fixture proof
                // does not qualify arbitrary nonlocal assignment propagation.
                facts.bindings.clear();
                facts.namedBindings.clear();
                facts.typedLocals.clear();
                facts.expressionFacts.clear();
            }
        }
        // No AST pointer is used outside this parse's lifetime. Exports hold
        // owned domain IDs/record facts only.
        facts.exported.exportedTypes = std::make_shared<std::map<std::string, std::string>>(std::move(facts.exportedAliases));
        facts.bindings.clear();
        facts.namedBindings.clear();
        facts.typedLocals.clear();
        facts.expressionFacts.clear();
        facts.active = false;
        facts.done = true;
        return facts;
    }

    void replaceCallee(const std::string& module, AstExprCall* call, const std::string& selector)
    {
        auto& source = mapping.modules.at(module);
        if (!call->self)
        {
            source.replace(call->func->location, selector);
            return;
        }
        auto member = call->func->as<AstExprIndexName>();
        if (!member)
            throw std::runtime_error("Domain method projection requires a named receiver");
        const size_t afterOpen = offset(source.original, call->argLocation.begin);
        if (afterOpen == 0 || source.original[afterOpen - 1] != '(')
            throw std::runtime_error("Domain method projection requires ordinary parenthesized call");
        // Preserve the authored receiver bytes and identity as the first
        // argument. Only the method separator/name/open paren are replaced.
        source.replace(Location(member->expr->location.begin, member->expr->location.begin), selector + "(");
        source.edits.push_back({offset(source.original, member->opPosition), afterOpen, ", "});
    }

    DomainValue value(const std::string& module, ModuleFacts& facts, AstExpr* expression)
    {
        if (auto cached = facts.expressionFacts.find(expression); cached != facts.expressionFacts.end())
            return cached->second;
        DomainValue result = domainValue(module, facts, expression);
        facts.expressionFacts.emplace(expression, result);
        return result;
    }

    DomainValue domainValue(const std::string& module, ModuleFacts& facts, AstExpr* expression)
    {
        if (auto global = expression->as<AstExprGlobal>())
        {
            const std::string name = global->name.value;
            if (mode == "ecs-context" && name == "ECS")
                return DomainValue::Ecs;
            if (mode == "signals-context" && name == "signal")
                return DomainValue::SignalFactory;
            if (name == "require")
                return DomainValue::Require;
        }
        if (auto local = expression->as<AstExprLocal>())
        {
            if (auto binding = facts.bindings.find(local->local); binding != facts.bindings.end())
                return binding->second;
        }
        if (auto table = expression->as<AstExprTable>())
        {
            DomainValue result(DomainValue::Record);
            result.record = std::make_shared<std::map<std::string, DomainValue>>();
            for (const auto& item : table->items)
                if (item.kind == AstExprTable::Item::Record && item.key)
                    if (auto key = literal(item.key))
                        result.record->emplace(*key, value(module, facts, item.value));
            return result;
        }
        if (auto name = expression->as<AstExprIndexName>())
        {
            auto receiver = value(module, facts, name->expr);
            if (receiver.kind == DomainValue::Record && receiver.record)
                if (auto it = receiver.record->find(name->index.value); it != receiver.record->end())
                    return it->second;
        }
        if (auto call = expression->as<AstExprCall>())
        {
            auto callee = value(module, facts, call->func);
            if (callee.kind == DomainValue::Require && call->args.size == 1)
            {
                if (auto key = literal(call->args.data[0]))
                    if (auto edge = edges.find({module, *key}); edge != edges.end())
                        return moduleFacts(edge->second).exported;
            }
            if (callee.kind == DomainValue::SignalFactory && call->args.size == 0)
            {
                size_t id = buses.size();
                if (id >= 128)
                    throw std::runtime_error("Too many signal bus facts in domain experiment");
                buses.emplace_back();
                replaceCallee(module, call, prefix + "Signal" + std::to_string(id));
                return {DomainValue::Bus, id};
            }
            if (auto member = call->func->as<AstExprIndexName>())
            {
                auto receiver = value(module, facts, member->expr);
                const std::string method = member->index.value;
                if (receiver.kind == DomainValue::Ecs && !call->self)
                {
                    if (method == "world" && call->args.size == 0)
                        return DomainValue::World;
                    if (method == "component" && call->args.size == 2)
                    {
                        auto name = literal(call->args.data[0]);
                        auto schema = call->args.data[1]->as<AstExprTable>();
                        if (!name || !schema)
                            return {};
                        if (schema->items.size > 64 || components.size() >= 128)
                            throw std::runtime_error("ECS schema facts exceed domain experiment bounds");
                        ComponentFact component{*name, {}};
                        for (const auto& item : schema->items)
                        {
                            auto field = item.key ? literal(item.key) : std::nullopt;
                            auto schemaType = literal(item.value);
                            std::string payloadType = schemaType ? schemaPayload(*schemaType, facts) : "";
                            if (item.kind != AstExprTable::Item::Record || !field || !safeName(*field) || !schemaType || payloadType.empty()
                                || !component.fields.emplace(*field, std::make_pair(*schemaType, payloadType)).second)
                                throw std::runtime_error("Unsupported static ECS schema in domain experiment");
                        }
                        size_t id = components.size();
                        components.push_back(std::move(component));
                        replaceCallee(module, call, prefix + "ComponentFactory" + std::to_string(id));
                        return {DomainValue::Component, id};
                    }
                    if (method == "system" && call->args.size == 3 && value(module, facts, call->args.data[0]).kind == DomainValue::World)
                        return orderedQuery(module, facts, call, call->args.data[1], true);
                }
                if (receiver.kind == DomainValue::World && call->self)
                {
                    if (method == "query" && call->args.size == 1)
                        return orderedQuery(module, facts, call, call->args.data[0], false);
                    if (method == "reader" && call->args.size == 1)
                    {
                        auto component = value(module, facts, call->args.data[0]);
                        if (component.kind == DomainValue::Component)
                            return {DomainValue::Reader, component.id};
                    }
                }
                if (receiver.kind == DomainValue::Bus && call->self && call->args.size >= 1)
                    signal(method, module, facts, receiver.id, call, member);
            }
        }
        return {};
    }

    DomainValue orderedQuery(const std::string& module, ModuleFacts& facts, AstExprCall* call, AstExpr* list, bool system)
    {
        auto table = list->as<AstExprTable>();
        if (!table || table->items.size == 0)
            return {};
        if (table->items.size > 32 || queries.size() >= 256)
            throw std::runtime_error("Too many ordered query facts in domain experiment");
        QueryFact query{{}, system};
        for (const auto& item : table->items)
        {
            auto component = value(module, facts, item.value);
            if (item.kind != AstExprTable::Item::List || component.kind != DomainValue::Component)
                return {};
            query.ordered.push_back(component.id);
        }
        const size_t id = queries.size();
        queries.push_back(std::move(query));
        replaceCallee(module, call, prefix + (system ? "SystemFactory" : "QueryFactory") + std::to_string(id));
        return {DomainValue::Query, id};
    }

    void readerWrapper(const std::string& module, ModuleFacts& facts, AstStatLocalFunction* function)
    {
        auto fn = function->func;
        if (mode != "ecs-context" || fn->returnAnnotation || fn->body->body.size != 3 || !fn->argLocation)
            return;
        auto local = fn->body->body.data[0]->as<AstStatLocal>();
        auto guard = fn->body->body.data[1]->as<AstStatIf>();
        auto final = fn->body->body.data[2]->as<AstStatReturn>();
        if (!local || local->vars.size != 1 || local->values.size != 1 || !guard || guard->elsebody || guard->thenbody->body.size != 1
            || !final || final->list.size != 1)
            return;
        auto initialCall = local->values.data[0]->as<AstExprCall>();
        auto early = guard->thenbody->body.data[0]->as<AstStatReturn>();
        auto result = final->list.data[0]->as<AstExprLocal>();
        if (!initialCall || !early || early->list.size != 1 || !early->list.data[0]->is<AstExprConstantNil>()
            || !result || result->local != local->vars.data[0])
            return;
        auto reader = value(module, facts, initialCall->func);
        if (reader.kind != DomainValue::Reader)
            return; // Do not specialize ordinary function wrappers.
        const Position end = fn->argLocation->end;
        auto& source = mapping.modules.at(module);
        const size_t at = offset(source.original, end);
        if (at == 0 || source.original[at - 1] != ')')
            throw std::runtime_error("Unable to anchor reader wrapper return type");
        source.replace(Location(end, end), ": " + payloadName(reader.id) + "?");
    }

    void signal(const std::string& method, const std::string& module, ModuleFacts& facts, size_t bus, AstExprCall* call, AstExprIndexName* member)
    {
        auto eventName = literal(call->args.data[0]);
        if (!eventName)
            return;
        if (call->args.size > 16 || (buses.at(bus).size() >= 128 && !buses.at(bus).count(*eventName)) || signalUses.size() >= 512)
            throw std::runtime_error("Signal event facts exceed domain experiment bounds");
        EventFact& event = buses.at(bus)[*eventName];
        if ((method == "on" || method == "once" || method == "declare") && call->args.size == 2)
        {
            if (auto schema = callbackTypes(call->args.data[1], facts))
            {
                if (event.explicitSchema && *event.explicitSchema != *schema)
                {
                    auto span = call->location;
                    mapping.diagnostics.push_back({
                        {"module", module}, {"origin", "domain"},
                        {"span", {{"start", {span.begin.line, span.begin.column}}, {"end", {span.end.line, span.end.column}}}},
                        {"message", "Conflicting static signal payload schema for " + *eventName},
                    });
                }
                else
                    event.explicitSchema = std::move(schema);
            }
            auto& source = mapping.modules.at(module);
            const size_t afterOpen = offset(source.original, call->argLocation.begin);
            if (afterOpen == 0 || source.original[afterOpen - 1] != '(')
                throw std::runtime_error("Signal projection requires parenthesized call");
            signalUses.push_back({
                module, bus, method, *eventName, member->expr->location,
                Location(member->opPosition, positionAt(source.original, afterOpen)),
            });
        }
        else if (method == "emit")
        {
            std::vector<std::string> types;
            for (size_t i = 1; i < call->args.size; ++i)
            {
                auto type = literalType(call->args.data[i], facts);
                if (type.empty())
                    return;
                types.push_back(std::move(type));
            }
            if (event.inferred && *event.inferred != types)
                event.contradictory = true;
            else
                event.inferred = std::move(types);
        }
    }

    std::string ecsDefinitions()
    {
        std::string result;
        const std::string world = prefix + "World";
        std::vector<std::string> add, get, reader;
        for (size_t id = 0; id < components.size(); ++id)
        {
            const auto& component = components[id];
            const auto payload = payloadName(id);
            const auto handle = componentName(id);
            std::vector<std::string> fields, schema;
            for (const auto& [field, type] : component.fields)
            {
                fields.push_back(field + ": " + type.second);
                schema.push_back("read " + field + ": " + quote(type.first));
            }
            const auto schemaType = "{ " + join(schema, ", ") + " }";
            result += "export type " + payload + " = { " + join(fields, ", ") + " }\n";
            result += "declare class " + handle + "\n  name: " + quote(component.name) + "\n  schema: " + schemaType
                + "\n  __tuaEcsComponent: number\nend\n";
            result += "declare function " + prefix + "ComponentFactory" + std::to_string(id) + "(name: " + quote(component.name)
                + ", schema: " + schemaType + "): " + handle + "\n";
            add.push_back("((" + world + ", number, " + handle + ", " + payload + ") -> " + payload + ")");
            get.push_back("((" + world + ", number, " + handle + ") -> " + payload + "?)");
            reader.push_back("((" + world + ", " + handle + ") -> (number) -> " + payload + "?)");
        }
        // The static component calls are specialized above; only resolved
        // world methods have host contracts in this bounded experiment.
        result += "export type " + world + " = { create: (" + world + ") -> number, add: " + join(add, " & ")
            + ", get: " + join(get, " & ") + ", remove: " + join(get, " & ") + ", reader: " + join(reader, " & ") + " }\n";
        result += "declare ECS: { world: () -> " + world + " }\n";
        for (size_t id = 0; id < queries.size(); ++id)
        {
            const auto& query = queries[id];
            const auto queryType = queryName(id);
            const auto systemType = systemName(id);
            std::vector<std::string> handles, payloads{"number"};
            for (size_t component : query.ordered)
            {
                handles.push_back(componentName(component));
                payloads.push_back(payloadName(component));
            }
            result += "export type " + queryType + " = { each: (" + queryType + ", (" + join(payloads, ", ") + ") -> ()) -> (), count: ("
                + queryType + ") -> number }\n";
            const std::string argumentList = world + ", { " + join(handles, " | ") + " }";
            if (query.system)
            {
                payloads.push_back("number");
                result += "export type " + systemType + " = { query: " + queryType + ", update: (" + systemType
                    + ", number) -> (), enabled: boolean }\n";
                result += "declare " + prefix + "SystemFactory" + std::to_string(id) + ": (" + argumentList + ", ("
                    + join(payloads, ", ") + ") -> ()) -> " + systemType + "\n";
            }
            else
                result += "declare " + prefix + "QueryFactory" + std::to_string(id) + ": (" + argumentList + ") -> " + queryType + "\n";
        }
        return result;
    }

    std::string signalDefinitions()
    {
        std::string result;
        for (size_t id = 0; id < buses.size(); ++id)
        {
            const auto name = busName(id);
            std::vector<std::string> emits, offs, methods;
            for (const auto& [eventName, event] : buses[id])
            {
                auto payload = event.payload();
                if (!payload)
                    continue; // unresolved static event remains unqualified in this spike
                const std::string signature = "(" + join(*payload, ", ") + ") -> ()";
                std::vector<std::string> args{name, quote(eventName)};
                args.insert(args.end(), payload->begin(), payload->end());
                emits.push_back("((" + join(args, ", ") + ") -> ())");
                offs.push_back("((" + name + ", " + quote(eventName) + ", " + signature + ") -> ())");
            }
            if (!emits.empty())
                methods.push_back("emit: " + join(emits, " & "));
            if (!offs.empty())
                methods.push_back("off: " + join(offs, " & "));
            result += "export type " + name + " = { " + join(methods, ", ") + " }\n";
            result += "declare function " + prefix + "Signal" + std::to_string(id) + "(): " + name + "\n";
        }
        std::vector<std::string> knownBuses;
        for (size_t id = 0; id < buses.size(); ++id)
            knownBuses.push_back(busName(id));
        if (!knownBuses.empty())
            result += "declare function signal(): " + join(knownBuses, " | ") + "\n";
        for (size_t i = 0; i < signalUses.size(); ++i)
        {
            const auto& used = signalUses[i];
            auto payload = buses.at(used.bus).at(used.event).payload();
            if (!payload)
                continue;
            auto& source = mapping.modules.at(used.module);
            auto selector = prefix + "SignalUse" + std::to_string(i);
            source.replace(Location(used.receiver.begin, used.receiver.begin), selector + "(");
            source.replace(used.afterReceiverThroughOpen, ", ");
            std::string handler = "(" + join(*payload, ", ") + ") -> ()";
            result += "declare " + selector + ": (" + busName(used.bus) + ", " + quote(used.event) + ", " + handler + ") -> (" + handler + ")\n";
        }
        return result;
    }
};

inline void applyDomainProjection(Json& request, ProjectionMapping& mapping)
{
    const std::string mode = request.value("domainProjection", "");
    if (mode != "ecs-context" && mode != "signals-context")
        return;
    const auto start = std::chrono::steady_clock::now();
    mapping.requested = true;
    DomainProjection projection(request, mapping, mode);
    projection.run();
    mapping.stats["projectionMicros"] =
        std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::now() - start).count();
}

inline void remapDomainProjection(Json& response, const ProjectionMapping& mapping)
{
    if (!mapping.requested)
        return;
    response["domainProjectionStats"] = mapping.stats;
    response["domainProjection"] = mapping.applied;
    if (!mapping.applied)
        return;
    for (auto& diagnostic : response["diagnostics"])
    {
        auto source = mapping.modules.find(diagnostic.at("module").get<std::string>());
        if (source != mapping.modules.end())
        {
            auto original = source->second.remap(diagnostic.at("span"));
            // An upstream arity diagnostic can point exactly at a private
            // selector inserted at the receiver. Preserve the actual
            // authored method token rather than a zero-width origin.
            if (original["start"] == original["end"])
                if (auto methods = mapping.editorMethods.find(source->first); methods != mapping.editorMethods.end())
                {
                    const auto& projected = diagnostic.at("span");
                    const auto& start = projected.at("start"), &end = projected.at("end");
                    const size_t begin = offset(source->second.projected, Position{start[0], start[1]});
                    const size_t finish = offset(source->second.projected, Position{end[0], end[1]});
                    if (finish >= begin)
                        if (auto method = methods->second.find(source->second.projected.substr(begin, finish - begin)); method != methods->second.end())
                            original = {{"start", {method->second.begin.line, method->second.begin.column}},
                                {"end", {method->second.end.line, method->second.end.column}}};
                }
            diagnostic["span"] = std::move(original);
        }
    }
    for (const auto& diagnostic : mapping.diagnostics)
        response["diagnostics"].push_back(diagnostic);
    const auto& entry = mapping.modules.at(mapping.entry);
    if (response.contains("queries"))
        for (auto& query : response["queries"])
        {
            if (query.contains("binding") && !query["binding"].is_null())
            {
                // The minimal adapter does not identify the declaration
                // module for every global binding. Never fabricate an
                // authored span for a generated declaration.
                try
                {
                    query["binding"]["span"] = entry.remap(query["binding"]["span"]);
                    const auto& bindingSpan = query["binding"]["span"];
                    if (mapping.sourceAwareSignalIndex && bindingSpan["start"] == bindingSpan["end"])
                        query["binding"] = nullptr;
                }
                catch (const std::runtime_error&)
                {
                    query["binding"] = nullptr;
                }
            }
            if (query.contains("completions"))
            {
                auto& items = query["completions"];
                for (auto it = items.begin(); it != items.end();)
                    if (it.key().find(prefix) == 0)
                        it = items.erase(it);
                    else
                        ++it;
            }
        }
    for (const char* field : {"valueUses", "typeUses", "globalUses", "importBindings", "iteratorUses"})
        if (response.contains(field))
        {
            Json authored = Json::array();
            for (auto& use : response[field])
            {
                const std::string name = use.value(std::string(field) == "typeUses" ? "namespace" : "name", "");
                if (mapping.sourceAwareSignalIndex && name.find(prefix) == 0)
                    continue;
                for (const char* spanField : {"use", "binding", "statement", "require"})
                    if (use.contains(spanField) && use[spanField].is_object())
                        use[spanField] = entry.remap(use[spanField]);
                // Inserted analysis-only source occasionally references an
                // ordinary spelling (require, a copied typeof argument,
                // etc.). It is not an authored occurrence, even though its
                // name doesn't use the reserved generated prefix.
                if (mapping.sourceAwareSignalIndex)
                {
                    const char* site = std::string(field) == "importBindings" ? "statement" : "use";
                    if (use.contains(site) && use[site]["start"] == use[site]["end"])
                        continue;
                }
                authored.push_back(std::move(use));
            }
            response[field] = std::move(authored);
        }
    if (mapping.sourceAwareSignalIndex && response.contains("imports"))
    {
        for (auto it = response["imports"].begin(); it != response["imports"].end();)
        {
            if (it.key().find(prefix) == 0)
                it = response["imports"].erase(it);
            else
                ++it;
        }
    }
}
} // namespace tua_domain_spike
