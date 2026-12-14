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

// FunctionDefinition is type metadata, not necessarily a runtime value
// identity: `local other: typeof(original) = function() ... end` retains
// original's *type* definition. Qualify static value origins from the actual
// immutable lexical binding or checked property declaration AST.
using FunctionOriginLocation = std::pair<Position, Position>;
using FunctionPropertyOrigin = std::tuple<ModuleName, Position, Position>;

inline FunctionOriginLocation originLocation(const Location& location)
{
    return {location.begin, location.end};
}
inline FunctionPropertyOrigin propertyOriginKey(const PropertyOrigin& origin)
{
    return {origin.module, origin.declaration.begin, origin.declaration.end};
}

struct FunctionValueIndex : AstVisitor
{
    const Module& module;
    const SourceModule& source;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    size_t& visits;
    std::map<const AstLocal*, AstExpr*> locals;
    std::set<const AstLocal*> mutatedLocals;
    std::map<std::string, AstExpr*> globals;
    std::map<std::string, size_t> globalWrites;
    std::map<FunctionOriginLocation, AstExpr*> members;
    std::set<FunctionPropertyOrigin> mutatedProperties;

    FunctionValueIndex(const Module& module, const SourceModule& source,
        const std::shared_ptr<FrontendCancellationToken>& cancellation, size_t& visits)
        : module(module), source(source), cancellation(cancellation), visits(visits)
    {
    }
    bool step()
    {
        if (++visits > 1000000)
            throw std::runtime_error("Static function origin AST visit bound exceeded");
        return !cancellation->requested();
    }
    bool visit(AstNode*) override { return step(); }
    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }

    bool visit(AstStatLocal* node) override
    {
        for (size_t i = 0; i < std::min(node->vars.size, node->values.size); ++i)
            locals.emplace(node->vars.data[i], node->values.data[i]);
        return step();
    }
    bool visit(AstStatLocalFunction* node) override
    {
        locals.emplace(node->name, node->func);
        return step();
    }
    bool visit(AstExprTable* node) override
    {
        for (const auto& item : node->items)
            if (auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr)
                members.emplace(originLocation(key->location), item.value);
        return step();
    }

    void propertyWrite(AstExpr* receiver, const Name& name, const Location& selection,
        const Location& whole, AstExpr* value)
    {
        if (value)
        {
            members.emplace(originLocation(selection), value);
            members.emplace(originLocation(whole), value);
        }
        if (auto type = module.astTypes.find(receiver))
        {
            const auto origins = propertyOrigins(*type, name);
            for (const auto& origin : origins.locations)
                if (origin.module != source.name || (origin.declaration != selection && origin.declaration != whole))
                    mutatedProperties.insert(propertyOriginKey(origin));
        }
    }

    void write(AstExpr* target, AstExpr* value)
    {
        if (auto local = target->as<AstExprLocal>())
            mutatedLocals.insert(local->local);
        else if (auto global = target->as<AstExprGlobal>(); global && global->name.value)
        {
            ++globalWrites[global->name.value];
            if (value)
                globals.emplace(global->name.value, value);
        }
        else if (auto member = target->as<AstExprIndexName>(); member && member->index.value)
            propertyWrite(member->expr, member->index.value, member->indexLocation, member->location, value);
        else if (auto member = target->as<AstExprIndexExpr>())
        {
            if (auto literal = member->index->as<AstExprConstantString>())
                propertyWrite(member->expr, Name(literal->value.data, literal->value.size),
                    literal->location, member->location, value);
            else if (auto type = module.astTypes.find(member->expr))
            {
                // A computed write may update any member of this actual
                // checked table. Do not certify a static function origin.
                if (const auto table = get<TableType>(follow(*type)))
                    for (const auto& [name, _] : table->props)
                        for (const auto& origin : propertyOrigins(*type, name).locations)
                            mutatedProperties.insert(propertyOriginKey(origin));
            }
        }
    }

    bool visit(AstStatAssign* node) override
    {
        for (size_t i = 0; i < node->vars.size; ++i)
            write(node->vars.data[i], i < node->values.size ? node->values.data[i] : nullptr);
        return step();
    }
    bool visit(AstStatCompoundAssign* node) override
    {
        write(node->var, nullptr);
        return step();
    }
    bool visit(AstStatFunction* node) override
    {
        write(node->name, node->func);
        return step();
    }
};

