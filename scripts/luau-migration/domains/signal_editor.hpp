#pragma once

// Source-linked Signal editor facts. The retained index owns only bounded
// domain bus/site identities. Payload labels are captured from the same
// upstream checked module/type packs and are never used as inference input.
#include "signal_contract.hpp"
#include <Luau/ToString.h>

namespace tua_domain_spike
{
namespace signal_editor
{
using namespace Luau;
using EventKey = SignalIndexCache::EventIdentity;
using SiteKey = signal_contract::SiteKey;

inline bool eventMethod(const std::string& method)
{
    return method == "on" || method == "once" || method == "register" || method == "declare" || method == "emit" ||
        method == "off" || method == "remove" || method == "clear" || method == "has" || method == "listeners";
}

inline Json span(const Location& location)
{
    return {{"start", {location.begin.line, location.begin.column}}, {"end", {location.end.line, location.end.column}}};
}

inline Position originalPosition(const ProjectedSource& source, Position position, bool end = false)
{
    return positionAt(source.original, source.toOriginal(offset(source.projected, position), end));
}

inline Location originalLocation(const ProjectedSource& source, const Location& location)
{
    return Location{originalPosition(source, location.begin), originalPosition(source, location.end, true)};
}

inline std::string text(const ProjectedSource& source, const Location& location)
{
    const size_t start = offset(source.original, location.begin), end = offset(source.original, location.end);
    return source.original.substr(start, end - start);
}

// The AST identifies an actual source string token. Strip only its exact
// authored delimiter; no custom decoder or search for arbitrary call text.
struct NameToken
{
    Location interior;
    std::string prefix;
};
inline std::optional<NameToken> nameToken(const ProjectedSource& source, const Location& location, bool incomplete)
{
    const size_t begin = offset(source.original, location.begin), end = offset(source.original, location.end);
    if (begin >= end)
        return {};
    std::string_view raw{source.original.data() + begin, end - begin};
    size_t opening = 0;
    std::string close;
    if (raw.front() == '\'' || raw.front() == '"')
    {
        opening = 1;
        close = raw.front();
    }
    else if (raw.front() == '[')
    {
        size_t i = 1;
        while (i < raw.size() && raw[i] == '=')
            ++i;
        if (i >= raw.size() || raw[i] != '[')
            return {};
        opening = i + 1;
        close = "]" + std::string(raw.substr(1, opening - 2)) + "]";
    }
    else
        return {};
    size_t closing = 0;
    if (!incomplete)
    {
        if (raw.size() < opening + close.size() || raw.substr(raw.size() - close.size()) != close)
            return {};
        closing = close.size();
    }
    if (raw.size() < opening + closing)
        return {};
    // Upstream Lua long-bracket strings discard one initial newline. Keep
    // it outside the rename range so graph edits preserve layout/semantics.
    if (raw.front() == '[' && opening < raw.size() - closing)
    {
        if (raw[opening] == '\r')
        {
            ++opening;
            if (opening < raw.size() - closing && raw[opening] == '\n')
                ++opening;
        }
        else if (raw[opening] == '\n')
            ++opening;
    }
    return NameToken{Location{positionAt(source.original, begin + opening), positionAt(source.original, end - closing)},
        std::string(raw.substr(opening, raw.size() - opening - closing))};
}

inline std::optional<std::string> busOfType(TypeId type, const std::map<std::string, std::string>& busNames)
{
    const auto* table = get<TableType>(follow(type));
    if (!table || !table->name)
        return {};
    auto name = busNames.find(*table->name);
    return name == busNames.end() ? std::nullopt : std::optional<std::string>{name->second};
}

inline std::string label(TypeId type, const std::map<std::string, std::string>& busNames)
{
    // Only public display: private generated bus aliases are never inserted
    // into a user's source or returned as a new user-facing type name.
    ToStringOptions display;
    display.ignoreSyntheticName = true;
    display.hideTableKind = true;
    auto rendered = toStringDetailed(type, display);
    std::string result = std::move(rendered.name);
    if (rendered.invalid || result.find(prefix + "IndexedArg") != std::string::npos ||
        result.find(prefix + "SignalContract") != std::string::npos)
    {
        ToStringOptions options{true};
        options.hideTableKind = true;
        options.ignoreSyntheticName = true;
        result = toString(type, options);
    }
    const std::string generated = prefix + "IndexedBus";
    size_t at = 0;
    while ((at = result.find(generated, at)) != std::string::npos)
    {
        size_t end = at + generated.size();
        while (end < result.size() && std::isdigit(static_cast<unsigned char>(result[end])))
            ++end;
        if (busNames.count(result.substr(at, end - at)))
        {
            result.replace(at, end - at, "SignalBus");
            at += 9;
        }
        else
            at = end;
    }
    return signal_index::eventLabel(result);
}

inline Json portableTypeLabel(TypeId type, const std::map<std::string, std::string>& busNames)
{
    // A new declaration can be inserted in any call's authored scope. An
    // imported/private alias cannot be pasted there blindly. Use the actual
    // upstream structural rendering, and explicitly omit a code insertion
    // type when that immutable graph cannot be expressed inline.
    if (busOfType(type, busNames))
        return "SignalBus";
    ToStringOptions options{true};
    options.hideTableKind = true;
    options.ignoreSyntheticName = true;
    options.maxTypeLength = 8192;
    options.maxTableLength = 4096;
    auto rendered = toStringDetailed(type, options);
    if (rendered.invalid || rendered.error || rendered.cycle || rendered.truncated || rendered.name.empty() ||
        rendered.name.size() > 8192 || rendered.name.find(prefix) != std::string::npos ||
        rendered.name.find("__TuaBuiltin") != std::string::npos)
        return nullptr;
    try
    {
        Json(rendered.name).dump();
    }
    catch (const Json::type_error&)
    {
        return nullptr;
    }
    const std::string declaration = "type T = " + rendered.name;
    Allocator allocator;
    AstNameTable names(allocator);
    auto parsed = Parser::parse(declaration.data(), declaration.size(), names, allocator);
    if (!parsed.errors.empty() || parsed.root->body.size != 1 || !parsed.root->body.data[0]->is<AstStatTypeAlias>())
        return nullptr;
    return rendered.name;
}

inline Json packLabels(const std::vector<TypeId>& head, std::optional<TypePackId> tail,
    const std::vector<std::string>& names, const std::map<std::string, std::string>& busNames, bool requireClosed)
{
    if (head.size() > 64)
        return nullptr;
    if (tail)
        if (const auto* variadic = get<VariadicTypePack>(follow(*tail)); variadic && variadic->hidden)
            tail.reset();
    if (requireClosed)
    {
        signal_contract::ClosedPack guard;
        for (auto type : head)
            guard.traverse(type);
        if (tail)
            guard.traverse(*tail);
        if (!guard.closed)
            return nullptr;
    }
    Json result = Json::array();
    for (size_t i = 0; i < head.size(); ++i)
        result.push_back({{"name", i < names.size() && !names[i].empty() ? names[i] : "arg" + std::to_string(i + 1)}, {"type", label(head[i], busNames)}, {"insertType", portableTypeLabel(head[i], busNames)}});
    if (tail)
    {
        const auto* variadic = get<VariadicTypePack>(follow(*tail));
        if (!variadic)
            return nullptr;
        result.push_back({{"name", "..."}, {"type", label(variadic->ty, busNames)}, {"insertType", portableTypeLabel(variadic->ty, busNames)}});
    }
    return result;
}

inline Json packLabels(TypePackId pack, const std::vector<std::string>& names,
    const std::map<std::string, std::string>& busNames, bool requireClosed = true)
{
    auto [head, tail] = flatten(pack);
    return packLabels(head, tail, names, busNames, requireClosed);
}

inline std::vector<std::string> argumentNames(const AstExprFunction* callback)
{
    std::vector<std::string> names;
    if (callback)
        for (auto argument : callback->args)
            names.push_back(argument->name.value);
    return names;
}

inline std::vector<std::string> argumentNames(const AstExprCall& call, size_t begin)
{
    std::vector<std::string> names;
    for (size_t i = begin; i < call.args.size; ++i)
    {
        const auto* expression = call.args.data[i];
        if (auto local = expression->as<AstExprLocal>())
            names.push_back(local->local->name.value);
        else if (auto member = expression->as<AstExprIndexName>())
            names.push_back(member->index.value);
        else
            names.emplace_back();
    }
    return names;
}

inline Json actualEmit(const Module& module, const AstExprCall& call, size_t begin, NotNull<BuiltinTypes> builtins,
    const std::vector<std::string>& names, const std::map<std::string, std::string>& busNames)
{
    std::vector<TypeId> head;
    std::optional<TypePackId> tail;
    for (size_t i = begin; i < call.args.size; ++i)
    {
        const auto* expression = call.args.data[i];
        const auto actualPack = module.astTypePacks.find(expression);
        const auto actualType = module.astTypes.find(expression);
        if (i + 1 == call.args.size && actualPack)
        {
            auto [types, rest] = flatten(*actualPack);
            head.insert(head.end(), types.begin(), types.end());
            tail = rest;
        }
        else if (actualType)
        {
            TypeId type = *actualType;
            if (expression->is<AstExprConstantString>())
                type = builtins->stringType;
            else if (expression->is<AstExprConstantBool>())
                type = builtins->booleanType;
            head.push_back(type);
        }
        else if (actualPack)
            head.push_back(first(*actualPack).value_or(builtins->nilType));
        else
            return nullptr;
    }
    return packLabels(head, tail, names, busNames, true);
}

struct CheckedSite
{
    bool qualified = false;
    Json schema = nullptr;
    Json payload = nullptr;
    Json inferred = nullptr;
    std::vector<std::string> names;
};
struct CheckedModule
{
    std::map<SiteKey, CheckedSite> sites;
    Json slots = Json::array();
};
} // namespace signal_editor

class SignalEditor
{
    using EventKey = signal_editor::EventKey;
    using SiteKey = signal_editor::SiteKey;
    std::map<std::string, signal_editor::CheckedModule> checked;
    std::map<std::string, std::string> busNames;
    size_t generation = 0;

public:
    void reset() { *this = SignalEditor{}; }

