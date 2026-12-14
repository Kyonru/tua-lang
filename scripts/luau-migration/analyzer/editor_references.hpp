#pragma once

// Lexical occurrence and safe source rename operations. Use the same
// upstream AstLocal identity and owned UsageFacts as lowering; no name-text
// search or independent resolver. Cross-module property/type-alias reference
// identities are a separate qualification, not guessed from these locals.
#include "editor_intelligence.hpp"

#include <Luau/Lexer.h>

namespace tua_editor
{
struct LexicalTarget
{
    std::string name;
    Location binding;
    Location selection;
};

// Inline corpus workers need source byte intervals that belong to locals.
// The parser already distinguishes local uses from free names, so extracting
// these intervals requires neither a scope reconstruction nor type checking.
struct InlineLexicalSpans final : DocumentTraversal
{
    static constexpr size_t maxSpans = 8192;
    std::vector<std::pair<size_t, size_t>> spans;

    explicit InlineLexicalSpans(const std::string& source) : DocumentTraversal(DocumentSourceView(source, nullptr), nullptr) {}

    void record(Location location)
    {
        const auto begin = view.index->authored.offset(location.begin);
        const auto end = view.index->authored.offset(location.end);
        if (begin && end && *begin < *end)
        {
            if (spans.size() == maxSpans)
                throw std::runtime_error("Inline lexical span bound exceeded");
            spans.emplace_back(*begin, *end);
        }
    }

    bool visit(AstExprLocal* value) override
    {
        record(value->location);
        return step();
    }

    bool visit(AstStatLocal* declaration) override
    {
        for (const auto local : declaration->vars)
            record(local->location);
        return step();
    }

    bool visit(AstStatLocalFunction* declaration) override
    {
        record(declaration->name->location);
        return step();
    }

    bool visit(AstExprFunction* function) override
    {
        for (const auto parameter : function->args)
            record(parameter->location);
        return step();
    }

    bool visit(AstStatFor* loop) override
    {
        record(loop->var->location);
        return step();
    }

    bool visit(AstStatForIn* loop) override
    {
        for (const auto local : loop->vars)
            record(local->location);
        return step();
    }

