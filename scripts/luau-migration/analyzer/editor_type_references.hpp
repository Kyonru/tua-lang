#pragma once

// Cross-module type alias reference identity over checked upstream scopes.
// Resolve only the explicit reverse require closure for a requested alias;
// no project-wide recurrent analysis or spelling-based references.
#include "editor_references.hpp"

namespace tua_editor
{
struct TypeAliasIdentity
{
    ModuleName module;
    std::string name;
    Location declaration;
    Location selection;
    bool exactSelection = true;
};

inline std::optional<TypeAliasIdentity> resolvedAlias(Frontend& frontend, const Module& module,
    const ModuleName& entry, const AstTypeReference& reference)
{
    auto scope = findScopeAtPosition(module, reference.nameLocation.begin);
    if (!scope)
        return std::nullopt;
    if (reference.prefix)
    {
        auto owner = importedModule(*scope, reference.prefix->value);
        auto dependency = owner ? frontend.moduleResolver.getModule(*owner) : nullptr;
        if (!dependency)
            return std::nullopt;
        auto binding = dependency->exportedTypeBindings.find(reference.name.value);
        if (binding != dependency->exportedTypeBindings.end() && binding->second.definitionLocation)
            return TypeAliasIdentity{*owner, reference.name.value, *binding->second.definitionLocation, reference.nameLocation};
    }
    else
    {
        // Scope alias-location maps intentionally omit generic parameters.
        // A resolved generic identity shadows an outer same-name alias.
        if (checkedGenericUse(module, reference))
            return std::nullopt;
        if (aliasNameLocation(*scope, reference.name.value))
            if (auto location = aliasLocation(*scope, reference.name.value))
                return TypeAliasIdentity{entry, reference.name.value, *location, reference.nameLocation};
    }
    return std::nullopt;
}

inline std::optional<TypeAliasIdentity> resolvedEcsAlias(Frontend& frontend, const Module& module,
    const ModuleName& entry, const AstExprConstantString& label)
{
    const auto scope = findScopeAtPosition(module, label.location.begin);
    if (!scope)
        return std::nullopt;
    const auto spelling = std::string_view(label.value.data, label.value.size);
    const auto name = tua_ecs_spike::schemaTypeName(spelling);
    const auto target = ecsAliasTarget(frontend, *scope, entry, name);
    if (!target || name.alias.empty())
        return std::nullopt;
    auto selection = tua_ecs_spike::schemaLabelContent(label);
    if (selection)
        selection->begin.column = selection->end.column - name.alias.size();
    return TypeAliasIdentity{target->module, name.alias, target->declaration,
        selection.value_or(label.location), selection.has_value()};
}

inline std::optional<TypeAliasIdentity> selectedAlias(Frontend& frontend, const Module& module,
    const SourceModule& source, const ModuleName& entry, Position position)
{
    auto chain = findAstAncestryOfPosition(source, position, true);
    if (const auto label = ecsSchemaLabel(module, chain))
        if (auto identity = resolvedEcsAlias(frontend, module, entry, *label); identity && identity->selection.contains(position))
            return identity;
    for (auto it = chain.rbegin(); it != chain.rend(); ++it)
    {
        if (auto reference = (*it)->as<AstTypeReference>(); reference && reference->nameLocation.contains(position))
            return resolvedAlias(frontend, module, entry, *reference);
        if (auto declaration = (*it)->as<AstStatTypeAlias>(); declaration && declaration->nameLocation.contains(position))
            return TypeAliasIdentity{entry, declaration->name.value, declaration->location, declaration->nameLocation};
    }
    return std::nullopt;
}

inline bool sameAlias(const TypeAliasIdentity& a, const TypeAliasIdentity& b)
{
    return a.module == b.module && a.name == b.name && a.declaration == b.declaration;
}

struct AliasDeclaration : AstVisitor
{
    const TypeAliasIdentity& alias;
    AstStatTypeAlias* found = nullptr;
    size_t visited = 0;

    explicit AliasDeclaration(const TypeAliasIdentity& alias)
        : alias(alias)
    {
    }

    bool visit(AstNode*) override
    {
        if (++visited > 500000)
            throw std::runtime_error("Editor type declaration search exceeds bound");
        return !found;
    }

    bool visit(AstType*) override { return false; }