    std::string publicTypeLabel(TypeId type) const
    {
        auto label = toString(type);
        // Ordinary upstream type labels remain unchanged. Only the actual
        // private analysis projection is displayed as its public type.
        return label.find(prefix) == std::string::npos ? label : signal_editor::label(type, busNames);
    }

    void synchronize(const SignalIndexCache& index, const std::set<std::string>& changed, bool rebuilt)
    {
        if (rebuilt)
            reset();
        if (generation != index.projectionGeneration)
        {
            busNames.clear();
            for (const auto& [id, definition] : index.busDefinitions)
                busNames.emplace(definition.first, id);
            generation = index.projectionGeneration;
            for (const auto& module : index.scannedModules)
                checked.erase(module);
        }
        for (const auto& module : changed)
            checked.erase(module);
    }

    // Native method qualification is supplied by the owner of the actual
    // attached MagicFunctions. Generated static selectors are additionally
    // identified by the exact source-backed selector map, never spelling.
    template<typename NativeMethod>
    void capture(const SignalIndexCache& index, const ProjectionMapping& mapping, const SourceModule& source,
        const Module& module, NotNull<BuiltinTypes> builtins, NativeMethod&& nativeMethod)
    {
        using namespace signal_editor;
        // A root-free projection intentionally has no projected source
        // bytes. Ordinary authored queries (including recovery) remain in
        // untouched upstream coordinates and need no Signal editor scan.
        if (!mapping.applied || busNames.empty())
        {
            checked.erase(source.name);
            return;
        }
        const auto facts = index.facts().find(source.name);
        auto projected = mapping.modules.find(source.name);
        if (facts == index.facts().end() || projected == mapping.modules.end())
        {
            checked.erase(source.name);
            return;
        }
        auto& result = checked[source.name];
        result = {};
        std::map<SiteKey, const signal_index::Operation*> operations;
        for (const auto& operation : facts->second.facts.operations)
            if (eventMethod(operation.method))
            {
                const auto key = signal_contract::siteKey(source.name, operation.call);
                operations.emplace(key, &operation);
                result.sites.emplace(key, CheckedSite{});
            }
        if (operations.empty() && source.parseErrors.empty())
            return;
        const auto& ownedSource = projected->second;
        struct Visit : AstVisitor
        {
            const ProjectionMapping& mapping;
            const ProjectedSource& source;
            const Module& module;
            NotNull<BuiltinTypes> builtins;
            const std::map<std::string, std::string>& busNames;
            const std::map<SiteKey, const signal_index::Operation*>& operations;
            CheckedModule& result;
            NativeMethod& nativeMethod;
            Visit(const ProjectionMapping& mapping, const ProjectedSource& source, const Module& module,
                NotNull<BuiltinTypes> builtins, const std::map<std::string, std::string>& busNames,
                const std::map<SiteKey, const signal_index::Operation*>& operations, CheckedModule& result, NativeMethod& nativeMethod)
                : mapping(mapping), source(source), module(module), builtins(builtins), busNames(busNames), operations(operations), result(result), nativeMethod(nativeMethod) {}
            bool visit(AstExprCall* call) override
            {
                const auto original = originalLocation(source, call->location);
                const auto key = signal_contract::siteKey(module.name, original);
                auto found = operations.find(key);
                const auto* method = call->self ? call->func->as<AstExprIndexName>() : nullptr;
                const char* selectorName = nullptr;
                if (!call->self)
                {
                    if (const auto* global = call->func->as<AstExprGlobal>())
                        selectorName = global->name.value;
                    else if (const auto* local = call->func->as<AstExprLocal>())
                        selectorName = local->local->name.value;
                }
                bool staticSelector = false;
                if (selectorName && found != operations.end())
                    if (auto selectors = mapping.editorMethods.find(module.name); selectors != mapping.editorMethods.end())
                        if (auto name = selectors->second.find(selectorName); name != selectors->second.end())
                            staticSelector = name->second == found->second->methodName;
                if (!method && !staticSelector)
                    return true;
                size_t eventArgument = staticSelector ? 1 : 0;
                if (call->args.size <= eventArgument)
                    return true;
                auto receiver = staticSelector ? call->args.data[0] : method->expr;
                const auto actualReceiver = module.astTypes.find(receiver);
                auto bus = actualReceiver ? busOfType(*actualReceiver, busNames) : std::nullopt;
                const auto actualCall = module.astOriginalCallTypes.find(call->func);
                if (!bus || !actualCall || (staticSelector ? !get<FunctionType>(follow(*actualCall)) :
                    (!eventMethod(method->index.value) || !nativeMethod(*actualCall, method->index.value))))
                    return true;
                const auto* event = call->args.data[eventArgument];
                // Incomplete lexer recovery and an authored empty string are
                // completion slots only. Never publish them as known events.
                if (event->is<AstExprError>() || (event->is<AstExprConstantString>() && event->as<AstExprConstantString>()->value.size == 0))
                    if (auto token = nameToken(source, originalLocation(source, event->location), event->is<AstExprError>()))
                        result.slots.push_back({{"busId", *bus}, {"module", module.name}, {"span", span(token->interior)},
                            {"prefix", signal_index::eventLabel(token->prefix)}});
                if (found == operations.end() || found->second->bus != *bus)
                    return true;
                auto& fact = result.sites.at(key);
                const auto& operation = *found->second;
                fact.qualified = true;
                const size_t payloadArgument = eventArgument + 1;
                const auto* callback = call->args.size == payloadArgument + 1 ? call->args.data[payloadArgument]->as<AstExprFunction>() : nullptr;
                if (operation.method == "emit")
                {
                    fact.names = argumentNames(*call, payloadArgument);
                    if (!operation.incompleteArguments)
                        fact.inferred = actualEmit(module, *call, payloadArgument, builtins, fact.names, busNames);
                }
                else if (callback)
                {
                    fact.names = argumentNames(callback);
                    if (operation.annotatedCallback)
                        if (const auto actual = module.astTypes.find(callback))
                            if (const auto* function = get<FunctionType>(follow(*actual)))
                                fact.payload = packLabels(function->argTypes, fact.names, busNames, false);
                }
                if (staticSelector)
                {
                    const auto* function = get<FunctionType>(follow(*actualCall));
                    auto [head, tail] = flatten(function->argTypes);
                    if (operation.method == "emit" && head.size() >= 2)
                    {
                        head.erase(head.begin(), head.begin() + 2);
                        fact.schema = packLabels(head, tail, fact.names, busNames, !operation.explicitPayload);
                    }
                    else if (head.size() >= 3)
                        if (const auto* handler = get<FunctionType>(follow(head[2])))
                            fact.schema = packLabels(handler->argTypes, fact.names, busNames, !operation.explicitPayload);
                }
                return true;
            }
            bool visit(AstType*) override { return false; }
        } visitor{mapping, ownedSource, module, builtins, busNames, operations, result, nativeMethod};
        source.root->visit(&visitor);
    }

