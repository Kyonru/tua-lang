#pragma once

#include "editor_property_references.hpp"

namespace tua_editor
{
struct StructuralRequirement
{
    Name field;
    TypeId receiver;
};

inline std::optional<StructuralRequirement> contextualCallbackRequirement(const Module& module,
    const SourceModule& source, const Location& range)
{
    const auto ancestry = findAstAncestryOfPosition(source, range.begin, true);
    for (auto node = ancestry.rbegin(); node != ancestry.rend(); ++node)
    {
        if (auto table = (*node)->as<AstExprTable>())
        {
            if (auto expected = module.astExpectedTypes.find(table))
                for (const auto& item : table->items)
                    if (item.value->location == range)
                        if (auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr)
                            return StructuralRequirement{Name(key->value.data, key->value.size), *expected};
        }
        if (auto assignment = (*node)->as<AstStatAssign>())
        {
            const auto count = std::min(assignment->vars.size, assignment->values.size);
            for (size_t index = 0; index < count; ++index)
            {
                if (assignment->values.data[index]->location != range)
                    continue;
                auto target = assignment->vars.data[index];
                if (auto member = target->as<AstExprIndexName>())
                    if (auto receiver = module.astTypes.find(member->expr))
                        return StructuralRequirement{member->index.value, *receiver};
                if (auto member = target->as<AstExprIndexExpr>())
                    if (auto key = member->index->as<AstExprConstantString>())
                        if (auto receiver = module.astTypes.find(member->expr))
                            return StructuralRequirement{Name(key->value.data, key->value.size), *receiver};
            }
        }
    }
    return std::nullopt;
}

inline std::string requirementName(const SourceModule& declaration, const PropertyOrigin& origin, const Name& field)
{
    auto chain = findAstAncestryOfPosition(declaration, origin.declaration.begin, true);
    const bool typedProperty = std::any_of(chain.begin(), chain.end(), [](const AstNode* node) {
        return node->is<AstTypeTable>();
    });
    if (typedProperty)
        for (auto node = chain.rbegin(); node != chain.rend(); ++node)
            if (auto alias = (*node)->as<AstStatTypeAlias>())
                return std::string(alias->name.value) + "." + field;
    return field;
}

inline Json structuralDiagnosticOrigins(Frontend& frontend, const TypeError& error,
    const tua_domain_spike::ProjectionMapping& projection, const Json& request)
{
    std::vector<StructuralRequirement> requirements;
    if (auto missing = get<MissingProperties>(error); missing && missing->context == MissingProperties::Missing)
    {
        for (const auto& name : missing->properties)
        {
            if (requirements.size() == 64)
                break;
            requirements.push_back({name, missing->superType});
        }
    }
    else if (auto mismatch = get<TypeMismatch>(error))
    {
        if (mismatch->givenType && get<FunctionType>(follow(mismatch->givenType)))
        {
            auto module = frontend.moduleResolver.getModule(error.moduleName);
            auto source = frontend.getSourceModule(error.moduleName);
            if (module && source && source->root)
                if (auto callback = contextualCallbackRequirement(*module, *source, error.location))
                    requirements.push_back(std::move(*callback));
        }
        else
            for (const auto& field : mismatch->incompatibleFields)
                requirements.push_back({field, mismatch->wantedType});
    }

    Json related = Json::array();
    if (requirements.empty())
        return related;
    LocationCollector locations{projection, request};
    const auto roles = request.find("sourceRoles");
    const auto& sources = request.at("sources");
    size_t visited = 0;
    for (const auto& requirement : requirements)
    {
        if (requirement.field.size() > 256)
            continue;
        auto origins = propertyOrigins(requirement.receiver, requirement.field);
        for (const auto& origin : origins.locations)
        {
            if (++visited > 128)
                return related;
            if ((roles != request.end() && roles->value(origin.module, "authored") != "authored") || !sources.contains(origin.module))
                continue;
            const auto declaration = frontend.getSourceModule(origin.module);
            if (!declaration)
                continue;
            const auto name = requirementName(*declaration, origin, requirement.field);
            if (name.size() > 512 || generatedSpan(projection, origin.module, origin.declaration))
                continue;
            const auto oldCount = locations.locations.size();
            locations.add(origin.module, origin.declaration);
            if (locations.locations.size() == oldCount)
                continue;
            auto location = locations.locations.back();
            location["message"] = "Required field `" + name + "` is declared here";
            related.push_back(std::move(location));
            if (related.size() == 64)
                return related;
        }
    }
    return related;
}
} // namespace tua_editor
