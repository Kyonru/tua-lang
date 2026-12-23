#pragma once

// Source-backed property identity across imported tables and contextual
// constructors. Checked upstream property locations identify symbols;
// spelling is only a fast prefilter, never sufficient for a reference.
#include "editor_type_references.hpp"

namespace tua_editor
{
struct PropertyOrigin
{
    ModuleName module;
    Location declaration;

    bool operator==(const PropertyOrigin& other) const
    {
        return module == other.module && declaration == other.declaration;
    }
};

struct PropertyOrigins
{
    std::vector<PropertyOrigin> locations;
    bool unresolved = false;
    bool found = false;

    void add(TypeId owner, const Property& property)
    {
        found = true;
        auto module = getDefinitionModuleName(owner);
        auto location = property.location ? property.location : property.typeLocation;
        if (!module || !location || !(location->begin < location->end))
        {
            unresolved = true;
            return;
        }
        PropertyOrigin origin{*module, *location};
        if (std::find(locations.begin(), locations.end(), origin) == locations.end())
            locations.push_back(std::move(origin));
    }

    bool identifies(const PropertyOrigin& origin) const
    {
        return !unresolved && locations.size() == 1 && locations.front() == origin;
    }

    bool includes(const PropertyOrigin& origin) const
    {
        return std::find(locations.begin(), locations.end(), origin) != locations.end();
    }
};

inline bool collectPropertyOrigins(TypeId type, const Name& name, PropertyOrigins& result, std::set<TypeId>& seen)
{
    type = follow(type);
    if (!visitType(seen, type))
        return false;
    auto own = [&](const TableType::Props& props) {
        auto property = props.find(name);
        if (property == props.end())
            return false;
        result.add(type, property->second);
        return true;
    };
    if (auto table = get<TableType>(type))
    {
        const bool found = own(table->props);
        if (!found && table->indexer)
            result.unresolved = true;
        return found;
    }
    if (auto external = get<ExternType>(type))
    {
        if (own(external->props))
            return true;
        return external->parent && collectPropertyOrigins(*external->parent, name, result, seen);
    }
    if (auto meta = get<MetatableType>(type))
    {
        if (collectPropertyOrigins(meta->table, name, result, seen))
            return true;
        if (auto table = get<TableType>(follow(meta->metatable)))
        {
            auto index = table->props.find("__index");
            if (index != table->props.end() && index->second.readTy)
            {
                if (get<FunctionType>(follow(*index->second.readTy)))
                {
                    result.unresolved = true;
                    return false;
                }
                return collectPropertyOrigins(*index->second.readTy, name, result, seen);
            }
        }
        return false;
    }
    bool found = false;
    if (auto intersect = get<IntersectionType>(type))
        for (TypeId part : intersect->parts)
            found |= collectPropertyOrigins(part, name, result, seen);
    else if (auto unionType = get<UnionType>(type))
        for (TypeId part : unionType->options)
            found |= collectPropertyOrigins(part, name, result, seen);
    else if (get<AnyType>(type) || get<UnknownType>(type) || get<ErrorType>(type) ||
        get<FreeType>(type) || get<GenericType>(type))
        result.unresolved = true;
    return found;
}

inline PropertyOrigins propertyOrigins(TypeId type, const Name& name)
{
    PropertyOrigins result;
    std::set<TypeId> seen;
    collectPropertyOrigins(type, name, result, seen);
    return result;
}

// Only a single, checked declaration in the bundled Layout contract can
// open its schema. An authored table with the same name stays source-backed.
inline const char* layoutFieldOwner(GlobalTypes& globals, TypeId receiver, const Name& name)
{
    const auto origins = propertyOrigins(receiver, name);
    if (origins.unresolved || origins.locations.size() != 1 || origins.locations.front().module != "@host")
        return nullptr;
    const auto& origin = origins.locations.front();
    if (const auto layout = tua_ecs_spike::lookupHostBinding(globals, "Layout");
        layout && propertyOrigins(*layout, name).identifies(origin))
        return "Layout";
    // Look up base types before intersections so inherited methods point
    // to their declaring record, including through aliases.
    for (const char* owner : {"LayoutRect", "LayoutNode", "LayoutBox", "LayoutGroup", "LayoutGrid",
             "LayoutFan", "LayoutArc", "LayoutEntry", "LayoutInspection", "LayoutAxisInfo", "LayoutStats"})
        if (const auto alias = globals.globalScope->lookupType(owner);
            alias && propertyOrigins(alias->type, name).identifies(origin))
            return owner;
    return nullptr;
}

inline std::optional<Location> exactPropertyName(const std::string& text, const Name& name, const Location& location)
{
    const size_t begin = tua_domain_spike::offset(text, location.begin);
    const size_t end = tua_domain_spike::offset(text, location.end);
    if (end <= begin || !tua_domain_spike::boundary(text, begin) || !tua_domain_spike::boundary(text, end))
        return std::nullopt;
    const std::string spelling = text.substr(begin, end - begin);
    if (spelling == name)
        return location;
    // Ordinary quoted bracket keys can be edited by their exact interior
    // identifier. Escaped/computed/long-string keys are not guessed edits.
    if (spelling.size() == name.size() + 2 && (spelling.front() == '"' || spelling.front() == '\'') &&
        spelling.back() == spelling.front() && spelling.substr(1, name.size()) == name)
        return Location(tua_domain_spike::positionAt(text, begin + 1), tua_domain_spike::positionAt(text, end - 1));
    return std::nullopt;
}

struct SelectedProperty
{
    PropertyOrigin origin;
    Name name;
    Location selection;
    bool exactIdentifier;
    TypeId receiver;
};

inline std::optional<SelectedProperty> makeSelectedProperty(TypeId type, Name name, const Location& selection,
    const std::string& text, bool* incomplete)
{
    auto origins = propertyOrigins(type, name);
    if (origins.unresolved || origins.locations.size() != 1)
    {
        if (incomplete && origins.found)
            *incomplete = true;
        return std::nullopt;
    }
    auto identifier = exactPropertyName(text, name, selection);
    return SelectedProperty{origins.locations.front(), std::move(name), identifier.value_or(selection), identifier.has_value(), type};
}

inline std::optional<SelectedProperty> selectedProperty(const Module& module, const SourceModule& source,
    const ModuleName& entry, Position position, const Json& request, bool* incomplete = nullptr)
{
    const std::string text = request.at("sources").at(entry).get<std::string>();
    auto chain = findAstAncestryOfPosition(source, position, true);
    for (auto node = chain.rbegin(); node != chain.rend(); ++node)
    {
        if (auto member = (*node)->as<AstExprIndexName>(); member && member->indexLocation.contains(position))
        {
            if (auto receiver = module.astTypes.find(member->expr))
                return makeSelectedProperty(*receiver, member->index.value, member->indexLocation, text, incomplete);
        }
        if (auto member = (*node)->as<AstExprIndexExpr>())
            if (auto key = member->index->as<AstExprConstantString>(); key && key->location.contains(position))
                if (auto receiver = module.astTypes.find(member->expr))
                    return makeSelectedProperty(*receiver, Name(key->value.data, key->value.size), key->location, text, incomplete);
        if (auto table = (*node)->as<AstExprTable>())
        {
            for (const auto& item : table->items)
                if (auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr; key && key->location.contains(position))
                {
                    auto type = module.astTypes.find(table);
                    auto expected = module.astExpectedTypes.find(table);
                    // A checked contextual type is the actual contract for a
                    // table constructor, not a guessed structural match.
                    if (expected)
                        if (auto selected = makeSelectedProperty(*expected, Name(key->value.data, key->value.size), key->location, text, incomplete))
                            return selected;
                    if (type)
                        return makeSelectedProperty(*type, Name(key->value.data, key->value.size), key->location, text, incomplete);
                }
        }
        if (auto table = (*node)->as<AstTypeTable>())
            if (auto type = module.astResolvedTypes.find(table))
                for (const auto& property : table->props)
                    if (property.location.contains(position))
                        return makeSelectedProperty(*type, property.name.value, property.location, text, incomplete);
    }
    return std::nullopt;
}

inline std::optional<std::set<ModuleName>> propertyReferenceModules(const PropertyOrigin& origin, const Json& request)
{
    return reverseReferenceClosure(origin.module, request);
}

inline std::set<ModuleName> propertyReferenceCheckTargets(const Module& module, const SourceModule& source,
    const ModuleName& entry, Position position, const Json& request)
{
    auto property = selectedProperty(module, source, entry, position, request);
    if (!property)
        return {};
    return propertyReferenceModules(property->origin, request).value_or(std::set<ModuleName>{});
}

struct PropertyOccurrences : AstVisitor
{
    const Module& module;
    const ModuleName& entry;
    const SelectedProperty& target;
    const std::string& text;
    const std::string& replacement;
    bool rename;
    bool includeDeclaration;
    LocationCollector& collector;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    std::optional<std::string> blocker;
    bool replacementSeen = false;
    bool targetSeen = false;
    size_t visited = 0;

