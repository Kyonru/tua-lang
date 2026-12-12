#pragma once

// Standard Luau erased type imports use index<typeof(require(path)), "Name">.
// Qualify only an actual missing unprefixed type and an upstream checked
// exported alias whose exact TypeId is the returned record property's type.
// No synthetic type alias, runtime require or speculative shape conversion.
#include "editor_source_index.hpp"
#include "editor_references.hpp"
#include <Luau/Error.h>

namespace tua_editor
{
constexpr size_t maxTypeImportCandidates = 16;
constexpr size_t maxMissingTypes = 64;

inline std::optional<Position> typeImportInsertion(const SourceModule& source, const IndexedEditorSource& view)
{
    // Header directives must remain header directives, and source-owned
    // documentation must remain attached to the next authored declaration.
    Position point(0, 0);
    if (view.authored.text.rfind("\xEF\xBB\xBF", 0) == 0)
        point.column = 3;
    for (const auto& comment : source.hotcomments)
        if (comment.header)
            if (auto authored = view.exact(comment.location))
            {
                if (authored->end.line == UINT32_MAX)
                    return std::nullopt;
                point = std::max(point, Position(authored->end.line + 1, 0));
            }
    return view.authored.offset(point) ? std::optional<Position>(point) : std::nullopt;
}

inline Json missingTypeImports(const Module& module, const SourceModule& source,
    const IndexedEditorSource& view, const Json& facts,
    const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    Json missing = Json::array();
    if (!source.root || !source.parseErrors.empty())
        return missing;
    const auto insertion = typeImportInsertion(source, view);
    if (!insertion)
        return missing;
    std::set<std::string> topLevelAliases;
    for (const auto statement : source.root->body)
        if (auto alias = statement->as<AstStatTypeAlias>(); alias && alias->name.value)
            topLevelAliases.insert(alias->name.value);
    if (topLevelAliases.count("index"))
        return missing; // the upstream built-in type function is shadowed
    for (const auto& use : facts.at("globalUses"))
        if (use.value("write", false) && use.value("name", std::string{}) == "require")
            return missing;

    for (const auto& error : module.errors)
    {
        if (cancellation->requested())
            break;
        const auto unknown = get<UnknownSymbol>(error);
        if (!unknown || unknown->context != UnknownSymbol::Type ||
            error.moduleName != source.name || unknown->name == "index" ||
            !validRenameIdentifier(unknown->name) || topLevelAliases.count(unknown->name))
            continue;
        auto ancestry = findAstAncestryOfPosition(source, error.location.begin, true);
        const AstTypeReference* type = nullptr;
        for (auto it = ancestry.rbegin(); it != ancestry.rend(); ++it)
            if (auto candidate = (*it)->as<AstTypeReference>(); candidate &&
                !candidate->prefix && !candidate->hasParameterList && candidate->name.value &&
                candidate->name.value == unknown->name && candidate->nameLocation == error.location)
            {
                type = candidate;
                break;
            }
        if (!type)
            continue;
        const auto actual = view.exact(type->nameLocation);
        if (!actual || *insertion > actual->begin)
            continue;
        const auto message = toString(error);
        if (message.empty() || message.size() > maxLabelBytes)
            continue;
        if (missing.size() >= maxMissingTypes)
            throw std::runtime_error("Missing type-import facts exceed bound");
        missing.push_back({{"name", unknown->name}, {"diagnostic", {{"origin","type"},{"code",nullptr},
            {"span",span(*actual)},{"message",message}}},
            {"insertion",Json::array({insertion->line,insertion->column})}});
    }
    return missing;
}

inline bool qualifiedTypeImport(const Module& module, const std::string& name)
{
    if (!module.errors.empty() || !module.returnType)
        return false;
    const auto alias = module.exportedTypeBindings.find(name);
    if (alias == module.exportedTypeBindings.end() || !alias->second.typeParams.empty() ||
        !alias->second.typePackParams.empty())
        return false;
    const auto returned = flatten(module.returnType);
    if (returned.first.size() != 1 || returned.second)
        return false;
    const auto table = get<TableType>(follow(returned.first.front()));
    if (!table || table->indexer)
        return false;
    const auto property = table->props.find(name);
    if (property == table->props.end() || !property->second.readTy)
        return false;
    const auto type = follow(alias->second.type);
    // Actual TypeId identity, not comparing strings or separately solving
    // structural subtyping. A recursive non-generic alias retains identity;
    // a mismatched or instantiated generic field does not.
    return type == follow(*property->second.readTy) && !get<ErrorType>(type);
}

inline Json typeImportContractDetails(Frontend& frontend, const Json& query, const Json& request,
    const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    Json result = Json::array();
    for (const auto& candidate : query.at("typeImportCandidates"))
    {
        if (cancellation->requested())
            break;
        const auto moduleName = candidate.at("module").get<std::string>();
        const auto name = candidate.at("name").get<std::string>();
        if (!request.at("sources").contains(moduleName) ||
            request.value("sourceRoles", Json::object()).value(moduleName, "authored") != "authored")
            continue;
        const auto source = frontend.getSourceModule(moduleName);
        const auto module = frontend.moduleResolver.getModule(moduleName);
        if (source && source->parseErrors.empty() && module && qualifiedTypeImport(*module, name))
            result.push_back(candidate);
    }
    return {{"kind","type-imports"},{"contracts",std::move(result)}};
}
} // namespace tua_editor