    bool visit(AstTypeReference* type) override
    {
        // Namespace prefixes are import aliases. Keep their names private to
        // the active document just as for uses of the same alias in values.
        if (type->prefixLocation)
            record(*type->prefixLocation);
        return step();
    }
};

inline Location readEditorSpan(const Json& value)
{
    const auto& start = value.at("start");
    const auto& end = value.at("end");
    return Location(Position(start.at(0), start.at(1)), Position(end.at(0), end.at(1)));
}

inline std::optional<LexicalTarget> lexicalTarget(const SourceModule& source, Position position, const Json& facts)
{
    // Namespace prefixes live in type syntax rather than value expressions.
    // The UsageFacts extractor qualifies their actual import binding through
    // upstream scopes, and leaves genuinely ambiguous aliases unbound.
    for (const auto& use : facts.at("typeUses"))
    {
        const Location selection = readEditorSpan(use.at("use"));
        if (!selection.contains(position))
            continue;
        if (!use.contains("binding"))
            return std::nullopt;
        return LexicalTarget{use.at("namespace").get<std::string>(), readEditorSpan(use.at("binding")), selection};
    }

    auto node = findExprOrLocalAtPosition(source, position);
    if (auto local = node.getLocal())
        return LexicalTarget{local->name.value, local->location, local->location};
    if (auto expression = node.getExpr())
        if (auto local = expression->as<AstExprLocal>())
            return LexicalTarget{local->local->name.value, local->local->location, local->location};
    return std::nullopt;
}

// Classify the actual lexical declaration, never its inferred type's
// spelling: a callback parameter remains a parameter even if callable.
inline std::optional<std::string> lexicalReferenceCategory(const SourceModule& source, Position position, const Json& facts)
{
    const auto target = lexicalTarget(source, position, facts);
    if (!target)
        return std::nullopt;
    auto ancestry = findAstAncestryOfPosition(source, target->binding.begin, true);
    for (auto it = ancestry.rbegin(); it != ancestry.rend(); ++it)
    {
        if (auto declaration = (*it)->as<AstStatLocalFunction>(); declaration &&
            declaration->name->location == target->binding)
            return "function";
        if (auto declaration = (*it)->as<AstStatLocal>())
            for (size_t index = 0; index < declaration->vars.size; ++index)
                if (declaration->vars.data[index]->location == target->binding)
                    return index < declaration->values.size && declaration->values.data[index]->is<AstExprFunction>() ?
                        "function" : "local";
        if (auto function = (*it)->as<AstExprFunction>())
            for (auto argument : function->args)
                if (argument->location == target->binding)
                    return "parameter";
    }
    // lexicalTarget already proved this is an upstream AstLocal/import
    // binding, including loop variables and ordinary block locals.
    return "local";
}

inline bool generatedSpan(const tua_domain_spike::ProjectionMapping& projection, const ModuleName& entry, const Location& location)
{
    if (!projection.applied)
        return false;
    auto mapped = projection.modules.find(entry);
    return mapped != projection.modules.end() && !exactProjectedSpan(mapped->second, location);
}

inline bool validRenameIdentifier(const std::string& name)
{
    // Use pinned upstream lexical rules, not an English-only keyword list.
    if (name.empty() || name.size() > 1024 || name.rfind(tua_domain_spike::prefix, 0) == 0)
        return false;
    Allocator allocator;
    AstNameTable names(allocator);
    Lexer lexer(name.data(), name.size(), names);
    const auto& identifier = lexer.next();
    if (identifier.type != Lexeme::Name || identifier.location.begin != Position(0, 0) ||
        identifier.location.end != Position(0, unsigned(name.size())))
        return false;
    return lexer.next().type == Lexeme::Eof;
}

// The documented Tua safety policy deliberately rejects a replacement
// spelling already used anywhere in an affected file. Include unused local
// declarations, arguments, loop variables and free/global references, not
// just the selected symbol's occurrences. This prevents both shadowing and
// capture without re-analyzing candidate source or inventing scope edges.
struct RenameConflictVisitor : AstVisitor
{
    const LexicalTarget& target;
    const std::string& replacement;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    bool conflict = false;
    size_t visited = 0;

    RenameConflictVisitor(const LexicalTarget& target, const std::string& replacement,
        const std::shared_ptr<FrontendCancellationToken>& cancellation)
        : target(target), replacement(replacement), cancellation(cancellation)
    {
    }

    bool step()
    {
        if (++visited > 500000)
            throw std::runtime_error("Editor rename AST visit limit exceeded");
        return !conflict && !cancellation->requested();
    }

    void declaration(AstLocal* local)
    {
        if (local && local->location != target.binding && replacement == local->name.value)
            conflict = true;
    }

    bool visit(AstNode*) override
    {
        return step();
    }

    bool visit(AstType*) override
    {
        return step(); // lexical references also appear in typeof types
    }

    bool visit(AstStatLocal* value) override
    {
        for (auto local : value->vars)
            declaration(local);
        return step();
    }

    bool visit(AstStatLocalFunction* value) override
    {
        declaration(value->name);
        return step();
    }

    bool visit(AstExprFunction* value) override
    {
        declaration(value->self);
        for (auto local : value->args)
            declaration(local);
        return step();
    }

    bool visit(AstStatFor* value) override
    {
        declaration(value->var);
        return step();
    }

    bool visit(AstStatForIn* value) override
    {
        for (auto local : value->vars)
            declaration(local);
        return step();
    }

    bool visit(AstExprGlobal* value) override
    {
        conflict |= replacement == value->name.value;
        return step();
    }

