#pragma once

// Checked exported function value origins and lazy reference lenses. Use
// upstream FunctionDefinition identities only with actual immutable AST
// value provenance (typing a different closure as typeof(original) is
// not a reference to original). No rename by structural function type.
#include "editor_call_hierarchy.hpp"

namespace tua_editor
{
constexpr size_t maxExportGraphNodes = 4096;
constexpr size_t maxExportFields = 16384;

struct ExportedFunctions
{
    FunctionValueProvenance& provenance;
    const ModuleName& module;
    std::set<std::pair<ModuleName, const AstExpr*>> visitedValues;
    std::map<TypeId, std::set<Name>> propertyNames;
    std::set<FunctionIdentity> functions;
    size_t fields = 0;
    size_t typeNodes = 0;

    void names(TypeId value, std::set<Name>& result, std::set<TypeId>& seen, size_t depth = 0)
    {
        if (!value || depth > 64 || provenance.cancellation->requested())
            return;
        value = follow(value);
        if (!seen.insert(value).second)
            return;
        if (++typeNodes > maxExportGraphNodes)
            throw std::runtime_error("Exported function type graph exceeds bound");
        if (auto table = get<TableType>(value))
            for (const auto& [name, property] : table->props)
                if (property.readTy)
                    result.insert(name);
        if (auto metatable = get<MetatableType>(value))
        {
            names(metatable->table, result, seen, depth + 1);
            if (auto meta = get<TableType>(follow(metatable->metatable)))
                if (auto index = meta->props.find("__index"); index != meta->props.end() && index->second.readTy)
                    names(*index->second.readTy, result, seen, depth + 1);
        }
        else if (auto intersection = get<IntersectionType>(value))
            for (TypeId part : intersection->parts)
                names(part, result, seen, depth + 1);
        else if (auto unionType = get<UnionType>(value))
            for (TypeId part : unionType->options)
                names(part, result, seen, depth + 1);
    }

    const std::set<Name>& properties(TypeId value)
    {
        value = follow(value);
        if (auto found = propertyNames.find(value); found != propertyNames.end())
            return found->second;
        std::set<Name> result;
        std::set<TypeId> seen;
        names(value, result, seen);
        return propertyNames.emplace(value, std::move(result)).first->second;
    }

    void value(const ModuleName& owner, const AstExpr* expression, size_t depth = 0)
    {
        if (!expression || depth > 64 || provenance.cancellation->requested() ||
            !visitedValues.emplace(owner, expression).second)
            return;
        if (visitedValues.size() > maxExportFields)
            throw std::runtime_error("Exported value origin count exceeds bound");
        if (auto origin = provenance.expression(owner, expression))
        {
            functions.insert(*origin);
            if (functions.size() > maxHierarchySites)
                throw std::runtime_error("Exported function origin count exceeds bound");
            return;
        }
        const auto known = provenance.index(owner);
        const auto type = known ? expressionType(known->module, expression) : nullptr;
        if (!type)
            return;
        // Enumerate names using actual checked receiver types, but qualify
        // each member through its real returned/assigned AST value. A
        // nested copied type annotation cannot export the wrong function.
        for (const auto& name : properties(type))
        {
            if (++fields > maxExportFields)
                throw std::runtime_error("Exported function property count exceeds bound");
            if (auto origin = provenance.memberOrigin(owner, expression, name))
                value(origin->first, origin->second, depth + 1);
        }
    }

