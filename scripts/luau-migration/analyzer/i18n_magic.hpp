#pragma once

// Locale/catalog facts come from core's bounded literal Lua data parser.
// They are not another Lua language solver. All authored expression and
// callable identities are resolved by the one retained upstream Frontend.
#include "ecs_magic.hpp"
#include "pool_magic.hpp"
#include "../domains/projection.hpp"
#include <Luau/Frontend.h>
#include <Luau/AstQuery.h>
#include <nlohmann/json.hpp>

namespace tua_i18n
{
using namespace Luau;
using Json = nlohmann::json;

enum class Shape { Dynamic, Text, Dialogue };
enum class Operation { Translate, Locale, Dialogue, Template };
struct Key
{
    Shape shape = Shape::Dynamic;
    std::set<std::string> placeholders;
    bool plural = false;
    bool operator==(const Key& other) const
    {
        return shape == other.shape && placeholders == other.placeholders && plural == other.plural;
    }
};

enum class WrapperKind { Key, Locale };
using WrapperParameters = std::vector<std::pair<size_t, WrapperKind>>;
using WrapperId = std::pair<unsigned, unsigned>; // source-owned function definition start

struct Facts
{
    Json uses = Json::array();
    Json diagnostics = Json::array();
    std::set<std::string> keys;
    bool usesKey = false, usesLocale = false;
    std::map<WrapperId, WrapperParameters> wrappers;
};

struct Catalog;
inline Facts capture(Catalog&, const SourceModule&, const Module&);

struct Catalog
{
    std::map<std::string, Key> keys;
    std::set<std::string> locales;
    std::map<ModuleName, Facts> retained;
    Json prior = nullptr;
    TypeId lines = nullptr;
    const Scope* hostScope = nullptr;
    std::map<ModuleName, bool> candidate;
    std::set<ModuleName> targets;
    std::map<std::pair<ModuleName, std::string>, ModuleName> priorEdges;
    Json priorRoles = nullptr;

