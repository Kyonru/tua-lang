#pragma once

// Host path suggestions use the shared VFS/module resolver, not native disk
// traversal. The upstream autocomplete ancestry and actual require tag own
// the context, source token, lexical shadowing and erased type syntax.
#include "editor_completion.hpp"
#include <Luau/BuiltinDefinitions.h>

namespace tua_editor
{
inline std::optional<Json> requireCompletionContext(const Module& module, const AutocompleteResult& result,
    Position cursor, const IndexedEditorSource& view, const Json& facts)
{
    const auto& ancestry = result.ancestry;
    if (ancestry.size() < 2)
        return std::nullopt;
    auto token = ancestry.back();
    auto call = ancestry[ancestry.size() - 2]->as<AstExprCall>();
    auto global = call ? call->func->as<AstExprGlobal>() : nullptr;
    if (!global || call->self || global->name != "require" ||
        call->args.size != 1 || call->args.data[0] != token)
        return std::nullopt;
    auto type = module.astTypes.find(call->func);
    if (!type || !hasTag(follow(*type), kRequireTagName))
        return std::nullopt;
    if (facts.contains("projectGlobalWrites"))
        for (const auto& write : facts.at("projectGlobalWrites"))
            if (write == "require" || write == "_G.require" || write == "_G")
                return std::nullopt;

    const auto constant = token->as<AstExprConstantString>();
    if (!constant && !token->is<AstExprError>())
        return std::nullopt;
    if (constant && constant->quoteStyle != AstExprConstantString::QuotedSimple &&
        constant->quoteStyle != AstExprConstantString::QuotedSingle)
        return std::nullopt;
    const auto spelling = view.spelling(token->location);
    if (spelling.empty() || (spelling.front() != '"' && spelling.front() != '\'') ||
        token->location.begin.line != token->location.end.line)
        return std::nullopt;
    const bool closed = constant && spelling.size() >= 2 && spelling.back() == spelling.front();
    if (!closed)
    {
        // Upstream recovery owns the broken expression. Confirm its exact
        // bytes are one unterminated quoted token, never infer a require from
        // arbitrary comment/text containing "require(".
        if (!token->is<AstExprError>())
            return std::nullopt;
        Allocator allocator;
        AstNameTable names(allocator);
        Lexer lexer(spelling.data(), spelling.size(), names);
        const auto& lexeme = lexer.next();
        if (lexeme.type != Lexeme::BrokenString ||
            lexeme.location.begin != Position(0, 0) ||
            lexeme.location.end != Position(0, unsigned(spelling.size())))
            return std::nullopt;
    }
    const auto beginOffset = view.analysis.offset(token->location.begin);
    const auto cursorOffset = view.analysis.offset(cursor);
    if (!beginOffset || !cursorOffset || *cursorOffset <= *beginOffset)
        return std::nullopt;
    const size_t count = *cursorOffset - *beginOffset;
    if (count > spelling.size() - (closed ? 1 : 0))
        return std::nullopt;
    std::string prefix(spelling.substr(1, count - 1));
    // Decode exactly the authored partial literal using Luau's own Lexer.
    // Invalid/incomplete escapes and non-UTF8 paths cannot be mapped to a
    // different module identity.
    if (!Lexer::fixupQuotedString(prefix) || prefix.size() > 4096 ||
        prefix.find('\0') != std::string::npos || prefix.find_first_of("\r\n") != std::string::npos)
        return std::nullopt;
    try { (void)Json(prefix).dump(); }
    catch (const Json::type_error&) { return std::nullopt; }
    const auto actual = view.exact(token->location);
    if (!actual)
        return std::nullopt;
    const bool typeOnly = std::any_of(ancestry.begin(), ancestry.end(),
        [](AstNode* node) { return node->is<AstTypeTypeof>(); });
    return Json{{"prefix",std::move(prefix)},{"replace",span(*actual)},
        {"quote",spelling.front() == '"' ? "double" : "single"},
        {"closed",closed},{"typeOnly",typeOnly}};
}

inline std::optional<Json> ownedRequireCompletionContext(const Module& module, const AutocompleteResult& result,
    const ModuleName& entry, Position cursor, const Json& request,
    const tua_domain_spike::ProjectionMapping& projection, const Json& facts)
{
    if (request.value("sourceRoles",Json::object()).value(entry,"authored") != "authored")
        return std::nullopt;
    const auto text = request.at("sources").at(entry).get<std::string>();
    const auto mapped = projection.modules.find(entry);
    const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
    IndexedEditorSource view{text,mapping};
    return requireCompletionContext(module,result,cursor,view,facts);
}
} // namespace tua_editor
