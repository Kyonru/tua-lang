#pragma once

// Static call hierarchy over pinned upstream function definition identities.
// The Luau-LSP CallHierarchy operation is the precedent. Reuse the retained
// checked module AST and explicit reverse require closure, never infer call
// edges from identifier spellings or run a second checker.
#include "editor_document.hpp"
#include "editor_source_index.hpp"
#include "editor_property_references.hpp"

namespace tua_editor
{
struct FunctionIdentity
{
    ModuleName module;
    Location definition;

    bool operator<(const FunctionIdentity& other) const
    {
        return std::tie(module, definition.begin, definition.end) <
            std::tie(other.module, other.definition.begin, other.definition.end);
    }
    bool operator==(const FunctionIdentity& other) const
    {
        return module == other.module && definition == other.definition;
    }
};

inline std::optional<FunctionIdentity> functionIdentity(TypeId type)
{
    if (!type)
        return std::nullopt;
    auto function = get<FunctionType>(follow(type));
    if (!function || !function->definition || !function->definition->definitionModuleName)
        return std::nullopt;
    const auto& definition = *function->definition;
    if (!(definition.definitionLocation.begin < definition.definitionLocation.end))
        return std::nullopt;
    return FunctionIdentity{*definition.definitionModuleName, definition.definitionLocation};
}

inline bool collectFunctionIdentities(TypeId type, std::set<FunctionIdentity>& result,
    std::set<TypeId>& seen, size_t depth = 0)
{
    if (!type || depth > 32 || seen.size() >= maxTypeGraphNodes)
        return false;
    type = follow(type);
    if (!seen.insert(type).second)
        return true;
    if (auto identity = functionIdentity(type))
    {
        result.insert(std::move(*identity));
        return result.size() <= maxSignatures;
    }
    const std::vector<TypeId>* parts = nullptr;
    if (auto intersection = get<IntersectionType>(type))
        parts = &intersection->parts;
    else if (auto unionType = get<UnionType>(type))
        parts = &unionType->options;
    // A known branch mixed with an unknown/dynamic callable does not prove
    // the actual target. Require every checked alternative to qualify.
    return parts && !parts->empty() && std::all_of(parts->begin(), parts->end(),
        [&](TypeId part) { return collectFunctionIdentities(part, result, seen, depth + 1); });
}

inline std::set<FunctionIdentity> functionIdentities(TypeId type)
{
    std::set<FunctionIdentity> result;
    std::set<TypeId> visited;
    if (!collectFunctionIdentities(type, result, visited))
        result.clear();
    return result;
}

inline TypeId expressionType(const Module& module, const AstExpr* expression)
{
    if (auto type = module.astTypes.find(expression))
        return *type;
    return nullptr;
}

inline std::set<FunctionIdentity> selectedFunctions(const Module& module, const SourceModule& source, Position position)
{
    // Resolve declaration selections directly from actual AST owners. In
    // particular, an initializer function may have a zero-width upstream
    // originalNameLocation; its authored variable/table key still exists.
    auto ancestry = findAstAncestryOfPosition(source, position, true);
    for (auto it = ancestry.rbegin(); it != ancestry.rend(); ++it)
    {
        if (auto statement = (*it)->as<AstStatLocalFunction>(); statement && statement->name->location.containsClosed(position))
            return functionIdentities(expressionType(module, statement->func));
        if (auto statement = (*it)->as<AstStatFunction>(); statement && statement->name->location.containsClosed(position))
            return functionIdentities(expressionType(module, statement->func));
        if (auto statement = (*it)->as<AstStatLocal>())
            for (size_t i = 0; i < std::min(statement->vars.size, statement->values.size); ++i)
                if (statement->vars.data[i]->location.containsClosed(position) &&
                    statement->values.data[i]->is<AstExprFunction>())
                    return functionIdentities(expressionType(module, statement->values.data[i]));
        if (auto statement = (*it)->as<AstStatAssign>())
            for (size_t i = 0; i < std::min(statement->vars.size, statement->values.size); ++i)
                if (statement->vars.data[i]->location.containsClosed(position) &&
                    statement->values.data[i]->is<AstExprFunction>())
                    return functionIdentities(expressionType(module, statement->values.data[i]));
        if (auto table = (*it)->as<AstExprTable>())
            for (const auto& item : table->items)
                if (item.key && item.key->location.containsClosed(position) && item.value && item.value->is<AstExprFunction>())
                    return functionIdentities(expressionType(module, item.value));
        if (auto function = (*it)->as<AstExprFunction>(); function && Location(function->location.begin, 8).containsClosed(position))
            return functionIdentities(expressionType(module, function));
    }
    auto selected = findExprOrLocalAtPosition(source, position);
    if (auto local = selected.getLocal())
        if (auto scope = findScopeAtPosition(module, position))
            return functionIdentities(scope->lookup(local).value_or(nullptr));
    if (auto expression = selected.getExpr())
        return functionIdentities(expressionType(module, expression));
    return {};
}

inline std::set<ModuleName> callHierarchyCheckTargets(const Module& module, const SourceModule& source,
    Position position, const Json& request)
{
    std::set<ModuleName> targets;
    for (const auto& function : selectedFunctions(module, source, position))
        if (request.at("sources").contains(function.module) &&
            (!request.contains("sourceRoles") || request.at("sourceRoles").value(function.module, "authored") == "authored"))
        {
            auto closure = reverseReferenceClosure(function.module, request);
            if (!closure)
                return {};
            targets.insert(closure->begin(), closure->end());
            if (targets.size() > maxReferenceModules)
                return {};
        }
    return targets;
}

struct HierarchyName
{
    std::string name;
    Location range;
    Location selection;
    bool method = false;
};

struct StaticCall
{
    FunctionIdentity target;
    FunctionIdentity caller;
    Location site; // already authored coordinates
};

constexpr size_t maxHierarchyVisits = 1000000;
constexpr size_t maxHierarchySites = 16384;

struct HierarchyVisitor : AstVisitor
{
    const Module& module;
    const SourceModule& source;
    const DocumentSourceView& structural;
    const IndexedEditorSource& indexed;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    size_t& totalVisits;
    size_t& totalSites;
    std::map<const AstExprFunction*, HierarchyName> pendingNames;
    std::map<FunctionIdentity, Json> items;
    std::vector<std::optional<FunctionIdentity>> callers;
    std::vector<StaticCall> calls;