    bool visit(AstStatTypeAlias* declaration) override
    {
        if (declaration->name.value == alias.name && declaration->location == alias.declaration)
            found = declaration;
        return false;
    }
};

inline AstStatTypeAlias* authoredAliasDeclaration(Frontend& frontend, const TypeAliasIdentity& identity)
{
    const SourceModule* source = frontend.getSourceModule(identity.module);
    if (!source || !source->root)
        return nullptr;
    AliasDeclaration find{identity};
    source->root->visit(&find);
    return find.found;
}

inline std::optional<Json> forwardedTypeDefinition(Frontend& frontend, const Module& module, const SourceModule& source,
    const ModuleName& entry, Position position, const tua_domain_spike::ProjectionMapping& projection,
    const std::shared_ptr<FrontendCancellationToken>& cancellation, const Json& request)
{
    auto alias = selectedAlias(frontend, module, source, entry, position);
    if (!alias)
        return std::nullopt;

    constexpr size_t maxForwardingAliases = 512;
    std::set<std::pair<ModuleName, Position>> visited;
    while (visited.size() < maxForwardingAliases && !cancellation->requested())
    {
        if (!visited.emplace(alias->module, alias->declaration.begin).second)
            return std::nullopt;

        const auto owner = frontend.moduleResolver.getModule(alias->module);
        const auto declaration = authoredAliasDeclaration(frontend, *alias);
        if (!owner || !declaration)
            return std::nullopt;

        // Follow only transparent aliases through the checked scopes. A type
        // expression or a generic specialization owns its declaration.
        const auto reference = declaration->type->as<AstTypeReference>();
        std::optional<TypeAliasIdentity> next;
        if (reference && !reference->hasParameterList && !declaration->generics.size && !declaration->genericPacks.size)
        {
            const auto checked = owner->astResolvedTypes.find(reference);
            if (!checked || get<ErrorType>(follow(*checked)))
                return std::nullopt;
            next = resolvedAlias(frontend, *owner, alias->module, *reference);
        }

        if (!next)
        {
            if (visited.size() == 1)
                return std::nullopt;
            LocationCollector locations{projection, request.at("sources")};
            locations.add(alias->module, declaration->nameLocation);
            if (locations.locations.empty())
                return std::nullopt;
            return std::move(locations).finish("type-definition");
        }
        alias = std::move(next);
    }
    return std::nullopt;
}

constexpr size_t maxReferenceModules = 256;

inline std::optional<std::set<ModuleName>> reverseReferenceClosure(const ModuleName& owner, const Json& request)
{
    std::set<ModuleName> modules{owner};
    std::map<ModuleName, std::vector<ModuleName>> reverse;
    for (const auto& edge : request.at("edges"))
        reverse[edge.at("to").get<ModuleName>()].push_back(edge.at("from").get<ModuleName>());
    std::vector<ModuleName> pending{owner};
    for (size_t cursor = 0; cursor < pending.size(); ++cursor)
    {
        auto dependents = reverse.find(pending[cursor]);
        if (dependents == reverse.end())
            continue;
        for (const auto& dependent : dependents->second)
        {
            if (modules.insert(dependent).second)
            {
                if (modules.size() > maxReferenceModules)
                    return std::nullopt;
                pending.push_back(dependent);
            }
        }
    }
    return modules;
}

inline std::optional<std::set<ModuleName>> aliasReferenceModules(Frontend& frontend, const TypeAliasIdentity& identity, const Json& request)
{
    auto declaration = authoredAliasDeclaration(frontend, identity);
    if (!declaration)
        return std::nullopt;
    if (!declaration->exported)
        return std::set<ModuleName>{identity.module};
    return reverseReferenceClosure(identity.module, request);
}

// Adapter uses this before its usual post-check native metadata restoration,
// and checks this exact set using the same Frontend/options/cancellation/
// customModuleCheck metrics. No check is required for lexical locals.
inline std::set<ModuleName> typeReferenceCheckTargets(Frontend& frontend, const Module& module, const SourceModule& source,
    const ModuleName& entry, Position position, const Json& request)
{
    auto alias = selectedAlias(frontend, module, source, entry, position);
    if (!alias)
        return {};
    return aliasReferenceModules(frontend, *alias, request).value_or(std::set<ModuleName>{});
}

struct GenericOccurrences : AstVisitor
{
    const Module& module;
    const ModuleName& entry;
    const GenericBinding& binding;
    LocationCollector& collector;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    std::string_view replacement;
    size_t visited = 0;
    bool conflict = false;
    bool unresolved = false;