struct FunctionValueProvenance
{
    Frontend& frontend;
    const Json& request;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    std::map<ModuleName, std::unique_ptr<FunctionValueIndex>> indices;
    std::map<std::pair<ModuleName, const AstExpr*>, std::optional<FunctionIdentity>> expressionOrigins;
    size_t visits = 0;

    bool authored(const ModuleName& name) const
    {
        return request.at("sources").contains(name) &&
            (!request.contains("sourceRoles") || request.at("sourceRoles").value(name, "authored") == "authored");
    }

    FunctionValueIndex* index(const ModuleName& name)
    {
        if (cancellation->requested() || !authored(name))
            return nullptr;
        if (auto found = indices.find(name); found != indices.end())
            return found->second.get();
        auto module = frontend.moduleResolver.getModule(name);
        auto source = frontend.getSourceModule(name);
        if (!module || !source || !source->root)
            return nullptr;
        auto result = std::make_unique<FunctionValueIndex>(*module, *source, cancellation, visits);
        source->root->visit(result.get());
        return indices.emplace(name, std::move(result)).first->second.get();
    }

    std::optional<FunctionIdentity> local(const ModuleName& module, const AstLocal* local, size_t depth = 0)
    {
        const auto facts = index(module);
        if (!facts || !local || facts->mutatedLocals.count(local) || depth > 64)
            return std::nullopt;
        auto origin = facts->locals.find(local);
        // A parameter is not a statically known function value, even when
        // its annotation/context happens to name a concrete function type.
        return origin == facts->locals.end() ? std::nullopt : expression(module, origin->second, depth + 1);
    }

    using ValueOrigin = std::pair<ModuleName, const AstExpr*>;

    std::optional<ValueOrigin> propertyValueOrigin(const ModuleName& module, TypeId receiver,
        const Name& name, size_t depth)
    {
        const auto facts = index(module);
        if (!facts || depth > 64)
            return std::nullopt;
        const auto origins = propertyOrigins(receiver, name);
        if (origins.unresolved || origins.locations.size() != 1)
            return std::nullopt;
        const auto& origin = origins.locations.front();
        const auto owner = index(origin.module);
        const auto key = propertyOriginKey(origin);
        if (!owner || owner->mutatedProperties.count(key) || facts->mutatedProperties.count(key))
            return std::nullopt;
        const auto value = owner->members.find(originLocation(origin.declaration));
        // A property declared only in type syntax supplies a function
        // shape, not evidence of the actual authored member value.
        return value == owner->members.end() ? std::nullopt :
            std::optional<ValueOrigin>(ValueOrigin{origin.module, value->second});
    }

    // A known immutable literal receiver may have its own actual field
    // value even when its type copied another record's property metadata.
    // Follow only exact lexical/property declaration origins; never execute
    // a call or infer a dynamic table shape.
    std::pair<bool, std::optional<ValueOrigin>> literalMember(const ModuleName& module,
        const AstExpr* receiver, const Name& name, size_t depth)
    {
        if (!receiver || depth > 64)
            return {true, std::nullopt};
        const auto facts = index(module);
        if (!facts)
            return {true, std::nullopt};
        if (auto local = receiver->as<AstExprLocal>())
        {
            if (facts->mutatedLocals.count(local->local))
                return {true, std::nullopt};
            auto origin = facts->locals.find(local->local);
            if (origin != facts->locals.end())
                return literalMember(module, origin->second, name, depth + 1);
        }
        if (auto group = receiver->as<AstExprGroup>())
            return literalMember(module, group->expr, name, depth + 1);
        if (auto cast = receiver->as<AstExprTypeAssertion>())
            return literalMember(module, cast->expr, name, depth + 1);
        // The receiver itself can be an imported/nested property whose
        // declaration points to the actual table value, not its annotation.
        if (auto member = receiver->as<AstExprIndexName>(); member && member->index.value)
            if (auto origin = memberOrigin(module, member->expr, member->index.value, depth + 1))
                return literalMember(origin->first, origin->second, name, depth + 1);
        if (auto member = receiver->as<AstExprIndexExpr>())
            if (auto key = member->index->as<AstExprConstantString>())
                if (auto origin = memberOrigin(module, member->expr, Name(key->value.data, key->value.size), depth + 1))
                    return literalMember(origin->first, origin->second, name, depth + 1);
        if (auto table = receiver->as<AstExprTable>())
        {
            const AstExpr* value = nullptr;
            bool computed = false;
            for (const auto& item : table->items)
                if (item.key)
                {
                    if (auto key = item.key->as<AstExprConstantString>())
                    {
                        if (name == std::string(key->value.data, key->value.size))
                        {
                            if (value)
                                return {true, std::nullopt};
                            value = item.value;
                        }
                    }
                    else
                        computed = true;
                }
            if (computed)
                return {true, std::nullopt};
            if (value)
                return {true, ValueOrigin{module, value}};
            // Named methods may be defined later by an actual source
            // property assignment; use that checked declaration origin.
        }
        return {false, std::nullopt};
    }

