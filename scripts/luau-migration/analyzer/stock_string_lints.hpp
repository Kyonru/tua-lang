#pragma once

#include <Luau/Ast.h>

#include <nlohmann/json.hpp>

#include <algorithm>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace tua_stock_string
{
using namespace Luau;
using Json = nlohmann::json;

struct Literal
{
    Location location;
    std::string bytes;
};

struct Call
{
    std::string member;
    bool global;
    std::optional<Literal> argument;
    std::optional<Literal> replacement;
};

inline const AstExpr* unwrap(const AstExpr* expression)
{
    while (expression)
    {
        if (const auto group = expression->as<AstExprGroup>())
            expression = group->expr;
        else if (const auto cast = expression->as<AstExprTypeAssertion>())
            expression = cast->expr;
        else
            break;
    }
    return expression;
}

inline std::optional<Literal> literal(const AstExpr* expression)
{
    if (expression)
        if (const auto value = unwrap(expression)->as<AstExprConstantString>())
            return Literal{expression->location, std::string(value->value.data, value->value.size)};
    return std::nullopt;
}

// This visits calls during stock preflight, which already revisits only
// changed source bytes. Global and local receivers come from the native AST.
inline std::optional<Call> capture(const AstExprCall& call)
{
    const auto index = call.func->as<AstExprIndexName>();
    if (!index)
        return std::nullopt;
    const auto receiver = unwrap(index->expr);
    const std::string_view member = index->index.value;
    if (call.self)
    {
        if (member == "format")
            if (auto argument = literal(index->expr))
                return Call{"format", false, std::move(argument), std::nullopt};
        return std::nullopt;
    }
    const auto global = receiver->as<AstExprGlobal>();
    if (!global || global->name != "string")
        return std::nullopt;
    const auto arg = [&](size_t i) { return i < call.args.size ? call.args.data[i] : nullptr; };
    if (member == "format")
    {
        if (auto argument = literal(arg(0)))
            return Call{"format", true, std::move(argument), std::nullopt};
        return std::nullopt;
    }
    if (member != "find" && member != "match" && member != "gmatch" && member != "gsub")
        return std::nullopt;
    if (member == "find" && arg(3))
    {
        const auto plain = unwrap(arg(3))->as<AstExprConstantBool>();
        if (!plain || plain->value)
            return std::nullopt;
    }
    auto argument = literal(arg(1));
    auto replacement = member == "gsub" ? literal(arg(2)) : std::nullopt;
    if (!argument && !replacement)
        return std::nullopt;
    return Call{std::string(member), true, std::move(argument), std::move(replacement)};
}

inline bool hasWrite(const Json& writes, const std::string& name)
{
    const auto found = std::lower_bound(writes.begin(), writes.end(), name);
    return found != writes.end() && *found == name;
}

template<typename Span>
Json publish(const std::vector<Call>& calls, const Json& writes, Span span)
{
    const bool replacedLibrary = hasWrite(writes, "string");
    const auto encoded = [&](const std::optional<Literal>& literal) -> Json {
        if (!literal)
            return nullptr;
        // Luau strings can contain arbitrary bytes, including a NUL or
        // non-UTF-8 escapes. Keep the decoded runtime bytes across the ABI.
        const auto& bytes = literal->bytes;
        return {{"span", span(literal->location)}, {"bytes", std::vector<uint8_t>(bytes.begin(), bytes.end())}};
    };
    Json result = Json::array();
    for (const auto& call : calls)
    {
        if (call.global && (replacedLibrary || hasWrite(writes, "string." + call.member)))
            continue;
        result.push_back({{"format", call.member == "format"}, {"argument", encoded(call.argument)},
            {"replacement", encoded(call.replacement)}});
    }
    return result;
}
} // namespace tua_stock_string