    bool hasContext(const SignalIndexCache& index, const std::string& module, Position position) const
    {
        if (auto facts = index.facts().find(module); facts != index.facts().end())
            for (const auto& op : facts->second.facts.operations)
                if (signal_editor::eventMethod(op.method) && op.eventSpan.begin <= position && position <= op.eventSpan.end)
                    return true;
        if (auto found = checked.find(module); found != checked.end())
            for (const auto& slot : found->second.slots)
            {
                const auto& start = slot.at("span").at("start"), &end = slot.at("span").at("end");
                if (Position{start[0], start[1]} <= position && position <= Position{end[0], end[1]})
                    return true;
            }
        return false;
    }

    std::set<std::string> relatedModules(const SignalIndexCache& index, const std::string& module, Position position) const
    {
        std::set<EventKey> keys;
        if (auto facts = index.facts().find(module); facts != index.facts().end())
            for (const auto& op : facts->second.facts.operations)
                if (signal_editor::eventMethod(op.method) && op.eventSpan.begin <= position && position <= op.eventSpan.end)
                    keys.emplace(op.bus, op.event);
        std::set<std::string> result;
        if (!keys.empty())
            for (const auto& [target, facts] : index.facts())
                for (const auto& op : facts.facts.operations)
                    if (keys.count({op.bus, op.event}))
                        result.insert(target);
        return result;
    }