    PropertyOccurrences(const Module& module, const ModuleName& entry, const SelectedProperty& target,
        const std::string& text, const std::string& replacement, bool rename, bool includeDeclaration,
        LocationCollector& collector, const std::shared_ptr<FrontendCancellationToken>& cancellation)
        : module(module), entry(entry), target(target), text(text), replacement(replacement), rename(rename),
        includeDeclaration(includeDeclaration), collector(collector), cancellation(cancellation)
    {
    }

    bool visit(AstNode*) override
    {
        if (++visited > 500000)
            throw std::runtime_error("Editor property reference AST visit bound exceeded");
        return !blocker && !cancellation->requested();
    }

    bool visit(AstType* node) override { return visit(static_cast<AstNode*>(node)); }

    void occurrence(const Name& name, const Location& location, const TypeId* type, const TypeId* expected = nullptr)
    {
        if (generatedSpan(collector.projection, entry, location))
            return;
        if (rename && name == replacement)
        {
            replacementSeen = true;
            return;
        }
        if (name != target.name)
            return;
        auto expectedOrigins = expected ? propertyOrigins(*expected, name) : PropertyOrigins{};
        auto actualOrigins = type ? propertyOrigins(*type, name) : PropertyOrigins{};
        if (expectedOrigins.includes(target.origin) && !expectedOrigins.identifies(target.origin))
        {
            blocker = "A contextual property occurrence has ambiguous upstream declaration identity";
            return;
        }
        if (!expectedOrigins.identifies(target.origin) && !actualOrigins.identifies(target.origin))
        {
            // A known different declaration is not a reference. An ambiguous
            // receiver that can denote the target must not be renamed or
            // silently presented as a complete reference set.
            if ((!type && !expected) || expectedOrigins.includes(target.origin) || actualOrigins.includes(target.origin) ||
                expectedOrigins.unresolved || actualOrigins.unresolved)
                blocker = "An affected property occurrence has ambiguous upstream declaration identity";
            return;
        }
        targetSeen = true;
        auto nameLocation = exactPropertyName(text, name, location);
        if (rename && !nameLocation)
        {
            blocker = "A property key has no exact authored identifier replacement range";
            return;
        }
        const auto selection = nameLocation.value_or(location);
        if (!includeDeclaration && entry == target.origin.module &&
            (selection == target.origin.declaration || location == target.origin.declaration))
            return;
        collector.add(entry, selection);
    }