    GenericOccurrences(const Module& module, const ModuleName& entry, const GenericBinding& binding,
        LocationCollector& collector, const std::shared_ptr<FrontendCancellationToken>& cancellation, std::string_view replacement = {})
        : module(module), entry(entry), binding(binding), collector(collector), cancellation(cancellation), replacement(replacement)
    {
    }

    bool visit(AstNode* node) override
    {
        if (++visited > 500000)
            throw std::runtime_error("Editor generic occurrence AST visit bound exceeded");
        if (!replacement.empty())
        {
            const auto declarations = genericDeclarations(*node);
            for (auto parameter : declarations.types)
                conflict |= parameter->name.value && replacement == parameter->name.value;
            for (auto parameter : declarations.packs)
                conflict |= parameter->name.value && replacement == parameter->name.value;
            if (auto alias = node->as<AstStatTypeAlias>(); alias && alias->name.value)
                conflict |= replacement == alias->name.value;
        }
        return !conflict && !cancellation->requested();
    }

    bool visit(AstType* node) override { return visit(static_cast<AstNode*>(node)); }
    bool visit(AstTypePack* node) override { return visit(static_cast<AstNode*>(node)); }

    bool visit(AstTypeReference* node) override
    {
        if (!node->prefix && node->name.value)
            check(*node, node->name.value);
        return visit(static_cast<AstNode*>(node));
    }

    bool visit(AstTypePackGeneric* node) override
    {
        if (node->genericName.value)
            check(*node, node->genericName.value);
        return visit(static_cast<AstNode*>(node));
    }

    void check(const AstNode& node, std::string_view name)
    {
        conflict |= !replacement.empty() && replacement == name;
        if (name != binding.name)
            return;
        if (const auto use = checkedGenericUse(module, node))
        {
            if (use->identity == binding.identity && !generatedSpan(collector.projection, entry, use->selection))
                collector.add(entry, use->selection);
        }
        else if (node.is<AstTypePackGeneric>() == std::holds_alternative<TypePackId>(binding.identity))
        {
            // A different checked type is a separate symbol. An absent
            // result can conceal a real reference in an incomplete scope.
            if (auto type = node.as<AstTypeReference>())
                unresolved |= module.astResolvedTypes.find(type) == nullptr;
            else if (auto pack = node.as<AstTypePackGeneric>())
                unresolved |= module.astResolvedTypePacks.find(pack) == nullptr;
        }
    }
};

inline std::optional<Json> genericReferenceDetails(const Module& module, const SourceModule& source, const ModuleName& entry,
    Position position, const std::string& operation, const tua_domain_spike::ProjectionMapping& projection,
    const std::shared_ptr<FrontendCancellationToken>& cancellation, const Json& request, const Json& query)
{
    const auto binding = selectedGenericBinding(module, source, position);
    if (!binding)
        return std::nullopt;
    const auto unqualified = [&](const std::string& reason) {
        if (operation == "references")
            return Json{{"kind", operation}, {"locations", Json::array()}, {"omittedTargets", Json::array({{{"reason", reason}}})}};
        if (operation == "prepare-rename")
            return Json{{"kind", operation}, {"target", nullptr}, {"omission", reason}};
        return Json{{"kind", operation}, {"edits", Json::array()}, {"omission", reason}};
    };
    if (!source.parseErrors.empty())
        return unqualified("Generic references and rename require valid source syntax");
    if (generatedSpan(projection, entry, binding->declaration) || generatedSpan(projection, entry, binding->selection))
        return unqualified("Generic binding has no exact authored range");
    LocationCollector collector{projection, request.at("sources")};
    if (operation == "prepare-rename")
    {
        collector.add(entry, binding->selection);
        if (collector.locations.size() != 1)
            return unqualified("Generic type selection has no exact authored range");
        return Json{{"kind", operation}, {"target", collector.locations.at(0)}, {"placeholder", binding->name}};
    }
    const bool rename = operation == "rename";
    const auto replacement = rename ? query.at("newName").get<std::string>() : std::string{};
    if (rename && !validRenameIdentifier(replacement))
        return unqualified("Invalid Luau replacement identifier");
    if (rename && replacement == binding->name)
        return Json{{"kind", operation}, {"edits", Json::array()}, {"oldName", binding->name}};
    if (rename || query.value("includeDeclaration", false))
        collector.add(entry, binding->declaration);
    GenericOccurrences occurrences{module, entry, *binding, collector, cancellation, replacement};
    binding->owner->visit(&occurrences);
    if (cancellation->requested())
        return unqualified("Request cancelled");
    if (occurrences.unresolved)
        return unqualified("A same-name generic occurrence has unresolved upstream identity");
    if (!rename)
        return std::move(collector).finish(operation);
    if (occurrences.conflict)
        return unqualified("Replacement type name already occurs in the affected scope");
    if (!collector.omissions.empty())
        return unqualified("At least one generic occurrence has no exact authored replacement range");
    Json edits = Json::array();
    for (const auto& location : collector.locations)
        edits.push_back({{"location", location}, {"newText", replacement}});
    return Json{{"kind", operation}, {"edits", std::move(edits)}, {"oldName", binding->name}};
}

struct AliasOccurrences : AstVisitor
{
    Frontend& frontend;
    const Module& module;
    const ModuleName& entry;
    const TypeAliasIdentity& identity;
    LocationCollector& collector;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    size_t visited = 0;
    bool unqualified = false;
    bool inexactSchemaLiteral = false;