    HierarchyVisitor(const Module& module, const SourceModule& source, const DocumentSourceView& structural,
        const IndexedEditorSource& indexed, const std::shared_ptr<FrontendCancellationToken>& cancellation,
        size_t& totalVisits, size_t& totalSites)
        : module(module), source(source), structural(structural), indexed(indexed), cancellation(cancellation),
          totalVisits(totalVisits), totalSites(totalSites)
    {
    }

    bool step()
    {
        if (++totalVisits > maxHierarchyVisits)
            throw std::runtime_error("Call hierarchy AST visit bound exceeded");
        return !cancellation->requested();
    }

    void site()
    {
        if (++totalSites > maxHierarchySites)
            throw std::runtime_error("Call hierarchy static site bound exceeded");
    }

    bool visit(AstNode*) override { return step(); }
    bool visit(AstType*) override { return false; } // erased typeof calls aren't runtime call edges
    bool visit(AstTypePack*) override { return false; }

    void name(AstExprFunction* function, const Location& range, const Location& selection,
        std::string label, bool method = false)
    {
        if (function && !label.empty() && label.size() <= maxLabelBytes)
        {
            if (pendingNames.size() >= maxHierarchySites && !pendingNames.count(function))
                throw std::runtime_error("Call hierarchy declaration bound exceeded");
            pendingNames.insert_or_assign(function, HierarchyName{std::move(label), range, selection, method});
        }
    }

    void assignedName(AstExprFunction* function, AstExpr* target, const Location& range)
    {
        if (!target)
            return;
        const auto spelling = indexed.spelling(target->location);
        if (auto member = target->as<AstExprIndexName>())
            name(function, range, member->indexLocation, std::string(spelling), function->self != nullptr);
        else if (target->is<AstExprLocal>() || target->is<AstExprGlobal>())
            name(function, range, target->location, std::string(spelling));
        else if (auto index = target->as<AstExprIndexExpr>())
            if (auto key = index->index->as<AstExprConstantString>())
                if (auto exact = indexed.property(key->location, std::string_view(key->value.data, key->value.size)))
                    name(function, range, *exact, std::string(spelling));
    }

    bool visit(AstStatLocalFunction* node) override
    {
        if (!step())
            return false;
        if (node->name->name.value)
            name(node->func, node->location, node->name->location, node->name->name.value);
        return true;
    }