    bool visit(AstExprIndexName* node) override
    {
        occurrence(node->index.value, node->indexLocation, module.astTypes.find(node->expr));
        return visit(static_cast<AstNode*>(node));
    }

    bool visit(AstExprIndexExpr* node) override
    {
        if (auto literal = node->index->as<AstExprConstantString>())
            occurrence(Name(literal->value.data, literal->value.size), literal->location, module.astTypes.find(node->expr));
        else if (auto type = module.astTypes.find(node->expr))
        {
            auto origins = propertyOrigins(*type, target.name);
            if (origins.includes(target.origin))
                blocker = "A computed property access may denote this symbol; literal identity is required";
        }
        return visit(static_cast<AstNode*>(node));
    }

    bool visit(AstExprTable* node) override
    {
        const auto type = module.astTypes.find(node);
        const auto expected = module.astExpectedTypes.find(node);
        for (const auto& item : node->items)
            if (auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr)
                occurrence(Name(key->value.data, key->value.size), key->location, type, expected);
        return visit(static_cast<AstNode*>(node));
    }

    bool visit(AstTypeTable* node) override
    {
        const auto type = module.astResolvedTypes.find(node);
        for (const auto& property : node->props)
            occurrence(property.name.value, property.location, type);
        return visit(static_cast<AstNode*>(node));
    }
};

inline std::optional<Json> propertyReferenceDetails(const Module& module, const SourceModule& source,
    const ModuleName& entry, Position position, const std::string& operation,
    const tua_domain_spike::ProjectionMapping& projection, const std::shared_ptr<FrontendCancellationToken>& cancellation,
    const Json& request, const Json& query, Frontend& frontend)
{
    const auto unqualified = [&](const std::string& reason) {
        if (operation == "references")
            return Json{{"kind", operation}, {"locations", Json::array()}, {"omittedTargets", Json::array({{{"reason", reason}}})}};
        if (operation == "prepare-rename")
            return Json{{"kind", operation}, {"target", nullptr}, {"omission", reason}};
        return Json{{"kind", operation}, {"edits", Json::array()}, {"omission", reason}};
    };
    bool incomplete = false;
    const auto property = selectedProperty(module, source, entry, position, request, &incomplete);
    if (!property)
        return incomplete ? std::optional<Json>(unqualified("Property has multiple or incomplete checked declarations")) : std::nullopt;
    const bool rename = operation == "rename";
    const bool prepare = operation == "prepare-rename";
    const Json roles = request.value("sourceRoles", Json::object());
    if ((rename || prepare) && (!property->exactIdentifier || roles.value(property->origin.module, "authored") != "authored"))
        return unqualified("Property has no exact authored identifier rename contract");
    if (!request.at("sources").contains(property->origin.module))
        return unqualified("Property declaration is outside the retained authored inputs");
    auto declaration = exactPropertyName(request.at("sources").at(property->origin.module).get<std::string>(),
        property->name, property->origin.declaration);
    if ((rename || prepare) && !declaration)
        return unqualified("Property declaration has no exact authored identifier range");
    LocationCollector collector{projection, request};
    if (prepare)
    {
        if (!source.parseErrors.empty())
            return unqualified("Rename requires valid source syntax");
        collector.add(entry, property->selection);
        if (collector.locations.size() != 1)
            return unqualified("Property selection has no exact authored location");
        return Json{{"kind", operation}, {"target", collector.locations.at(0)}, {"placeholder", property->name}};
    }
    auto modules = propertyReferenceModules(property->origin, request);
    if (!modules)
        return unqualified("Property reverse dependency closure exceeds editor bound");
    const bool includeDeclaration = rename || query.value("includeDeclaration", false);
    const std::string replacement = rename ? query.at("newName").get<std::string>() : "";
    if (rename && !validRenameIdentifier(replacement))
        return unqualified("Invalid Luau replacement identifier");
    if (rename && replacement == property->name)
        return Json{{"kind", operation}, {"edits", Json::array()}, {"oldName", property->name}};
    if (rename)
    {
        const auto existing = propertyOrigins(property->receiver, replacement);
        if (!existing.locations.empty() || existing.unresolved)
            return unqualified("Replacement property may already exist on the checked receiver");
    }
    if (includeDeclaration)
        collector.add(property->origin.module, declaration.value_or(property->origin.declaration));
    for (const auto& candidate : *modules)
    {
        if (cancellation->requested())
            return unqualified("Request cancelled");
        auto checked = frontend.moduleResolver.getModule(candidate);
        auto candidateSource = frontend.getSourceModule(candidate);
        if (!checked || !candidateSource || !candidateSource->root || !candidateSource->parseErrors.empty())
            return unqualified("A dependent module has no complete checked source tree");
        const std::string text = request.at("sources").at(candidate).get<std::string>();
        PropertyOccurrences occurrences{*checked, candidate, *property, text, replacement, rename,
            includeDeclaration, collector, cancellation};
        candidateSource->root->visit(&occurrences);
        if (occurrences.blocker)
            return unqualified(*occurrences.blocker);
        if (rename && occurrences.targetSeen && roles.value(candidate, "authored") != "authored")
            return unqualified("Dependent generated interface has no exact authored rename contract");
        if (rename && occurrences.replacementSeen && (occurrences.targetSeen || candidate == property->origin.module))
            return unqualified("Replacement property name already occurs in an affected source");
    }
    if (!rename)
        return std::move(collector).finish(operation);
    if (!collector.omissions.empty())
        return unqualified("At least one property occurrence has no exact authored replacement range");
    Json edits = Json::array();
    for (const auto& location : collector.locations)
        edits.push_back({{"location", location}, {"newText", replacement}});
    return Json{{"kind", operation}, {"edits", std::move(edits)}, {"oldName", property->name}};
}
} // namespace tua_editor
