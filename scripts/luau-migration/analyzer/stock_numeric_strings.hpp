#pragma once

#include <Luau/Ast.h>
#include <string_view>
#include <vector>

namespace tua_stock_numeric_strings
{
using namespace Luau;

inline bool decimal(std::string_view value)
{
    constexpr std::string_view whitespace = " \t\r\n\v\f";
    const auto start = value.find_first_not_of(whitespace);
    if (start == std::string_view::npos)
        return false;
    value = value.substr(start, value.find_last_not_of(whitespace) - start + 1);
    size_t at = 0;
    const auto takeSign = [&] {
        if (at < value.size() && (value[at] == '+' || value[at] == '-'))
            ++at;
    };
    const auto takeDigits = [&] {
        const size_t first = at;
        while (at < value.size() && value[at] >= '0' && value[at] <= '9')
            ++at;
        return at != first;
    };
    takeSign();
    bool mantissa = takeDigits();
    if (at < value.size() && value[at] == '.')
    {
        ++at;
        mantissa = takeDigits() || mantissa;
    }
    if (!mantissa)
        return false;
    if (at < value.size() && (value[at] == 'e' || value[at] == 'E'))
    {
        ++at;
        takeSign();
        if (!takeDigits())
            return false;
    }
    return at == value.size();
}

inline const AstExpr* ungroup(const AstExpr* expression)
{
    while (const auto group = expression->as<AstExprGroup>())
        expression = group->expr;
    return expression;
}

inline const AstExprConstantString* numericString(const AstExpr* expression)
{
    const auto literal = expression->as<AstExprConstantString>();
    return literal && decimal({literal->value.data, literal->value.size}) ? literal : nullptr;
}

inline void collect(const AstExprUnary& expression, std::vector<Location>& locations)
{
    if (expression.op == AstExprUnary::Minus)
        if (const auto literal = numericString(ungroup(expression.expr)))
            locations.push_back(literal->location);
}

inline void collect(const AstExprBinary& expression, std::vector<Location>& locations)
{
    switch (expression.op)
    {
    case AstExprBinary::Add:
    case AstExprBinary::Sub:
    case AstExprBinary::Mul:
    case AstExprBinary::Div:
    case AstExprBinary::Mod:
    case AstExprBinary::Pow:
        break;
    default:
        return;
    }
    const auto left = ungroup(expression.left);
    const auto right = ungroup(expression.right);
    const auto leftString = numericString(left);
    const auto rightString = numericString(right);
    // An object operand can invoke a metamethod with the original string.
    // Both operands must be independently qualified primitive constants.
    if (leftString && (rightString || right->is<AstExprConstantNumber>()))
        locations.push_back(leftString->location);
    if (rightString && (leftString || left->is<AstExprConstantNumber>()))
        locations.push_back(rightString->location);
}
} // namespace tua_stock_numeric_strings
