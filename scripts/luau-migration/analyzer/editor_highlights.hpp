#pragma once

// Document-local read/write highlighting using qualified upstream lexical,
// type alias and property identities. Unlike references, this never requests
// reverse importer checks or another semantic pass over the project.
#include "editor_source_index.hpp"
#include "editor_property_references.hpp"

namespace tua_editor
{
struct HighlightWrites : AstVisitor
{
    const IndexedEditorSource& view;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    std::set<std::pair<Position, Position>> writes;
    const AstName global;
    std::map<std::pair<Position, Position>, Location> globals;
    size_t visited = 0;

    HighlightWrites(const IndexedEditorSource& view, const std::shared_ptr<FrontendCancellationToken>& cancellation,
        AstName global)
        : view(view), cancellation(cancellation), global(global)
    {
    }

    bool step()
    {
        if (++visited > 500000)
            throw std::runtime_error("Document highlight AST visit bound exceeded");
        return !cancellation->requested();
    }
    bool visit(AstNode*) override { return step(); }
    bool visit(AstType*) override { return step(); }
    bool visit(AstTypePack*) override { return step(); }

    void add(const Location& location)
    {
        if (auto authored = view.exact(location))
            writes.emplace(authored->begin, authored->end);
    }
    void variable(AstExpr* expression)
    {
        if (expression->is<AstExprLocal>() || expression->is<AstExprGlobal>())
            add(expression->location);
        else if (auto member = expression->as<AstExprIndexName>())
            add(member->indexLocation);
        else if (auto member = expression->as<AstExprIndexExpr>())
            if (auto key = member->index->as<AstExprConstantString>())
                if (auto actual = view.property(key->location, std::string_view(key->value.data, key->value.size)))
                    add(*actual);
    }
    bool visit(AstStatAssign* node) override
    {
        for (auto target : node->vars)
            variable(target);
        return step();
    }
    bool visit(AstStatCompoundAssign* node) override
    {
        variable(node->var);
        return step();
    }
    bool visit(AstStatFunction* node) override
    {
        variable(node->name);
        return step();
    }
    bool visit(AstExprTable* node) override
    {
        for (const auto& item : node->items)
            if (auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr)
                if (auto actual = view.property(key->location, std::string_view(key->value.data, key->value.size)))
                    add(*actual);
        return step();
    }
    bool visit(AstExprGlobal* node) override
    {
        if (global.value && node->name == global)
            if (auto actual = view.exact(node->location))
                globals.emplace(std::make_pair(actual->begin, actual->end), *actual);
        return step();
    }
};

inline Json documentHighlightsDetails(Frontend& frontend, const Module& module, const SourceModule& source,
    const ModuleName& entry, Position position, const tua_domain_spike::ProjectionMapping& projection,
    const std::shared_ptr<FrontendCancellationToken>& cancellation, const Json& request, const Json& facts)
{
    const auto text = request.at("sources").at(entry).get<std::string>();
    const auto mapped = projection.modules.find(entry);
    const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
    IndexedEditorSource view{text, mapping};
    LocationCollector locations{projection, request.at("sources")};
    std::set<std::pair<Position, Position>> declarationWrites;
    std::set<std::pair<Position, Position>> textOccurrences;
    AstName global;
    bool typeIdentity = false;
    const auto unqualified = [](const std::string& error) {
        return Json{{"kind", "document-highlights"}, {"highlights", Json::array()}, {"omission", error}};
    };
    const auto addDeclarationWrite = [&](const Location& location) {
        if (auto authored = view.exact(location))
            declarationWrites.emplace(authored->begin, authored->end);
    };

    if (auto target = lexicalTarget(source, position, facts))
    {
        if (generatedSpan(projection, entry, target->binding) || generatedSpan(projection, entry, target->selection))
            return unqualified("Generated binding has no exact authored highlight identity");
        locations.add(entry, target->binding);
        addDeclarationWrite(target->binding);
        const Json binding = span(target->binding);
        for (const auto& use : facts.at("valueUses"))
        {
            if (cancellation->requested())
                return unqualified("Request cancelled");
            if (use.at("binding") == binding)
            {
                const Location location = readEditorSpan(use.at("use"));
                if (!generatedSpan(projection, entry, location))
                    locations.add(entry, location);
            }
        }
        for (const auto& use : facts.at("typeUses"))
            if (use.contains("binding") && use.at("binding") == binding)
            {
                const Location location = readEditorSpan(use.at("use"));
                if (auto authored = view.exact(location))
                {
                    locations.add(entry, location);
                    textOccurrences.emplace(authored->begin, authored->end);
                }
            }
    }
    else if (auto generic = selectedGenericBinding(module, source, position))
    {
        typeIdentity = true;
        locations.add(entry, generic->declaration);
        GenericOccurrences occurrences{module, entry, *generic, locations, cancellation};
        generic->owner->visit(&occurrences);
        if (occurrences.unresolved)
            return unqualified("A same-name generic occurrence has unresolved upstream identity");
    }
    else if (auto alias = selectedAlias(frontend, module, source, entry, position))
    {
        typeIdentity = true;
        if (alias->module == entry)
            if (auto declaration = authoredAliasDeclaration(frontend, *alias))
                locations.add(entry, declaration->nameLocation);
        AliasOccurrences occurrences{frontend, module, entry, *alias, locations, cancellation};
        source.root->visit(&occurrences);
        if (occurrences.unqualified)
            return unqualified("A type occurrence has unqualified upstream alias identity");
    }
    else if (auto property = selectedProperty(module, source, entry, position, request))
    {
        if (property->origin.module == entry)
        {
            auto declaration = view.property(property->origin.declaration, property->name);
            if (declaration)
            {
                locations.add(entry, *declaration);
                addDeclarationWrite(*declaration);
            }
        }
        const std::string replacement;
        PropertyOccurrences occurrences{module, entry, *property, text, replacement, false, true, locations, cancellation};
        source.root->visit(&occurrences);
        if (occurrences.blocker)
            return unqualified(*occurrences.blocker);
    }
    else
    {
        auto node = findExprOrLocalAtPosition(source, position);
        if (auto expression = node.getExpr())
            if (auto value = expression->as<AstExprGlobal>())
                global = value->name;
    }

    if (!locations.omissions.empty())
        return unqualified(locations.omissions.front().at("reason").get<std::string>());

    HighlightWrites writes{view, cancellation, global};
    if (source.root && !typeIdentity && (!locations.locations.empty() || global.value))
        source.root->visit(&writes);
    std::map<std::pair<Position, Position>, Location> ranges = std::move(writes.globals);
    for (const auto& location : locations.locations)
    {
        auto authored = readEditorSpan(location.at("span"));
        ranges.emplace(std::make_pair(authored.begin, authored.end), authored);
    }
    Json result = Json::array();
    if (ranges.size() > maxEditorLocations)
        return unqualified("Document highlight exceeds 512 exact occurrences");
    for (const auto& [key, location] : ranges)
    {
        const char* kind = typeIdentity || textOccurrences.count(key) ? "text" :
            declarationWrites.count(key) || writes.writes.count(key) ? "write" : "read";
        result.push_back({{"span", span(location)}, {"kind", kind}});
    }
    return {{"kind", "document-highlights"}, {"highlights", std::move(result)}};
}
} // namespace tua_editor
