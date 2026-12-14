#pragma once

// Indexed exact source coordinates for dense editor facts. Source line lookup
// and copied domain-projection interval lookup must not rescan entire files
// for every semantic token.
#include "editor_intelligence.hpp"

namespace tua_editor
{
struct EditorLineIndex
{
    const std::string& text;
    std::vector<size_t> starts{0};

    explicit EditorLineIndex(const std::string& text) : text(text)
    {
        for (size_t i = 0; i < text.size(); ++i)
            if (text[i] == '\n')
                starts.push_back(i + 1);
    }

    std::optional<size_t> offset(Position position) const
    {
        if (position.line >= starts.size())
            return std::nullopt;
        const size_t start = starts[position.line];
        size_t end = position.line + 1 < starts.size() ? starts[position.line + 1] - 1 : text.size();
        if (end > start && text[end - 1] == '\r')
            --end;
        if (position.column > end - start)
            return std::nullopt;
        const size_t at = start + position.column;
        return tua_domain_spike::boundary(text, at) ? std::optional<size_t>(at) : std::nullopt;
    }

    std::optional<Position> position(size_t offset) const
    {
        if (!tua_domain_spike::boundary(text, offset))
            return std::nullopt;
        const auto line = std::upper_bound(starts.begin(), starts.end(), offset) - starts.begin() - 1;
        const Position position{unsigned(line), unsigned(offset - starts[line])};
        return this->offset(position) == offset ? std::optional<Position>(position) : std::nullopt;
    }
};

struct IndexedEditorSource
{
    struct Copied
    {
        size_t projectedBegin;
        size_t projectedEnd;
        size_t authoredBegin;
    };
    EditorLineIndex analysis;
    EditorLineIndex authored;
    std::vector<Copied> copies;

    IndexedEditorSource(const std::string& text, const tua_domain_spike::ProjectedSource* mapping)
        : analysis(text), authored(mapping ? mapping->original : text)
    {
        size_t original = 0, projected = 0;
        if (mapping)
            for (const auto& edit : mapping->edits)
            {
                if (edit.begin > original)
                    copies.push_back({projected, projected + edit.begin - original, original});
                projected += edit.begin - original + edit.replacement.size();
                original = edit.end;
            }
        if (original < authored.text.size())
            copies.push_back({projected, projected + authored.text.size() - original, original});
    }

    std::optional<Location> exact(const Location& location) const
    {
        const auto start = analysis.offset(location.begin);
        const auto end = analysis.offset(location.end);
        if (!start || !end || *end <= *start)
            return std::nullopt;
        auto found = std::upper_bound(copies.begin(), copies.end(), *start,
            [](size_t offset, const Copied& interval) { return offset < interval.projectedBegin; });
        if (found == copies.begin())
            return std::nullopt;
        --found;
        if (*start < found->projectedBegin || *end > found->projectedEnd)
            return std::nullopt;
        const auto first = authored.position(found->authoredBegin + *start - found->projectedBegin);
        const auto last = authored.position(found->authoredBegin + *end - found->projectedBegin);
        if (!first || !last)
            return std::nullopt;
        return Location(*first, *last);
    }

    std::string_view spelling(const Location& location) const
    {
        const auto start = analysis.offset(location.begin);
        const auto end = analysis.offset(location.end);
        if (!start || !end || *end <= *start)
            return {};
        return std::string_view(analysis.text).substr(*start, *end - *start);
    }

    // A quoted bracket key has a semantic property token only for its exact,
    // unescaped identifier bytes. Computed expressions remain expressions.
    std::optional<Location> property(const Location& location, std::string_view name) const
    {
        const auto spelling = this->spelling(location);
        if (spelling == name)
            return location;
        if (spelling.size() == name.size() + 2 &&
            (spelling.front() == '"' || spelling.front() == '\'') &&
            spelling.front() == spelling.back() && spelling.substr(1, name.size()) == name &&
            location.begin.line == location.end.line)
            return Location(Position(location.begin.line, location.begin.column + 1),
                Position(location.end.line, location.end.column - 1));
        return std::nullopt;
    }
};
} // namespace tua_editor
