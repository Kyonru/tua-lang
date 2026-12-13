#pragma once

#include <Luau/Ast.h>

#include <optional>
#include <string>
#include <string_view>
#include <utility>

namespace tua_source
{
using namespace Luau;

inline bool stockLuaPath(std::string_view module)
{
    return module.size() > 4 && module.substr(module.size() - 4) == ".lua";
}

inline const AstExpr* ungroup(const AstExpr* expression)
{
    while (auto group = expression->as<AstExprGroup>())
        expression = group->expr;
    return expression;
}

inline std::optional<std::string> fieldPath(const AstExpr* expression, unsigned depth = 0)
{
    if (depth == 32)
        return std::nullopt;
    expression = ungroup(expression);
    if (auto local = expression->as<AstExprLocal>())
        return local->local->name.value;
    if (auto global = expression->as<AstExprGlobal>())
        return global->name.value;
    if (auto field = expression->as<AstExprIndexName>())
        if (auto receiver = fieldPath(field->expr, depth + 1))
            return std::move(*receiver) + "." + field->index.value;
    return std::nullopt;
}

// Compare plain lexical slots without evaluating getters, calls or keys.
inline bool sameNamedSlot(const AstExpr* left, const AstExpr* right)
{
    while (const auto field = left->as<AstExprIndexName>())
    {
        const auto other = right->as<AstExprIndexName>();
        if (!other || other->index != field->index)
            return false;
        left = field->expr;
        right = other->expr;
    }
    if (const auto local = left->as<AstExprLocal>())
    {
        const auto other = right->as<AstExprLocal>();
        return other && other->local == local->local;
    }
    if (const auto global = left->as<AstExprGlobal>())
    {
        const auto other = right->as<AstExprGlobal>();
        return other && other->name == global->name;
    }
    return false;
}
} // namespace tua_source