    AliasOccurrences(Frontend& frontend, const Module& module, const ModuleName& entry, const TypeAliasIdentity& identity,
        LocationCollector& collector, const std::shared_ptr<FrontendCancellationToken>& cancellation)
        : frontend(frontend), module(module), entry(entry), identity(identity), collector(collector), cancellation(cancellation)
    {
    }

    bool visit(AstNode*) override
    {
        if (++visited > 500000)
            throw std::runtime_error("Editor type reference AST visit bound exceeded");
        return !cancellation->requested();
    }

    bool visit(AstType* type) override { return visit(static_cast<AstNode*>(type)); }
    bool visit(AstTypePack* pack) override { return visit(static_cast<AstNode*>(pack)); }

    bool visit(AstExprCall* call) override
    {
        if (!visit(static_cast<AstNode*>(call)))
            return false;
        const auto schema = tua_ecs_spike::checkedSchema(module, *call);
        if (!schema)
            return true;
        for (const auto& field : schema->items)
        {
            const auto label = field.value->as<AstExprConstantString>();
            if (!label || !field.key || !field.key->is<AstExprConstantString>())
                continue;
            const auto spelling = std::string_view(label->value.data, label->value.size);
            const auto separator = spelling.find('.');
            const auto alias = separator == std::string_view::npos ? spelling : spelling.substr(separator + 1);
            if (alias != identity.name)
                continue;
            if (auto candidate = resolvedEcsAlias(frontend, module, entry, *label); candidate && sameAlias(*candidate, identity))
            {
                inexactSchemaLiteral |= !candidate->exactSelection;
                collector.add(entry, candidate->selection);
            }
        }
        return true;
    }

    bool visit(AstTypeReference* reference) override
    {
        if (reference->name.value == identity.name)
        {
            auto candidate = resolvedAlias(frontend, module, entry, *reference);
            if (generatedSpan(collector.projection, entry, reference->nameLocation))
                return visit(static_cast<AstNode*>(reference));
            if (candidate && sameAlias(*candidate, identity))
                collector.add(entry, reference->nameLocation);
            else if (!candidate)
            {
                // An actual generic parameter belongs to another upstream
                // identity. An otherwise unresolved same-name type use
                // could denote this alias; do not silently omit it.
                if (!checkedGenericUse(module, *reference))
                    unqualified = true;
            }
        }
        return visit(static_cast<AstNode*>(reference));
    }
};

struct AliasRenameConflict : AstVisitor
{
    const std::string& replacement;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    bool conflict = false;
    size_t visited = 0;

    AliasRenameConflict(const std::string& replacement, const std::shared_ptr<FrontendCancellationToken>& cancellation)
        : replacement(replacement), cancellation(cancellation)
    {
    }

    bool visit(AstNode*) override
    {
        if (++visited > 500000)
            throw std::runtime_error("Editor type rename AST visit bound exceeded");
        return !conflict && !cancellation->requested();
    }