    bool visit(AstStatFunction* node) override
    {
        if (!step())
            return false;
        assignedName(node->func, node->name, node->location);
        return true;
    }

    bool visit(AstStatLocal* node) override
    {
        if (!step())
            return false;
        for (size_t i = 0; i < std::min(node->vars.size, node->values.size); ++i)
            if (auto function = node->values.data[i]->as<AstExprFunction>())
            {
                auto local = node->vars.data[i];
                if (local->name.value)
                    name(function, node->location, local->location, local->name.value);
            }
        return true;
    }

    bool visit(AstStatAssign* node) override
    {
        if (!step())
            return false;
        for (size_t i = 0; i < std::min(node->vars.size, node->values.size); ++i)
            if (auto function = node->values.data[i]->as<AstExprFunction>())
                assignedName(function, node->vars.data[i], Location(node->vars.data[i]->location.begin, function->location.end));
        return true;
    }

    bool visit(AstExprTable* node) override
    {
        if (!step())
            return false;
        for (const auto& item : node->items)
            if (auto function = item.value ? item.value->as<AstExprFunction>() : nullptr)
                if (auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr)
                {
                    std::string label(key->value.data, key->value.size);
                    if (auto exact = indexed.property(key->location, label))
                        name(function, Location(key->location.begin, function->location.end), *exact, std::move(label));
                }
        return true;
    }

    bool visit(AstExprFunction* node) override
    {
        if (!step())
            return false;
        auto identity = functionIdentity(expressionType(module, node));
        if (identity && (identity->module != source.name || identity->definition != node->location))
            identity.reset(); // an expected type isn't the actual function body identity
        if (identity)
        {
            HierarchyName authored{"<anonymous>", node->location, Location(node->location.begin, 8), node->self != nullptr};
            bool named = false;
            if (auto found = pendingNames.find(node); found != pendingNames.end())
            {
                authored = found->second;
                named = true;
            }
            const auto selection = indexed.exact(authored.selection);
            const auto range = structural.structure(authored.range);
            const bool validName = named || indexed.spelling(authored.selection) == "function";
            if (!selection || !range || !validName || authored.name.rfind(tua_domain_spike::prefix, 0) == 0)
                identity.reset();
            else
            {
                site();
                items.emplace(*identity, Json{
                    {"module", source.name}, {"name", authored.name},
                    {"kind", authored.method ? "method" : "function"},
                    {"range", *range}, {"selectionRange", span(*selection)}});
            }
        }
        callers.push_back(identity);
        if (node->body)
            node->body->visit(this);
        callers.pop_back();
        return false;
    }

    std::optional<Location> callLocation(AstExpr* function) const
    {
        if (auto member = function->as<AstExprIndexName>())
            return indexed.exact(member->indexLocation);
        if (auto member = function->as<AstExprIndexExpr>())
            if (auto key = member->index->as<AstExprConstantString>())
                if (auto exact = indexed.property(key->location, std::string_view(key->value.data, key->value.size)))
                    return indexed.exact(*exact);
        return indexed.exact(function->location);
    }

    bool visit(AstExprCall* call) override
    {
        if (!step())
            return false;
        if (callers.empty() || !callers.back())
            return true;
        // Use the actual overload selected by upstream when available.
        // Otherwise only one qualified unspecialized definition is an edge.
        std::set<FunctionIdentity> targets;
        if (auto selected = module.astOverloadResolvedTypes.find(call))
            targets = functionIdentities(*selected);
        if (targets.empty())
        {
            if (auto original = module.astOriginalCallTypes.find(call->func))
                targets = functionIdentities(*original);
            else
                targets = functionIdentities(expressionType(module, call->func));
        }
        if (targets.size() == 1)
            if (auto actual = callLocation(call->func))
            {
                site();
                calls.push_back({*targets.begin(), *callers.back(), *actual});
            }
        return true;
    }
};

struct HierarchyFacts
{
    std::map<FunctionIdentity, Json> items;
    std::vector<StaticCall> calls;
};

struct HierarchyCollector
{
    Frontend& frontend;
    const Json& request;
    const tua_domain_spike::ProjectionMapping& projection;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    std::map<ModuleName, HierarchyFacts> modules;
    size_t visits = 0, sites = 0;