    std::set<FunctionIdentity> collect()
    {
        const auto known = provenance.index(module);
        if (!known || !known->source.root)
            return {};
        auto root = known->source.root;
        if (root->body.size)
            if (auto returned = root->body.data[root->body.size - 1]->as<AstStatReturn>())
                for (auto expression : returned->list)
                    value(module, expression);
        return std::move(functions);
    }
};

inline std::optional<FunctionIdentity> selectedProjectFunction(FunctionValueProvenance& provenance,
    const Module& module, const SourceModule& source, Position position)
{
    const auto selected = selectedFunctions(module, source, position, provenance);
    if (selected.size() != 1 || !provenance.authored(selected.begin()->module))
        return std::nullopt;
    const auto target = *selected.begin();
    if (const auto owner = provenance.index(target.module))
        for (auto statement : owner->source.root->body)
        {
            if (provenance.cancellation->requested())
                return std::nullopt;
            const auto declaration = statement->as<AstStatFunction>();
            const auto global = declaration ? declaration->name->as<AstExprGlobal>() : nullptr;
            if (global && declaration->func->location == target.definition &&
                provenance.expression(target.module, global) == target)
                return target;
        }
    auto exported = ExportedFunctions{provenance, target.module}.collect();
    return exported.count(target) ? std::optional<FunctionIdentity>(target) : std::nullopt;
}

inline std::set<ModuleName> functionReferenceCheckTargets(Frontend& frontend, const Module& module,
    const SourceModule& source, Position position, const Json& request,
    const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    FunctionValueProvenance provenance{frontend, request, cancellation};
    const auto target = selectedProjectFunction(provenance, module, source, position);
    if (!target)
        return {};
    return reverseReferenceClosure(target->module, request).value_or(std::set<ModuleName>{});
}

inline bool callableExpressionType(TypeId type)
{
    if (!type)
        return false;
    type = follow(type);
    return get<FunctionType>(type) || get<IntersectionType>(type) || get<UnionType>(type);
}

inline std::optional<Location> functionReferenceSelection(const AstExpr* expression, const IndexedEditorSource& view)
{
    if (expression->is<AstExprLocal>() || expression->is<AstExprGlobal>())
        return expression->location;
    if (auto member = expression->as<AstExprIndexName>())
        return member->indexLocation;
    if (auto member = expression->as<AstExprIndexExpr>())
        if (auto key = member->index->as<AstExprConstantString>())
            return view.property(key->location, std::string_view(key->value.data, key->value.size));
    return std::nullopt;
}

inline std::optional<Json> exportedFunctionReferences(Frontend& frontend, const Module& module,
    const SourceModule& source, const ModuleName& entry, Position position,
    const tua_domain_spike::ProjectionMapping& projection, const std::shared_ptr<FrontendCancellationToken>& cancellation,
    const Json& request, const Json& query)
{
    HierarchyCollector hierarchy{frontend, request, projection, cancellation, false};
    const auto target = selectedProjectFunction(hierarchy.provenance, module, source, position);
    if (!target)
        return std::nullopt;
    const auto unqualified = [](const std::string& reason) {
        return Json{{"kind","references"},{"locations",Json::array()},
            {"omittedTargets",Json::array({{{"reason",reason}}})}};
    };
    const auto closure = reverseReferenceClosure(target->module, request);
    if (!closure)
        return unqualified("Exported function reverse dependency closure exceeds editor bound");
    const auto declaration = hierarchy.item(*target);
    if (!declaration)
        return unqualified("Exported function has no exact authored declaration item");
    const auto declared = declaration->at("selectionRange");
    const bool includeDeclaration = query.value("includeDeclaration", false);
    LocationCollector collector{projection,request};
    if (includeDeclaration)
        collector.locations.push_back({{"module",target->module},{"span",declared}});
    size_t visited = 0;
    for (const auto& candidate : *closure)
    {
        if (cancellation->requested())
            return unqualified("Request cancelled");
        if (!hierarchy.provenance.authored(candidate))
            continue;
        auto checked = frontend.moduleResolver.getModule(candidate);
        auto checkedSource = frontend.getSourceModule(candidate);
        if (!checked || !checkedSource || !checkedSource->parseErrors.empty())
            return unqualified("A dependent module has no complete checked function value facts");
        const auto text = request.at("sources").at(candidate).get<std::string>();
        const auto mapped = projection.modules.find(candidate);
        const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
        IndexedEditorSource view{text,mapping};
        for (const auto& [ast, type] : checked->astTypes)
        {
            if (++visited > maxHierarchyVisits)
                return unqualified("Exported function occurrence scan exceeds editor bound");
            if (cancellation->requested())
                return unqualified("Request cancelled");
            if (const auto table = ast->as<AstExprTable>())
                for (const auto& item : table->items)
                {
                    if (++visited > maxHierarchyVisits)
                        return unqualified("Exported function occurrence scan exceeds editor bound");
                    if (cancellation->requested())
                        return unqualified("Request cancelled");
                    const auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr;
                    if (!key)
                        continue;
                    const auto valueType = checked->astTypes.find(item.value);
                    if (!valueType || !callableExpressionType(*valueType))
                        continue;
                    const auto identity = hierarchy.provenance.expression(candidate, item.value);
                    if (!identity || !(*identity == *target))
                        continue;
                    const auto keyLocation = view.property(key->location, std::string_view(key->value.data, key->value.size));
                    if (keyLocation && view.exact(*keyLocation))
                        collector.add(candidate, *keyLocation);
                }
            if (!callableExpressionType(type))
                continue;
            // Type graph entries point to upstream AST nodes owned by the
            // retained source module. The resolver does not mutate them.
            const auto expression = ast;
            const auto location = functionReferenceSelection(expression, view);
            if (!location)
                continue;
            const auto actual = view.exact(*location);
            if (!actual)
                continue; // generated-only occurrence
            const auto identity = hierarchy.provenance.expression(candidate, expression);
            if (!identity || !(*identity == *target))
                continue;
            if (candidate == target->module && span(*actual) == declared)
                continue;
            collector.add(candidate, *location);
        }
    }
    // Stable source ordering for native references and lazy code lens
    // resolution, regardless of upstream dense-map iteration order.
    std::sort(collector.locations.begin(),collector.locations.end(),[](const Json& a,const Json& b) {
        if (a.at("module") != b.at("module"))
            return a.at("module").get<std::string>() < b.at("module").get<std::string>();
        const auto first=readEditorSpan(a.at("span")), last=readEditorSpan(b.at("span"));
        return std::tie(first.begin,first.end) < std::tie(last.begin,last.end);
    });
    return std::move(collector).finish("references");
}

struct TypeAliasLensVisitor : AstVisitor
{
    const IndexedEditorSource& view;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    Json& result;
    size_t visited = 0;