    bool visit(AstTypeReference* value) override
    {
        if (value->prefix)
            conflict |= replacement == value->prefix->value;
        return step();
    }
};

inline Json lexicalReferenceDetails(const SourceModule& source, const ModuleName& entry, Position position,
    const std::string& operation, const tua_domain_spike::ProjectionMapping& projection,
    const std::shared_ptr<FrontendCancellationToken>& cancellation, const Json& request,
    const Json& facts, const Json& query)
{
    const auto target = lexicalTarget(source, position, facts);
    LocationCollector collector{projection, request.at("sources")};
    const auto unqualified = [&](const std::string& reason) {
        if (operation == "references")
            return Json{{"kind", operation}, {"locations", Json::array()}, {"omittedTargets", Json::array({{{"reason", reason}}})}};
        if (operation == "prepare-rename")
            return Json{{"kind", operation}, {"target", nullptr}, {"omission", reason}};
        return Json{{"kind", operation}, {"edits", Json::array()}, {"omission", reason}};
    };
    if (operation == "references" && !source.parseErrors.empty())
        return unqualified("References require a complete authored syntax tree");
    if (!target)
    {
        if (operation == "references")
            return {{"kind", operation}, {"locations", Json::array()}, {"omittedTargets", Json::array()}};
        return unqualified("This symbol has no qualified lexical local/import namespace identity");
    }
    if (generatedSpan(projection, entry, target->binding) || generatedSpan(projection, entry, target->selection))
        return unqualified("Generated binding has no exact authored rename/reference span");

    if (operation == "prepare-rename")
    {
        if (!source.parseErrors.empty())
            return unqualified("Rename requires valid source syntax");
        collector.add(entry, target->selection);
        if (collector.locations.size() != 1)
            return unqualified("Symbol selection has no exact authored location");
        return {{"kind", operation}, {"target", collector.locations.at(0)}, {"placeholder", target->name}};
    }

    const bool rename = operation == "rename";
    const bool includeDeclaration = rename || query.value("includeDeclaration", false);
    std::string replacement;
    if (rename)
    {
        if (!source.parseErrors.empty())
            return unqualified("Rename requires valid source syntax");
        replacement = query.at("newName").get<std::string>();
        if (!validRenameIdentifier(replacement))
            return unqualified("Invalid Luau replacement identifier");
        if (replacement == target->name)
            return {{"kind", operation}, {"edits", Json::array()}, {"oldName", target->name}};
        RenameConflictVisitor conflicts{*target, replacement, cancellation};
        source.root->visit(&conflicts);
        if (conflicts.conflict)
            return unqualified("Replacement name already occurs in the affected source");
    }

    if (includeDeclaration)
        collector.add(entry, target->binding);

    // These are the very same AST lexical binding/namespace facts consumed
    // by target erasure and already owned by the adapter. A generated
    // contract-only occurrence is not an authored edit; only copied ranges
    // participate, while an ambiguous authored namespace blocks rename.
    const Json binding = span(target->binding);
    for (const auto& use : facts.at("valueUses"))
    {
        if (cancellation->requested())
            return unqualified("Request cancelled");
        if (use.at("binding") == binding)
        {
            const auto location = readEditorSpan(use.at("use"));
            if (!generatedSpan(projection, entry, location))
                collector.add(entry, location);
        }
    }
    for (const auto& use : facts.at("typeUses"))
    {
        if (cancellation->requested())
            return unqualified("Request cancelled");
        const auto location = readEditorSpan(use.at("use"));
        if (generatedSpan(projection, entry, location))
            continue;
        if (use.contains("binding") && use.at("binding") == binding)
            collector.add(entry, location);
        else if (!use.contains("binding") && use.at("namespace") == target->name)
        {
            if (rename)
                return unqualified("A type namespace occurrence has ambiguous upstream binding identity");
            collector.omit(entry, "A type namespace occurrence has ambiguous upstream binding identity");
        }
    }

    if (!rename)
        return std::move(collector).finish(operation);

    if (!collector.omissions.empty())
        return unqualified("At least one occurrence has no exact authored replacement range");
    Json edits = Json::array();
    for (const auto& location : collector.locations)
        edits.push_back({{"location", location}, {"newText", replacement}});
    return {{"kind", operation}, {"edits", std::move(edits)}, {"oldName", target->name}};
}
} // namespace tua_editor