    bool isAuthored(const ModuleName& name) const
    {
        return request.at("sources").contains(name) &&
            (!request.contains("sourceRoles") || request.at("sourceRoles").value(name, "authored") == "authored");
    }

    const HierarchyFacts* facts(const ModuleName& name)
    {
        if (cancellation->requested() || !isAuthored(name))
            return nullptr;
        if (auto found = modules.find(name); found != modules.end())
            return &found->second;
        auto module = frontend.moduleResolver.getModule(name);
        auto source = frontend.getSourceModule(name);
        if (!module || !source || !source->root)
            return nullptr;
        const auto text = request.at("sources").at(name).get<std::string>();
        auto mapped = projection.modules.find(name);
        const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
        DocumentSourceView view{text, mapping};
        HierarchyVisitor visitor{*module, *source, view, *view.index, cancellation, visits, sites};
        source->root->visit(&visitor);
        return &modules.emplace(name, HierarchyFacts{std::move(visitor.items), std::move(visitor.calls)}).first->second;
    }

    const Json* item(const FunctionIdentity& identity)
    {
        const auto found = facts(identity.module);
        if (!found)
            return nullptr;
        auto item = found->items.find(identity);
        return item != found->items.end() ? &item->second : nullptr;
    }
};

inline Json callHierarchyDetails(Frontend& frontend, const Module& module, const SourceModule& source,
    const ModuleName& entry, Position position, const std::string& operation,
    const tua_domain_spike::ProjectionMapping& projection, const std::shared_ptr<FrontendCancellationToken>& cancellation,
    const Json& request)
{
    const auto functions = selectedFunctions(module, source, position);
    HierarchyCollector collector{frontend, request, projection, cancellation};
    if (operation == "call-hierarchy-prepare")
    {
        Json items = Json::array();
        for (const auto& function : functions)
            if (auto item = collector.item(function))
                items.push_back(*item);
        return {{"kind", operation}, {"items", std::move(items)}};
    }
    const auto unqualified = [&](const std::string& reason) {
        return Json{{"kind", operation}, {"selected", nullptr}, {"calls", Json::array()}, {"omission", reason}};
    };
    if (functions.size() != 1 || functions.begin()->module != entry)
        return unqualified("Call hierarchy item has no current authored function identity");
    const auto& function = *functions.begin();
    const auto selected = collector.item(function);
    if (!selected)
        return unqualified("Call hierarchy item has no current authored function identity");
    std::map<FunctionIdentity, std::set<std::pair<Position, Position>>> grouped;
    if (operation == "call-hierarchy-incoming")
    {
        const auto closure = reverseReferenceClosure(function.module, request);
        if (!closure)
            return unqualified("Call hierarchy reverse dependency closure exceeds editor bound");
        for (const auto& candidate : *closure)
        {
            if (!collector.isAuthored(candidate))
                continue;
            const auto checkedSource = frontend.getSourceModule(candidate);
            const auto facts = collector.facts(candidate);
            if (!checkedSource || !checkedSource->parseErrors.empty() || !facts)
                return unqualified("Dependent module has no complete checked call tree");
            for (const auto& call : facts->calls)
                if (call.target == function)
                    grouped[call.caller].emplace(call.site.begin, call.site.end);
        }
    }
    else
    {
        const auto facts = collector.facts(entry);
        if (!facts || !source.parseErrors.empty())
            return unqualified("Function has no complete checked call tree");
        for (const auto& call : facts->calls)
            if (call.caller == function && collector.isAuthored(call.target.module))
                grouped[call.target].emplace(call.site.begin, call.site.end);
    }
    Json result = Json::array();
    size_t ranges = 0;
    for (const auto& [identity, sites] : grouped)
    {
        if (cancellation->requested())
            return unqualified("Request cancelled");
        auto item = collector.item(identity);
        if (!item)
            continue; // host/interface/generated functions aren't authored hierarchy items
        Json fromRanges = Json::array();
        for (const auto& [begin, end] : sites)
        {
            if (++ranges > maxEditorLocations)
                return unqualified("Call hierarchy has more than 512 qualified call sites");
            fromRanges.push_back(span(Location(begin, end)));
        }
        result.push_back({{"item", *item}, {"fromRanges", std::move(fromRanges)}});
    }
    return {{"kind", operation}, {"selected", *selected}, {"calls", std::move(result)}};
}
} // namespace tua_editor