    void reset()
    {
        keys.clear();
        locales.clear();
        retained.clear();
        prior = nullptr;
        lines = nullptr;
        hostScope = nullptr;
        candidate.clear();
        targets.clear();
        priorEdges.clear();
        priorRoles = nullptr;
    }
    void attach(Frontend& frontend);
    bool localeAvailable(std::string locale) const
    {
        while (!locale.empty())
        {
            if (locales.count(locale))
                return true;
            const auto dash = locale.rfind('-');
            if (dash == std::string::npos)
                return false;
            locale.resize(dash);
        }
        return false;
    }
    std::set<ModuleName> synchronize(const Json& input)
    {
        if (input == prior)
            return {};
        if (!input.is_object() || !input.at("keys").is_object() || input.at("keys").size() > 32768 ||
            !input.at("locales").is_array() || input.at("locales").size() > 64)
            throw std::runtime_error("Invalid I18n catalog qualification bound");
        std::map<std::string, Key> next;
        size_t placeholders = 0;
        for (const auto& [name, item] : input.at("keys").items())
        {
            if (name.empty() || name.size() > 4096 || !item.at("placeholders").is_array() ||
                item.at("placeholders").size() > 128)
                throw std::runtime_error("Invalid I18n key qualification bound");
            Key key;
            const auto shape = item.at("shape").get<std::string>();
            if (shape == "text")
                key.shape = Shape::Text;
            else if (shape == "dialogue")
                key.shape = Shape::Dialogue;
            else if (shape != "dynamic")
                throw std::runtime_error("Invalid I18n key shape");
            key.plural = item.at("plural").get<bool>();
            placeholders += item.at("placeholders").size();
            if (placeholders > 131072)
                throw std::runtime_error("Invalid I18n placeholder qualification bound");
            for (const auto& field : item.at("placeholders"))
            {
                const auto name = field.get<std::string>();
                if (name.empty() || name.size() > 4096 || !key.placeholders.insert(name).second)
                    throw std::runtime_error("Invalid I18n placeholder");
            }
            next.emplace(name, std::move(key));
        }
        auto nextLocales = input.at("locales").get<std::set<std::string>>();
        for (const auto& locale : nextLocales)
            if (locale.empty() || locale.size() > 256)
                throw std::runtime_error("Invalid I18n locale");
        std::set<std::string> changed;
        bool keysChanged = next.size() != keys.size();
        for (const auto& [name, key] : next)
        {
            const auto old = keys.find(name);
            if (old == keys.end())
                keysChanged = true;
            if (old == keys.end() || !(old->second == key))
                changed.insert(name);
        }
        for (const auto& [name, _] : keys)
            if (!next.count(name))
            {
                keysChanged = true;
                changed.insert(name);
            }
        const bool localesChanged = nextLocales != locales;
        std::set<ModuleName> dirty;
        for (const auto& [module, facts] : retained)
            if ((facts.usesKey && keysChanged) || (facts.usesLocale && localesChanged) ||
                std::any_of(facts.keys.begin(), facts.keys.end(), [&](const auto& key) { return changed.count(key); }))
                dirty.insert(module);
        keys = std::move(next);
        locales = std::move(nextLocales);
        prior = input;
        return dirty;
    }
    void synchronizeSources(const std::map<ModuleName, std::string>& sources, const Json& roles,
        const std::map<std::pair<ModuleName, std::string>, ModuleName>& edges,
        const std::set<ModuleName>& changed, const tua_domain_spike::ProjectionMapping& projection)
    {
        // Lexical roots are a cheap conservative work selector only.
        // The actual global marker and annotated checked function origins
        // admit facts. Reverse require closure covers reexported aliases.
        bool graphChanged = candidate.size() != sources.size() || edges != priorEdges || roles != priorRoles;
        for (auto it = candidate.begin(); it != candidate.end();)
            if (!sources.count(it->first))
            {
                retained.erase(it->first);
                it = candidate.erase(it);
                graphChanged = true;
            }
            else
                ++it;
        for (const auto& [module, source] : sources)
        {
            if (candidate.count(module) && !changed.count(module))
                continue;
            const std::string* text = &source;
            if (auto mapped = projection.modules.find(module); mapped != projection.modules.end())
                text = &mapped->second.original;
            const bool root = text->find("I18n") != std::string::npos ||
                module == "@tua-host-modules/tuai18n.luau";
            if (auto old = candidate.find(module); old == candidate.end() || old->second != root)
                graphChanged = true;
            candidate[module] = root;
            retained.erase(module);
        }
        if (!graphChanged)
            return;
        priorEdges = edges;
        priorRoles = roles;
        std::map<ModuleName, std::vector<ModuleName>> reverse;
        for (const auto& [edge, target] : edges)
            reverse[target].push_back(edge.first);
        std::set<ModuleName> connected;
        std::vector<ModuleName> queue;
        for (const auto& [module, root] : candidate)
            if (root && connected.insert(module).second)
                queue.push_back(module);
        for (size_t i = 0; i < queue.size(); ++i)
            if (auto importers = reverse.find(queue[i]); importers != reverse.end())
                for (const auto& importer : importers->second)
                    if (connected.insert(importer).second)
                        queue.push_back(importer);
        targets.clear();
        for (const auto& module : connected)
            if (sources.count(module) && roles.value(module, "authored") == "authored")
                targets.insert(module);
        // Retain a host-interface wrapper definition only through the
        // real native magic. Other nonauthored sources are not editor uses.
    }

    void captureModule(const SourceModule& source, const Module& module)
    {
        if (lines && targets.count(source.name))
            retained[source.name] = capture(*this, source, module);
        else
            retained.erase(source.name);
    }

    Json usesFor(const std::set<ModuleName>& modules) const
    {
        Json result = Json::object();
        size_t count = 0;
        for (const auto& module : modules)
            if (auto facts = retained.find(module); facts != retained.end() && !facts->second.uses.empty())
            {
                count += facts->second.uses.size();
                if (count > 131072)
                    throw std::runtime_error("Project I18n use bound exceeded");
                result[module] = facts->second.uses;
            }
        return result;
    }