    TypeAliasLensVisitor(const IndexedEditorSource& view, const std::shared_ptr<FrontendCancellationToken>& cancellation, Json& result)
        : view(view), cancellation(cancellation), result(result)
    {
    }
    bool step()
    {
        if (++visited > 500000)
            throw std::runtime_error("Code lens AST visit bound exceeded");
        return !cancellation->requested();
    }
    bool visit(AstNode*) override { return step(); }
    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }
    bool visit(AstStatTypeAlias* alias) override
    {
        if (!step())
            return false;
        if (auto actual = view.exact(alias->nameLocation); actual && alias->name.value)
        {
            if (result.size() >= maxEditorLocations)
                throw std::runtime_error("Code lens result exceeds 512 qualified declarations");
            result.push_back({{"name",alias->name.value},{"kind","type-alias"},{"span",span(*actual)}});
        }
        return false;
    }
};

inline Json codeLensDetails(Frontend& frontend,const Module& module,const SourceModule& source,const ModuleName& entry,
    const tua_domain_spike::ProjectionMapping& projection,const std::shared_ptr<FrontendCancellationToken>& cancellation,
    const Json& request)
{
    Json result=Json::array();
    if (!source.parseErrors.empty())
        return {{"kind","code-lenses"},{"lenses",std::move(result)}};
    HierarchyCollector hierarchy{frontend,request,projection,cancellation,false};
    const auto exported=ExportedFunctions{hierarchy.provenance,entry}.collect();
    for (const auto& target : exported)
        if (target.module == entry)
            if (auto item=hierarchy.item(target))
            {
                if (result.size() >= maxEditorLocations)
                    throw std::runtime_error("Code lens result exceeds 512 qualified declarations");
                result.push_back({{"name",item->at("name")},{"kind","exported-function"},{"span",item->at("selectionRange")}});
            }
    const auto text=request.at("sources").at(entry).get<std::string>();
    const auto mapped=projection.modules.find(entry);
    const auto mapping=projection.applied && mapped!=projection.modules.end()?&mapped->second:nullptr;
    IndexedEditorSource view{text,mapping};
    TypeAliasLensVisitor aliases{view,cancellation,result};
    source.root->visit(&aliases);
    std::sort(result.begin(),result.end(),[](const Json& a,const Json& b) {
        const auto first=readEditorSpan(a.at("span")), last=readEditorSpan(b.at("span"));
        return std::tie(first.begin,first.end) < std::tie(last.begin,last.end);
    });
    return {{"kind","code-lenses"},{"lenses",std::move(result)}};
}
} // namespace tua_editor
