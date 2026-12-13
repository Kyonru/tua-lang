#pragma once

#include <Luau/Ast.h>

#include <map>
#include <set>
#include <string>
#include <utility>
#include <vector>

namespace tua_table_operations
{
using namespace Luau;

enum class Operation { Length, Ipairs, Table };

struct Finding
{
    Location span;
    Operation operation;
    std::string message;
};

inline const AstExpr* ungroup(const AstExpr* expr)
{
    while (const auto group = expr->as<AstExprGroup>())
        expr = group->expr;
    return expr;
}

// Luau can add an array indexer while checking ipairs(record). For a local
// initialized by one named-field literal, any use outside the two operations
// below invalidates the proof that the runtime table has no array part.
struct Visitor : AstVisitor
{
    struct Record
    {
        bool otherUse = false;
        std::vector<Finding> operations;
    };

    std::map<const AstLocal*, Record> records;
    std::set<const AstExprLocal*> operationUses;
    std::vector<Finding> findings;

    bool visit(AstStatLocal* node) override
    {
        for (size_t i = 0; i < node->vars.size && i < node->values.size; ++i)
        {
            const auto var = node->vars.data[i];
            if (var->annotation)
                continue;
            const auto table = ungroup(node->values.data[i])->as<AstExprTable>();
            if (!table || !table->items.size)
                continue;
            bool namedFields = true;
            for (size_t field = 0; field < table->items.size; ++field)
                namedFields = namedFields && table->items.data[field].kind == AstExprTable::Item::Record;
            if (namedFields)
                records.try_emplace(var);
        }
        return true;
    }

    bool visit(AstExprLocal* node) override
    {
        if (auto record = records.find(node->local); record != records.end() && !operationUses.count(node))
            record->second.otherUse = true;
        return true;
    }

    void checkRecord(const AstExpr* expression, const Location& span, Operation operation)
    {
        const auto local = ungroup(expression)->as<AstExprLocal>();
        if (!local)
            return;
        if (auto record = records.find(local->local); record != records.end())
        {
            operationUses.insert(local);
            record->second.operations.push_back(
                {span, operation, operation == Operation::Length
                    ? "Using '#' on a table without an array part is likely a bug"
                    : "Using 'ipairs' on a table without an array part is likely a bug"});
        }
    }

    bool visit(AstExprUnary* node) override
    {
        if (node->op == AstExprUnary::Len)
            checkRecord(node->expr, node->location, Operation::Length);
        return true;
    }

    static bool groupedLengthOf(const AstExpr* expression, const AstExpr* candidate)
    {
        const auto len = expression->as<AstExprUnary>();
        if (!len || len->op != AstExprUnary::Len || !len->expr->is<AstExprGroup>())
            return false;
        const auto table = ungroup(candidate)->as<AstExprLocal>();
        const auto operand = ungroup(len->expr)->as<AstExprLocal>();
        return table && operand && table->local == operand->local;
    }

    bool visit(AstExprCall* node) override
    {
        if (!node->self && node->args.size == 1)
            if (const auto global = node->func->as<AstExprGlobal>(); global && global->name == "ipairs")
                checkRecord(node->args.data[0], node->location, Operation::Ipairs);

        if (node->self || node->args.size < 2)
            return true;
        const auto member = node->func->as<AstExprIndexName>();
        const auto table = member ? member->expr->as<AstExprGlobal>() : nullptr;
        if (!table || table->name != "table")
            return true;
        const auto first = node->args.data[0];
        const auto index = node->args.data[1];
        if (member->index == "insert" && node->args.size >= 3 && groupedLengthOf(index, first))
        {
            findings.push_back({index->location, Operation::Table, "table.insert will insert the value before the last element, which is likely a bug; consider removing the second argument or wrap it in parentheses to silence"});
            return true;
        }
        const auto binary = index->as<AstExprBinary>();
        if (!binary || !groupedLengthOf(binary->left, first))
            return true;
        const auto one = binary->right->as<AstExprConstantNumber>();
        if (!one || one->value != 1)
            return true;
        if (member->index == "insert" && node->args.size >= 3 && binary->op == AstExprBinary::Add)
            findings.push_back({index->location, Operation::Table, "table.insert will append the value to the table; consider removing the second argument for efficiency"});
        if (member->index == "remove" && binary->op == AstExprBinary::Sub)
            findings.push_back({index->location, Operation::Table, "table.remove will remove the value before the last element, which is likely a bug; consider removing the second argument or wrap it in parentheses to silence"});
        return true;
    }
};

inline std::vector<Finding> collect(AstStatBlock& root)
{
    Visitor visitor;
    root.visit(&visitor);
    for (const auto& [_, record] : visitor.records)
        if (!record.otherUse)
            visitor.findings.insert(visitor.findings.end(), record.operations.begin(), record.operations.end());
    return std::move(visitor.findings);
}
}
