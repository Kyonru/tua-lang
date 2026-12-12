#pragma once

#include <Luau/Ast.h>

#include <optional>
#include <string>
#include <utility>

namespace tua_source
{
using namespace Luau;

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
} // namespace tua_source
