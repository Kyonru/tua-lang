#pragma once

#include "editor_call_hierarchy.hpp"

namespace tua_editor
{
inline std::optional<SelectedProperty> selectedStructuralMethod(Frontend& frontend, const Module& module,
    const SourceModule& source, const ModuleName& entry, Position position, const Json& request)
{
    auto selected = selectedProperty(module, source, entry, position, request);
    if (!selected)
        return std::nullopt;
    const auto provider = frontend.moduleResolver.getModule(selected->origin.module);
    const auto declaration = frontend.getSourceModule(selected->origin.module);
    if (!provider || !declaration || !declaration->parseErrors.empty())
        return std::nullopt;
    const auto ancestry = findAstAncestryOfPosition(*declaration, selected->origin.declaration.begin, true);
    for (auto node : ancestry)
        if (auto table = node->as<AstTypeTable>())
            for (const auto& member : table->props)
                if (selected->name == member.name.value &&
                    (member.location == selected->origin.declaration || member.type->location == selected->origin.declaration))
                    if (auto type = provider->astResolvedTypes.find(member.type); type && get<FunctionType>(follow(*type)))
                        return selected;
    return std::nullopt;
}

struct StructuralImplementations : AstVisitor
{
    const Module& module;
    const ModuleName& name;
    const SelectedProperty& method;
    const std::string& text;
    LocationCollector& results;
    HierarchyCollector& checked;
    size_t& visits;

    StructuralImplementations(const Module& module, const ModuleName& name, const SelectedProperty& method,
        const std::string& text, LocationCollector& results, HierarchyCollector& checked, size_t& visits)
        : module(module), name(name), method(method), text(text), results(results), checked(checked), visits(visits)
    {
    }

    bool visit(AstNode*) override
    {
        if (++visits > 500000)
            throw std::runtime_error("Editor structural implementation AST visit bound exceeded");
        return !checked.cancellation->requested();
    }

    bool visit(AstType*) override { return false; }

    bool visit(AstExprTable* table) override
    {
        if (!visit(static_cast<AstNode*>(table)))
            return false;
        const auto expected = module.astExpectedTypes.find(table);
        if (!expected)
            return true;
        for (const auto& item : table->items)
        {
            auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr;
            if (!key || std::string_view(key->value.data, key->value.size) != method.name ||
                generatedSpan(results.projection, name, key->location))
                continue;
            const auto origins = propertyOrigins(*expected, method.name);
            if (!origins.identifies(method.origin))
                continue;
            auto function = functionIdentity(expressionType(module, item.value));
            if (!item.value->is<AstExprFunction>() || !function || function->module != name || function->definition != item.value->location)
                function = checked.provenance.expression(name, item.value);
            if (function && checked.isAuthored(function->module))
                results.add(name, exactPropertyName(text, method.name, key->location).value_or(key->location),
                    LocationCollector::Origin::CurrentDeclaration);
        }
        return true;
    }
};

inline Json implementationDetails(Frontend& frontend, const Module& module, const SourceModule& source,
    const ModuleName& entry, Position position, const tua_domain_spike::ProjectionMapping& projection,
    const std::shared_ptr<FrontendCancellationToken>& cancellation, const Json& request)
{
    LocationCollector results{projection, request};
    HierarchyCollector checked{frontend, request, projection, cancellation, false};
    if (auto method = selectedStructuralMethod(frontend, module, source, entry, position, request))
    {
        const auto scope = propertyReferenceModules(method->origin, request);
        if (!scope)
            results.omit(method->origin.module, "Structural implementation dependency scope exceeds editor bound");
        else
        {
            size_t visits = 0;
            for (const auto& name : *scope)
            {
                if (cancellation->requested() || !checked.isAuthored(name))
                    continue;
                const auto candidate = frontend.moduleResolver.getModule(name);
                const auto authored = frontend.getSourceModule(name);
                if (!candidate || !authored || !authored->root || !authored->parseErrors.empty())
                {
                    results.omit(name, "Dependent module has no complete checked implementation tree");
                    continue;
                }
                const auto& text = request.at("sources").at(name).get_ref<const std::string&>();
                StructuralImplementations visitor{*candidate, name, *method, text, results, checked, visits};
                authored->root->visit(&visitor);
            }
        }
    }
    else
        for (const auto& function : selectedFunctions(module, source, position, checked.provenance))
            if (auto item = checked.item(function))
                results.locations.push_back({{"module", item->at("module")}, {"span", item->at("selectionRange")}});
    return std::move(results).finish("implementation");
}
} // namespace tua_editor
