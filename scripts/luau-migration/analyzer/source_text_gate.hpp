#pragma once

#include <Luau/Location.h>

#include <optional>
#include <string_view>

namespace tua_source_text
{
// Typed source is UTF-8 text. The upstream lexer uses a zero byte as an
// end-of-input sentinel, so accept escaped zero values in literals but never
// silently treat an authored raw zero byte as the end of a source module.
inline constexpr const char* rawZeroMessage = "Raw zero byte in source text; use a string escape for a zero value";

inline std::optional<Luau::Location> rawZero(std::string_view source)
{
    const size_t offset = source.find('\0');
    if (offset == std::string_view::npos)
        return std::nullopt;
    Luau::Position start(0, 0);
    for (size_t i = 0; i < offset; ++i)
    {
        if (source[i] == '\n')
        {
            ++start.line;
            start.column = 0;
        }
        else
            ++start.column;
    }
    return Luau::Location(start, Luau::Position(start.line, start.column + 1));
}
} // namespace tua_source_text
