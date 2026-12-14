#pragma once

// Opt-in checks over authored Luau syntax. None of these rules needs
// inferred types or evaluates an expression.
#include "authored_expression.hpp"
#include <Luau/Cancellation.h>
#include <cstdint>
#include <vector>

namespace tua_optional_lints
{
using namespace Luau;

struct Options
{
    uint64_t maxCyclomaticComplexity = 0;
    bool divideByZero = false;
    bool almostSwapped = false;
    bool mixedTables = false;

    bool operator==(const Options& other) const
    {
        return maxCyclomaticComplexity == other.maxCyclomaticComplexity &&
            divideByZero == other.divideByZero && almostSwapped == other.almostSwapped &&
            mixedTables == other.mixedTables;
    }
    explicit operator bool() const
    {
        return maxCyclomaticComplexity || divideByZero || almostSwapped || mixedTables;
    }
};

struct Finding
{
    Location location;
    const char* code;
    std::string message;
};

inline const AstExpr* unwrap(const AstExpr* expression)
{
    while (const auto assertion = tua_source::ungroup(expression)->as<AstExprTypeAssertion>())
        expression = assertion->expr;
    return tua_source::ungroup(expression);
}

inline bool literalZero(const AstExpr* expression)
{
    while (auto unary = unwrap(expression)->as<AstExprUnary>())
    {
        if (unary->op != AstExprUnary::Minus)
            return false;
        expression = unary->expr;
    }
    const auto number = unwrap(expression)->as<AstExprConstantNumber>();
    return number && number->value == 0;
}

inline bool bareSlot(const AstExpr& expression)
{
    return expression.is<AstExprLocal>() || expression.is<AstExprGlobal>();
}

constexpr size_t maxFindings = 256;

struct Visitor : AstVisitor
{
    const Options& options;
    FrontendCancellationToken& cancellation;
    std::vector<Finding> findings;
    std::vector<uint64_t> complexity;
    bool limited = false;

    Visitor(const Options& options, FrontendCancellationToken& cancellation)
        : options(options), cancellation(cancellation) {}

    bool visit(AstNode*) override { return !cancellation.requested(); }
    bool visit(AstType*) override { return false; }

    void add(Location location, const char* code, std::string message)
    {
        if (findings.size() == maxFindings)
        {
            limited = true;
            return;
        }
        findings.push_back({location, code, std::move(message)});
    }

    void decision()
    {
        if (!complexity.empty())
            ++complexity.back();
    }

    bool visit(AstExprFunction* function) override
    {
        if (cancellation.requested())
            return false;
        if (!options.maxCyclomaticComplexity)
            return true;
        complexity.push_back(1);
        function->body->visit(this);
        const auto count = complexity.back();
        complexity.pop_back();
        if (count > options.maxCyclomaticComplexity)
            add(function->argLocation.value_or(function->location), "TuaHighCyclomaticComplexity",
                "function cyclomatic complexity is " + std::to_string(count) +
                ", exceeding the configured maximum of " + std::to_string(options.maxCyclomaticComplexity));
        return false;
    }

    bool branch()
    {
        decision();
        return !cancellation.requested();
    }

    bool visit(AstStatIf*) override { return branch(); }
    bool visit(AstStatWhile*) override { return branch(); }
    bool visit(AstStatRepeat*) override { return branch(); }
    bool visit(AstStatFor*) override { return branch(); }
    bool visit(AstStatForIn*) override { return branch(); }
    bool visit(AstExprIfElse*) override { return branch(); }

    bool visit(AstExprBinary* expression) override
    {
        if (cancellation.requested())
            return false;
        if (expression->op == AstExprBinary::And || expression->op == AstExprBinary::Or)
            decision();
        if (options.divideByZero && (expression->op == AstExprBinary::Div || expression->op == AstExprBinary::FloorDiv) &&
            literalZero(expression->right) && !literalZero(expression->left))
            add(expression->location, "TuaDivideByZero",
                "division by a literal zero is non-idiomatic and target-dependent; use an explicit infinity or handle zero before dividing");
        return true;
    }

    bool visit(AstExprTable* table) override
    {
        if (cancellation.requested())
            return false;
        if (options.mixedTables)
        {
            bool list = false;
            bool keyed = false;
            for (const auto& item : table->items)
            {
                list |= item.kind == AstExprTable::Item::List;
                keyed |= item.kind != AstExprTable::Item::List;
            }
            if (list && keyed)
                add(table->location, "TuaMixedTable",
                    "table literal mixes sequential entries with keyed fields");
        }
        return true;
    }

    bool visit(AstStatBlock* block) override
    {
        if (cancellation.requested())
            return false;
        if (options.almostSwapped)
            for (size_t i = 1; i < block->body.size; ++i)
            {
                if (cancellation.requested())
                    return false;
                const auto first = block->body.data[i - 1]->as<AstStatAssign>();
                const auto second = block->body.data[i]->as<AstStatAssign>();
                if (!first || !second || first->vars.size != 1 || first->values.size != 1 ||
                    second->vars.size != 1 || second->values.size != 1)
                    continue;
                const auto left = first->vars.data[0];
                const auto right = second->vars.data[0];
                if (!bareSlot(*left) || !bareSlot(*right) || tua_source::sameNamedSlot(left, right) ||
                    !tua_source::sameNamedSlot(left, unwrap(second->values.data[0])) ||
                    !tua_source::sameNamedSlot(right, unwrap(first->values.data[0])))
                    continue;
                const auto firstName = *tua_source::fieldPath(left);
                const auto secondName = *tua_source::fieldPath(right);
                if (firstName.size() + secondName.size() > 1024)
                {
                    add(second->location, "TuaAlmostSwapped", "sequential assignments reuse an overwritten value");
                    continue;
                }
                add(second->location, "TuaAlmostSwapped",
                    "`" + firstName + " = " + secondName + "` followed by `" + secondName + " = " + firstName +
                    "` reuses the overwritten value; use `" + firstName + ", " + secondName + " = " + secondName +
                    ", " + firstName + "` to swap");
            }
        return true;
    }
};
}
