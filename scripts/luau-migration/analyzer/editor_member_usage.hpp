#pragma once

// Lexical usage is an editor ranking signal, never a semantic identity or
// source of a completion candidate. Reuse the upstream AST require scan and
// autocomplete ancestry; no second parser/checker or project execution.
#include "editor_source_index.hpp"
#include <Luau/AutocompleteTypes.h>

namespace tua_editor
{
constexpr size_t maxMemberUsageSites = 8192;
constexpr size_t maxMemberUsageName = 256;

struct MemberUsageToken
{
    std::string name;
    Location location;
};

inline std::optional<MemberUsageToken> memberUsageToken(AstName name, Location location)
{
    if (!name.value)
        return std::nullopt;
    std::string text(name.value);
    const auto letter = [](unsigned char c) {
        return c == '_' || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z');
    };
    if (text.empty() || text.size() > maxMemberUsageName || !letter(text.front()) ||
        text.find(tua_domain_spike::prefix) != std::string::npos ||
        !std::all_of(text.begin(), text.end(), [&](unsigned char c) { return letter(c) || (c >= '0' && c <= '9'); }))
        return std::nullopt;
    return MemberUsageToken{std::move(text), location};
}

inline const AstExpr* memberUsageUngroup(const AstExpr* expression)
{
    while (expression)
    {
        const auto group = expression->as<AstExprGroup>();
        if (!group)
            break;
        expression = group->expr;
    }
    return expression;
}

inline std::optional<MemberUsageToken> memberUsageReceiver(const AstExpr* expression)
{
    expression = memberUsageUngroup(expression);
    if (!expression)
        return std::nullopt;
    if (const auto local = expression->as<AstExprLocal>())
        return memberUsageToken(local->local->name, local->location);
    if (const auto global = expression->as<AstExprGlobal>())
        return memberUsageToken(global->name, global->location);
    if (const auto index = expression->as<AstExprIndexName>())
        return memberUsageToken(index->index, index->indexLocation);
    return std::nullopt;
}

inline Json memberUsageTokenJson(const MemberUsageToken& token)
{
    return {{"name", token.name}, {"span", span(token.location)}};
}

struct MemberUsageScan
{
    Json uses = Json::array();
    bool limited = false;
    EditorLineIndex source;

    explicit MemberUsageScan(const std::string& text) : source(text) {}

    bool exact(const MemberUsageToken& token) const
    {
        const auto begin = source.offset(token.location.begin);
        const auto end = source.offset(token.location.end);
        return begin && end && *end >= *begin &&
            std::string_view(source.text).substr(*begin, *end - *begin) == token.name;
    }
    // A callee's property node is visited next by the same upstream AST walk.
    // Keep its identity only for the actual call count, not guessed text.
    std::set<const AstExprIndexName*> calls;

    void noteCall(const AstExprCall* call)
    {
        if (limited)
            return;
        const auto function = memberUsageUngroup(call->func);
        if (const auto index = function ? function->as<AstExprIndexName>() : nullptr)
        {
            if (calls.size() == maxMemberUsageSites)
            {
                limited = true;
                uses.clear();
                calls.clear();
                return;
            }
            calls.insert(index);
        }
    }

    void noteMember(const AstExprIndexName* index, bool assignmentValue)
    {
        if (limited)
            return;
        const bool call = calls.erase(index) != 0;
        const auto token = memberUsageToken(index->index, index->indexLocation);
        if (!token || !exact(*token))
            return;
        if (uses.size() >= maxMemberUsageSites)
        {
            limited = true;
            uses.clear();
            calls.clear();
            return;
        }
        Json use{{"member", memberUsageTokenJson(*token)}, {"call", call}};
        if (assignmentValue)
            use["assignmentValue"] = true;
        if (auto receiver = memberUsageReceiver(index->expr); receiver && exact(*receiver))
            use["receiver"] = memberUsageTokenJson(*receiver);
        uses.push_back(std::move(use));
    }
};

inline std::optional<Json> memberUsageContext(const AutocompleteResult& result,
    const IndexedEditorSource& source, Position cursor)
{
    const auto node = result.ancestry.empty() ? nullptr : result.ancestry.back();
    const auto index = node ? node->as<AstExprIndexName>() : nullptr;
    if (!index || (index->op != '.' && index->op != ':') ||
        !(index->opPosition < cursor))
        return std::nullopt;
    // The pinned recovery parser puts the absent member's error token on
    // the next line. The actual operator node still owns this cursor;
    // map only the authored operator and optional same-line whitespace.
    const bool recovered = index->index == "%error-id%";
    const Position end = recovered ? cursor : index->indexLocation.end;
    const Location access(index->opPosition, end);
    const auto spelling = source.spelling(access);
    if (cursor > end || spelling.empty() || spelling.front() != index->op ||
        access.begin.line != access.end.line ||
        (recovered && spelling.substr(1).find_first_not_of(" \t") != std::string_view::npos))
        return std::nullopt;
    const auto real = source.exact(access);
    if (!real)
        return std::nullopt;
    Json context{{"span", span(*real)}};
    if (auto receiver = memberUsageReceiver(index->expr))
        if (source.spelling(receiver->location) == receiver->name)
            if (const auto authored = source.exact(receiver->location))
            {
                receiver->location = *authored;
                context["receiver"] = memberUsageTokenJson(*receiver);
            }
    return context;
}
} // namespace tua_editor