    std::optional<ValueOrigin> memberOrigin(const ModuleName& module, const AstExpr* receiver,
        const Name& name, size_t depth = 0)
    {
        const auto facts = index(module);
        if (!facts || depth > 64)
            return std::nullopt;
        auto receiverType = facts->module.astTypes.find(receiver);
        if (!receiverType)
            return std::nullopt;
        const auto origins = propertyOrigins(*receiverType, name);
        for (const auto& origin : origins.locations)
        {
            const auto owner = index(origin.module);
            const auto key = propertyOriginKey(origin);
            if (facts->mutatedProperties.count(key) || (owner && owner->mutatedProperties.count(key)))
                return std::nullopt;
        }
        if (auto literal = literalMember(module, receiver, name, depth + 1); literal.first)
            return literal.second;
        return propertyValueOrigin(module, *receiverType, name, depth + 1);
    }

    std::optional<FunctionIdentity> property(const ModuleName& module, const AstExpr* receiver,
        const Name& name, size_t depth)
    {
        if (auto origin = memberOrigin(module, receiver, name, depth + 1))
            return expression(origin->first, origin->second, depth + 1);
        return std::nullopt;
    }

    std::optional<FunctionIdentity> expression(const ModuleName& name, const AstExpr* expr, size_t depth = 0)
    {
        if (!expr || depth > 64 || cancellation->requested())
            return std::nullopt;
        const auto key = std::make_pair(name, expr);
        if (auto found = expressionOrigins.find(key); found != expressionOrigins.end())
            return found->second;
        if (expressionOrigins.size() >= 131072)
            throw std::runtime_error("Static function origin cache exceeds bound");
        // In-progress sentinel makes a cyclic alias unqualified rather than
        // recursively borrowing another expression's type identity.
        auto inserted = expressionOrigins.emplace(key, std::nullopt).first;
        inserted->second = computeExpression(name, expr, depth);
        return inserted->second;
    }