    bool visit(AstType* type) override { return visit(static_cast<AstNode*>(type)); }
    bool visit(AstTypePack* pack) override { return visit(static_cast<AstNode*>(pack)); }
    bool visit(AstStatTypeAlias* value) override
    {
        conflict |= replacement == value->name.value;
        return visit(static_cast<AstNode*>(value));
    }
    bool visit(AstTypeReference* value) override
    {
        conflict |= replacement == value->name.value;
        return visit(static_cast<AstNode*>(value));
    }
    bool visit(AstGenericType* value) override
    {
        conflict |= replacement == value->name.value;
        return visit(static_cast<AstNode*>(value));
    }
    bool visit(AstGenericTypePack* value) override
    {
        conflict |= replacement == value->name.value;
        return visit(static_cast<AstNode*>(value));
    }
};

inline std::optional<Json> typeReferenceDetails(Frontend& frontend, const Module& module, const SourceModule& source,
    const ModuleName& entry, Position position, const std::string& operation,
    const tua_domain_spike::ProjectionMapping& projection, const std::shared_ptr<FrontendCancellationToken>& cancellation,
    const Json& request, const Json& query)
{
    const auto identity = selectedAlias(frontend, module, source, entry, position);
    if (!identity)
        return std::nullopt;
    const auto unqualified = [&](const std::string& reason) {
        if (operation == "references")
            return Json{{"kind", operation}, {"locations", Json::array()}, {"omittedTargets", Json::array({{{"reason", reason}}})}};
        if (operation == "prepare-rename")
            return Json{{"kind", operation}, {"target", nullptr}, {"omission", reason}};
        return Json{{"kind", operation}, {"edits", Json::array()}, {"omission", reason}};
    };
    auto declaration = authoredAliasDeclaration(frontend, *identity);
    if (!declaration)
        return unqualified("Upstream type alias declaration identity is unavailable");
    const Json roles = request.value("sourceRoles", Json::object());
    const bool rename = operation == "rename";
    const bool prepare = operation == "prepare-rename";
    if ((rename || prepare) && roles.value(identity->module, "authored") != "authored")
        return unqualified("Generated type interface has no exact authored rename contract");
    LocationCollector collector{projection, request.at("sources")};
    if (prepare)
    {
        if (!source.parseErrors.empty())
            return unqualified("Rename requires valid source syntax");
        if (!identity->exactSelection)
            return unqualified("ECS schema alias has no exact authored identifier range");
        collector.add(entry, identity->selection);
        if (collector.locations.size() != 1)
            return unqualified("Alias selection has no exact authored range");
        return Json{{"kind", operation}, {"target", collector.locations.at(0)}, {"placeholder", identity->name}};
    }
    auto modules = aliasReferenceModules(frontend, *identity, request);
    if (!modules)
        return unqualified("Type alias reverse dependency closure exceeds editor limit or has no declaration");
    const std::string replacement = rename ? query.at("newName").get<std::string>() : "";
    if (rename && !validRenameIdentifier(replacement))
        return unqualified("Invalid Luau replacement identifier");
    if (rename && replacement == identity->name)
        return Json{{"kind", operation}, {"edits", Json::array()}, {"oldName", identity->name}};
    if (rename || query.value("includeDeclaration", false))
        collector.add(identity->module, declaration->nameLocation);
    for (const ModuleName& candidate : *modules)
    {
        if (cancellation->requested())
            return unqualified("Request cancelled");
        const auto checked = frontend.moduleResolver.getModule(candidate);
        const auto candidateSource = frontend.getSourceModule(candidate);
        if (!checked || !candidateSource || !candidateSource->root || !candidateSource->parseErrors.empty())
            return unqualified("A dependent module has no complete checked source tree");
        const size_t before = collector.locations.size();
        AliasOccurrences occurrences{frontend, *checked, candidate, *identity, collector, cancellation};
        candidateSource->root->visit(&occurrences);
        if (occurrences.unqualified)
            return unqualified("A same-name type occurrence has unresolved upstream identity");
        if (rename && occurrences.inexactSchemaLiteral)
            return unqualified("A referenced ECS schema alias has no exact authored replacement range");
        if (rename && roles.value(candidate, "authored") != "authored" && collector.locations.size() != before)
            return unqualified("Dependent generated type interface has no exact authored rename contract");
        if (rename && (candidate == identity->module || collector.locations.size() != before))
        {
            AliasRenameConflict conflicts{replacement, cancellation};
            candidateSource->root->visit(&conflicts);
            if (conflicts.conflict)
                return unqualified("Replacement type name already occurs in the affected source");
        }
    }
    if (!rename)
        return std::move(collector).finish(operation);
    if (!collector.omissions.empty())
        return unqualified("At least one type occurrence has no exact authored replacement range");
    Json edits = Json::array();
    for (const auto& location : collector.locations)
        edits.push_back({{"location", location}, {"newText", replacement}});
    return Json{{"kind", operation}, {"edits", std::move(edits)}, {"oldName", identity->name}};
}
} // namespace tua_editor