    std::set<std::string> eventModules(const SignalIndexCache& index) const
    {
        std::set<std::string> result;
        for (const auto& [module, facts] : index.facts())
            if (std::any_of(facts.facts.operations.begin(), facts.facts.operations.end(), [](const auto& op) {
                return signal_editor::eventMethod(op.method);
            }))
                result.insert(module);
        return result;
    }

    // The checked module result is a retained label projection. Never serve
    // a stale fact for an upstream dirty module. The explicit workspace
    // graph request first checks dirty event-bearing modules on the same
    // retained Frontend; ordinary positional queries need not do that.
    template<typename Contract, typename Conflict>
    Json facts(Frontend& frontend, const SignalIndexCache& index, const ProjectionMapping& mapping,
        const std::string& entry, Contract&& contract, Conflict&& conflict) const
    {
        using namespace signal_editor;
        struct Group
        {
            Json value;
            unsigned nameRank = 4;
            std::vector<std::string> names;
            Json schema = nullptr;
        };
        std::map<EventKey, Group> groups;
        std::map<std::string, std::string> busModules;
        for (const auto& [module, cached] : index.facts())
            for (const auto& constructor : cached.facts.constructors)
                busModules[constructor.id] = module;
        for (const auto& [module, cached] : index.facts())
        {
            auto source = mapping.modules.find(module);
            if (source == mapping.modules.end())
                continue;
            const auto retained = checked.find(module);
            const bool clean = retained != checked.end() && !frontend.isDirty(module);
            for (const auto& op : cached.facts.operations)
            {
                if (op.event.empty() || !eventMethod(op.method) || !busModules.count(op.bus))
                    continue;
                auto token = nameToken(source->second, op.eventSpan, false);
                if (!token || token->interior.begin == token->interior.end)
                    continue;
                const CheckedSite* checkedSite = nullptr;
                if (clean)
                {
                    auto site = retained->second.sites.find(signal_contract::siteKey(module, op.call));
                    if (site == retained->second.sites.end() || !site->second.qualified)
                        continue;
                    checkedSite = &site->second;
                }
                EventKey key{op.bus, op.event};
                auto& group = groups[key];
                const std::string receiver = text(source->second, op.receiver), method = text(source->second, op.methodName);
                if (group.value.is_null())
                    group.value = {{"busId", op.bus}, {"busModule", busModules.at(op.bus)}, {"bus", receiver},
                        {"eventKey", signal_index::luaString(op.event)}, {"name", signal_index::eventLabel(op.event)},
                        {"resolvedPayload", nullptr}, {"schemaConflict", false}, {"calls", Json::array()}};
                if (checkedSite)
                {
                    if (group.schema.is_null() && !checkedSite->schema.is_null())
                        group.schema = checkedSite->schema;
                    const unsigned rank = op.method == "declare" ? 0 : op.annotatedCallback ? 1 : op.inlineCallback ? 2 : 3;
                    if (rank < group.nameRank && !checkedSite->names.empty())
                    {
                        group.nameRank = rank;
                        group.names = checkedSite->names;
                    }
                }
                group.value["calls"].push_back({{"module", module}, {"receiver", receiver}, {"method", method},
                    {"eventSpan", span(op.eventSpan)}, {"nameSpan", span(token->interior)}, {"callSpan", span(op.call)},
                    {"statement", {op.statement.line, op.statement.column}},
                    {"payload", checkedSite ? checkedSite->payload : Json(nullptr)},
                    {"inferredPayload", checkedSite ? checkedSite->inferred : Json(nullptr)}});
            }
        }
        std::set<SiteKey> staticConflicts;
        for (const auto& diagnostic : mapping.diagnostics)
            if (diagnostic.value("code", "") == "TL5005")
            {
                const auto& location = diagnostic.at("span");
                staticConflicts.emplace(diagnostic.at("module").get<std::string>(), location.at("start")[0].get<unsigned>(),
                    location.at("start")[1].get<unsigned>(), location.at("end")[0].get<unsigned>(), location.at("end")[1].get<unsigned>());
            }
        Json events = Json::array();
        for (auto& [key, group] : groups)
        {
            bool schemaConflict = conflict(key);
            for (const Json& call : group.value.at("calls"))
            {
                const Json& location = call.at("eventSpan");
                schemaConflict |= staticConflicts.count({call.at("module").get<std::string>(), location.at("start")[0].get<unsigned>(),
                    location.at("start")[1].get<unsigned>(), location.at("end")[0].get<unsigned>(), location.at("end")[1].get<unsigned>()}) != 0;
            }
            group.value["schemaConflict"] = schemaConflict;
            if (!schemaConflict)
            {
                if (auto actual = contract(key))
                    group.value["resolvedPayload"] = packLabels(actual->pack, group.names, busNames);
                else if (!index.capturedEvents.count(key))
                {
                    if (!group.schema.is_null())
                        for (size_t i = 0; i < group.schema.size() && i < group.names.size(); ++i)
                            if (!group.names[i].empty() && group.schema[i]["name"] != "...")
                                group.schema[i]["name"] = group.names[i];
                    group.value["resolvedPayload"] = group.schema;
                }
            }
            events.push_back(std::move(group.value));
        }
        Json slots = Json::array();
        if (auto found = checked.find(entry); found != checked.end() && !frontend.isDirty(entry))
            slots = found->second.slots;
        return {{"signalEvents", std::move(events)}, {"signalSlots", std::move(slots)}};
    }
};
} // namespace tua_domain_spike