    Json diagnosticsFor(const std::set<ModuleName>& modules) const
    {
        Json result = Json::array();
        for (const auto& module : modules)
            if (auto facts = retained.find(module); facts != retained.end())
                for (const auto& diagnostic : facts->second.diagnostics)
                    result.push_back(diagnostic);
        return result;
    }
};

inline std::optional<std::string> literal(AstExpr* expression)
{
    return expression ? tua_ecs_spike::literal(unwrapGroup(expression)) : std::nullopt;
}

struct Hook final : tua_ecs_spike::NewSolverMagic
{
    Catalog& catalog;
    Operation operation;
    Hook(Catalog& catalog, Operation op): catalog(catalog), operation(op) {}

    bool infer(const MagicFunctionCallContext& context) override
    {
        if (operation != Operation::Translate || context.callSite->self || context.callSite->args.size < 1)
            return false;
        const auto name = literal(context.callSite->args.data[0]);
        if (!name)
            return false; // computed key retains the documented gradual boundary
        const auto found = catalog.keys.find(*name);
        if (found == catalog.keys.end() || found->second.shape == Shape::Dynamic)
            return false;
        // The actual upstream signature still checks arity and argument types.
        tua_ecs_spike::bindResult(context, found->second.shape == Shape::Text
            ? context.solver->builtinTypes->stringType : catalog.lines);
        return true;
    }
};

inline const Hook* hook(TypeId type)
{
    const auto function = get<FunctionType>(follow(type));
    return function && function->magic ? dynamic_cast<const Hook*>(function->magic.get()) : nullptr;
}

inline void Catalog::attach(Frontend& frontend)
{
    const auto binding = tua_ecs_spike::lookupHostBinding(frontend.globals, "I18n");
    if (!binding)
        return;
    const auto alias = frontend.globals.globalScope->lookupType("I18nLines");
    if (!alias)
        throw std::runtime_error("Missing trusted I18nLines alias");
    lines = follow(alias->type);
    hostScope = frontend.globals.globalScope.get();
    const auto table = get<TableType>(follow(*binding));
    if (!table)
        throw std::runtime_error("Missing trusted I18n runtime");
    for (const auto& [name, operation] : std::map<std::string, Operation>{
        {"t", Operation::Translate}, {"setLocale", Operation::Locale},
        {"dialogue", Operation::Dialogue}, {"dialogueTemplate", Operation::Template}})
    {
        const auto field = table->props.find(name);
        if (field == table->props.end() || !field->second.readTy || !get<FunctionType>(follow(*field->second.readTy)))
            throw std::runtime_error("Missing trusted I18n operation " + name);
        attachMagicFunction(follow(*field->second.readTy), std::make_shared<Hook>(*this, operation));
    }
}

inline Json span(const Location& location)
{
    return {{"start", {location.begin.line, location.begin.column}},
            {"end", {location.end.line, location.end.column}}};
}

inline Json diagnostic(const ModuleName& module, const Location& location, const std::string& message, const char* severity)
{
    return {{"module", module}, {"origin", "domain"}, {"code", "TL5010"},
            {"span", span(location)}, {"message", message}, {"severity", severity}};
}

inline Facts capture(Catalog& catalog, const SourceModule& source, const Module& module)
{
    // Wrapper annotations are semantic declarations, not a search for a
    // particular call spelling. The authored annotation must resolve to the
    // trusted project alias (a shadow alias of even the same underlying
    // primitive type does not acquire localization meaning). Actual
    // FunctionDefinition provenance survives imported interface cloning.
    struct Wrappers final : AstVisitor
    {
        Catalog& catalog;
        const Module& module;
        std::map<WrapperId, WrapperParameters> parameters;
        size_t budget = 131072;
        Wrappers(Catalog& catalog, const Module& module): catalog(catalog), module(module) {}
        bool visit(AstNode*) override
        {
            if (!budget)
                return false;
            --budget;
            return true;
        }
        bool visit(AstExprFunction* fn) override
        {
            if (!visit(static_cast<AstNode*>(fn)))
                return false;
            WrapperParameters result;
            for (size_t i = 0; i < fn->args.size; ++i)
            {
                const auto annotation = fn->args.data[i]->annotation;
                const auto reference = annotation ? annotation->as<AstTypeReference>() : nullptr;
                if (!reference || reference->prefix || reference->hasParameterList)
                    continue;
                const std::string name = reference->name.value;
                if (name != "I18nKey" && name != "I18nLocale")
                    continue;
                const auto scope = findScopeAtPosition(module, reference->location.begin);
                for (auto current = scope.get(); current; current = current->parent.get())
                    if (current->privateTypeBindings.count(name) || current->exportedTypeBindings.count(name))
                    {
                        if (current == catalog.hostScope)
                            result.emplace_back(i + (fn->self ? 1 : 0), name == "I18nKey" ? WrapperKind::Key : WrapperKind::Locale);
                        break;
                    }
            }
            if (!result.empty())
            {
                const auto actual = module.astTypes.find(fn);
                const auto fnType = actual ? get<FunctionType>(follow(*actual)) : nullptr;
                if (fnType && fnType->definition && fnType->definition->definitionModuleName == module.name)
                {
                    const auto position = fnType->definition->definitionLocation.begin;
                    parameters[{position.line, position.column}] = std::move(result);
                }
            }
            return true;
        }
    } wrappers(catalog, module);
    source.root->visit(&wrappers);
    if (!wrappers.budget)
        throw std::runtime_error("I18n wrapper declaration exceeds the qualification bound");

    // Facts are captured only after the module has actually been checked.
    // Aliased/imported functions keep their native marker in upstream interfaces;
    // shadows and unrelated methods with identical spellings do not match it.
    struct Visitor final : AstVisitor
    {
        Catalog& catalog;
        const Module& module;
        Facts facts;
        size_t budget = 131072;

        Visitor(Catalog& catalog, const Module& module): catalog(catalog), module(module) {}

        bool visit(AstNode*) override
        {
            if (!budget)
                return false;
            --budget;
            return true;
        }

        bool visit(AstExprCall* call) override
        {
            if (!visit(static_cast<AstNode*>(call)))
                return false;
            const auto actual = module.astOriginalCallTypes.find(call->func);
            const auto marker = actual ? hook(*actual) : nullptr;
            if (!marker)
            {
                const auto fn = actual ? get<FunctionType>(follow(*actual)) : nullptr;
                if (!fn || !fn->definition || !fn->definition->definitionModuleName)
                    return true;
                const auto& owner = *fn->definition->definitionModuleName;
                const auto position = fn->definition->definitionLocation.begin;
                const auto* definitions = &facts.wrappers;
                if (owner != module.name)
                {
                    auto imported = catalog.retained.find(owner);
                    if (imported == catalog.retained.end())
                        return true;
                    definitions = &imported->second.wrappers;
                }
                const auto definition = definitions->find({position.line, position.column});
                if (definition == definitions->end())
                    return true;
                for (const auto& [index, kind] : definition->second)
                {
                    if (kind == WrapperKind::Key)
                        facts.usesKey = true;
                    else
                        facts.usesLocale = true;
                    if (index < (call->self ? 1 : 0))
                        continue;
                    const auto sourceIndex = index - (call->self ? 1 : 0);
                    if (sourceIndex >= call->args.size)
                        continue;
                    auto expression = unwrapGroup(call->args.data[sourceIndex]);
                    if (auto value = literal(expression))
                    {
                        if (kind == WrapperKind::Key)
                        {
                            facts.keys.insert(*value);
                            facts.uses.push_back({{"kind", "key"}, {"value", *value}, {"span", span(expression->location)},
                                {"callSpan", span(call->location)}, {"translation", false}});
                            if (!catalog.keys.count(*value))
                                facts.diagnostics.push_back(diagnostic(module.name, expression->location,
                                    "unknown i18n key `" + *value + "`", "error"));
                        }
                        else
                        {
                            facts.uses.push_back({{"kind", "locale"}, {"value", *value}, {"span", span(expression->location)}});
                            if (!catalog.localeAvailable(*value))
                                facts.diagnostics.push_back(diagnostic(module.name, expression->location,
                                    "i18n locale `" + *value + "` has no configured catalog", "warning"));
                        }
                    }
                }
                return true;
            }
            if (&marker->catalog != &catalog || call->self)
                return true;
            const bool translate = marker->operation == Operation::Translate;
            const bool localeOnly = marker->operation == Operation::Locale;
            const size_t localeIndex = translate ? 2 : localeOnly ? 0 : 3;
            facts.usesKey |= !localeOnly;
            facts.usesLocale = true;
            auto arg = [&](size_t index) -> AstExpr* {
                return index < call->args.size ? unwrapGroup(call->args.data[index]) : nullptr;
            };
            auto report = [&](AstExpr* expr, std::string text, const char* severity = "error") {
                facts.diagnostics.push_back(diagnostic(module.name, expr->location, text, severity));
            };
            if (auto locale = literal(arg(localeIndex)))
            {
                facts.uses.push_back({{"kind", "locale"}, {"value", *locale}, {"span", span(arg(localeIndex)->location)}});
                if (!catalog.localeAvailable(*locale))
                    report(arg(localeIndex), "i18n locale `" + *locale + "` has no configured catalog", "warning");
            }
            if (localeOnly || !arg(0))
                return true;
            const auto key = literal(arg(0));
            if (!key)
                return true;
            facts.keys.insert(*key);
            Json use = {{"kind", "key"}, {"value", *key}, {"span", span(arg(0)->location)},
                        {"callSpan", span(call->location)}, {"translation", translate}};
            if (auto locale = literal(arg(localeIndex)))
                use["locale"] = *locale;
            if (auto args = arg(1); translate && args && args->is<AstExprTable>())
                use["argumentsSpan"] = span(args->location);
            facts.uses.push_back(std::move(use));
            const auto found = catalog.keys.find(*key);
            if (found == catalog.keys.end())
            {
                // Dialogue has an explicit source fallback; missing catalog
                // prose is a coverage warning from the authored dialogue index.
                if (translate)
                    report(arg(0), "unknown i18n key `" + *key + "`");
                return true;
            }
            if (!translate || found->second.placeholders.empty())
                return true;
            std::set<std::string> missing = found->second.placeholders;
            const auto args = arg(1);
            bool known = !args || args->is<AstExprConstantNil>();
            const auto table = args ? args->as<AstExprTable>() : nullptr;
            if (table)
            {
                known = true;
                for (const auto& field : table->items)
                {
                    if (auto name = literal(field.key))
                        missing.erase(*name);
                    else if (field.key)
                        known = false; // computed property could provide a required field
                }
            }
            else if (args)
                if (auto type = module.astTypes.find(args))
                    if (auto record = get<TableType>(follow(*type)); record && !record->indexer && record->state != TableState::Free)
                    {
                        known = true;
                        for (const auto& [name, property] : record->props)
                            if (property.readTy)
                                missing.erase(name);
                    }
            if (known && !missing.empty())
            {
                std::string names;
                for (const auto& name : missing)
                    names += (names.empty() ? "" : ", ") + std::string("`") + name + "`";
                report(arg(0), "i18n key `" + *key + "` needs argument" +
                    (missing.size() == 1 ? " " : "s ") + names);
            }
            if (found->second.plural && args)
            {
                // count of a statically known plural is numeric. The ordinary
                // argument type allows arbitrary interpolation values.
                const auto type = module.astTypes.find(args);
                const auto count = type ? tua_pool::property(*type, "count") : std::nullopt;
                if (count && !isNumber(follow(*count)) && !get<AnyType>(follow(*count)) &&
                    !get<UnknownType>(follow(*count)) && !get<ErrorType>(follow(*count)))
                {
                    AstExpr* at = args;
                    if (table)
                        for (const auto& item : table->items)
                            if (literal(item.key) == std::optional<std::string>{"count"})
                                at = item.value;
                    report(at, "i18n plural key `" + *key + "` needs a numeric count");
                }
            }
            return true;
        }
    } visitor(catalog, module);
    visitor.facts.wrappers = std::move(wrappers.parameters);
    source.root->visit(&visitor);
    if (!visitor.budget)
        throw std::runtime_error("I18n checked call fact capture exceeds the qualification bound");
    return std::move(visitor.facts);
}
}