    std::optional<FunctionIdentity> computeExpression(const ModuleName& name, const AstExpr* expr, size_t depth)
    {
        if (!expr || depth > 64)
            return std::nullopt;
        const auto facts = index(name);
        if (!facts)
            return std::nullopt;
        if (expr->is<AstExprFunction>())
        {
            const auto identity = functionIdentity(expressionType(facts->module, expr));
            return identity && identity->module == name && identity->definition == expr->location ? identity : std::nullopt;
        }
        if (auto value = expr->as<AstExprLocal>())
            return local(name, value->local, depth + 1);
        if (auto group = expr->as<AstExprGroup>())
            return expression(name, group->expr, depth + 1);
        if (auto cast = expr->as<AstExprTypeAssertion>())
            return expression(name, cast->expr, depth + 1);
        if (auto value = expr->as<AstExprGlobal>(); value && value->name.value)
        {
            const auto writes = facts->globalWrites.find(value->name.value);
            if (writes != facts->globalWrites.end())
            {
                const auto origin = facts->globals.find(value->name.value);
                return writes->second == 1 && origin != facts->globals.end() ?
                    expression(name, origin->second, depth + 1) : std::nullopt;
            }

            // The retained module scope owns checked globals that a
            // qualified runtime require makes available to this source.
            const auto scope = facts->module.getModuleScope();
            const auto binding = scope->bindings.find(Symbol(value->name));
            if (binding == scope->bindings.end())
                return std::nullopt;
            const auto identity = functionIdentity(expressionType(facts->module, expr));
            if (!identity || identity->module == name || !(functionIdentity(binding->second.typeId) == identity))
                return std::nullopt;
            const auto provider = index(identity->module);
            if (!provider)
                return std::nullopt;
            const auto providerWrites = provider->globalWrites.find(value->name.value);
            const auto providerOrigin = provider->globals.find(value->name.value);
            if (providerWrites == provider->globalWrites.end() || providerWrites->second != 1 ||
                providerOrigin == provider->globals.end())
                return std::nullopt;
            const auto actual = expression(identity->module, providerOrigin->second, depth + 1);
            return actual == identity ? actual : std::nullopt;
        }
        if (auto member = expr->as<AstExprIndexName>(); member && member->index.value)
            return property(name, member->expr, member->index.value, depth + 1);
        if (auto member = expr->as<AstExprIndexExpr>())
            if (auto literal = member->index->as<AstExprConstantString>())
                return property(name, member->expr, Name(literal->value.data, literal->value.size), depth + 1);
        return std::nullopt;
    }
};

inline std::set<FunctionIdentity> selectedFunctions(const Module& module, const SourceModule& source, Position position,
    FunctionValueProvenance& provenance)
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
    std::optional<FunctionIdentity> identity;
    if (auto local = selected.getLocal())
        identity = provenance.local(source.name, local);
    else if (auto expression = selected.getExpr())
        identity = provenance.expression(source.name, expression);
    return identity ? std::set<FunctionIdentity>{*identity} : std::set<FunctionIdentity>{};
}

inline std::set<ModuleName> callHierarchyCheckTargets(Frontend& frontend, const Module& module, const SourceModule& source,
    Position position, const Json& request, const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    FunctionValueProvenance provenance{frontend, request, cancellation};
    std::set<ModuleName> targets;
    for (const auto& function : selectedFunctions(module, source, position, provenance))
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
    FunctionValueProvenance& provenance;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    size_t& totalVisits;
    size_t& totalSites;
    bool collectCalls;
    std::map<const AstExprFunction*, HierarchyName> pendingNames;
    std::map<FunctionIdentity, Json> items;
    std::vector<std::optional<FunctionIdentity>> callers;
    std::vector<StaticCall> calls;

    HierarchyVisitor(const Module& module, const SourceModule& source, const DocumentSourceView& structural,
        const IndexedEditorSource& indexed, FunctionValueProvenance& provenance,
        const std::shared_ptr<FrontendCancellationToken>& cancellation, size_t& totalVisits, size_t& totalSites, bool collectCalls)
        : module(module), source(source), structural(structural), indexed(indexed), provenance(provenance), cancellation(cancellation),
          totalVisits(totalVisits), totalSites(totalSites), collectCalls(collectCalls)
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
        if (!collectCalls || callers.empty() || !callers.back())
            return true;
        // Actual checked function body identity must be qualified by the
        // value's authored binding/property declaration, not a copied type
        // annotation's FunctionDefinition metadata.
        if (auto target = provenance.expression(source.name, call->func))
            if (auto actual = callLocation(call->func))
            {
                site();
                calls.push_back({*target, *callers.back(), *actual});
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
    FunctionValueProvenance provenance;
    bool collectCalls;

    HierarchyCollector(Frontend& frontend, const Json& request, const tua_domain_spike::ProjectionMapping& projection,
        const std::shared_ptr<FrontendCancellationToken>& cancellation, bool collectCalls = true)
        : frontend(frontend), request(request), projection(projection), cancellation(cancellation),
          provenance{frontend, request, cancellation}, collectCalls(collectCalls)
    {
    }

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
        HierarchyVisitor visitor{*module, *source, view, *view.index, provenance, cancellation, visits, sites, collectCalls};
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
    HierarchyCollector collector{frontend, request, projection, cancellation, operation != "call-hierarchy-prepare"};
    const auto functions = selectedFunctions(module, source, position, collector.provenance);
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
