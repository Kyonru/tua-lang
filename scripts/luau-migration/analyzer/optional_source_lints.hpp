#pragma once

// Opt-in checks over authored Luau syntax. Returned functions are
// identified using the checked module's own return pack.
#include "authored_expression.hpp"
#include "local_write_lints.hpp"
#include <Luau/AstQuery.h>
#include <Luau/Cancellation.h>
#include <Luau/Module.h>
#include <algorithm>
#include <cstdint>
#include <map>
#include <set>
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
    bool uncalledLocalFunctions = false;
    bool unusedAssignments = false;

    bool operator==(const Options& other) const
    {
        return maxCyclomaticComplexity == other.maxCyclomaticComplexity &&
            divideByZero == other.divideByZero && almostSwapped == other.almostSwapped &&
            mixedTables == other.mixedTables && uncalledLocalFunctions == other.uncalledLocalFunctions &&
            unusedAssignments == other.unusedAssignments;
    }
    bool syntaxRules() const
    {
        return maxCyclomaticComplexity || divideByZero || almostSwapped || mixedTables || uncalledLocalFunctions;
    }
    explicit operator bool() const { return syntaxRules() || unusedAssignments; }
};

struct Finding
{
    Location location;
    const char* code;
    std::string message;
};

struct UncalledFunction
{
    Location nameLocation;
    std::string name;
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
    struct LocalFunctionUse
    {
        bool referenced = false;
        bool called = false;
    };

    const Options& options;
    FrontendCancellationToken& cancellation;
    std::vector<Finding> findings;
    std::vector<uint64_t> complexity;
    std::map<const AstLocal*, LocalFunctionUse> localFunctions;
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

    bool visit(AstStatLocalFunction* function) override
    {
        if (cancellation.requested())
            return false;
        if (options.uncalledLocalFunctions && function->name->name.value[0] != '_')
            localFunctions.try_emplace(function->name);
        return true;
    }

    bool visit(AstExprLocal* local) override
    {
        if (auto function = localFunctions.find(local->local); function != localFunctions.end())
            function->second.referenced = true;
        return !cancellation.requested();
    }

    bool visit(AstExprCall* call) override
    {
        if (options.uncalledLocalFunctions)
            if (const auto local = unwrap(call->func)->as<AstExprLocal>())
                if (auto function = localFunctions.find(local->local); function != localFunctions.end())
                    function->second.called = true;
        return !cancellation.requested();
    }

    bool visit(AstStatAssign* statement) override
    {
        if (cancellation.requested())
            return false;
        if (!options.uncalledLocalFunctions)
            return true;
        for (const auto target : statement->vars)
            if (!target->is<AstExprLocal>())
                target->visit(this);
        for (const auto value : statement->values)
            value->visit(this);
        return false;
    }

    bool visit(AstStatFunction* statement) override
    {
        if (cancellation.requested())
            return false;
        if (!options.uncalledLocalFunctions)
            return true;
        if (!statement->name->is<AstExprLocal>())
            statement->name->visit(this);
        statement->func->visit(this);
        return false;
    }

    std::vector<UncalledFunction> uncalled()
    {
        std::vector<const AstLocal*> candidates;
        for (const auto& [function, use] : localFunctions)
            if (use.referenced && !use.called)
                candidates.push_back(function);
        std::sort(candidates.begin(), candidates.end(), [](const AstLocal* left, const AstLocal* right) {
            return left->location.begin < right->location.begin;
        });
        if (candidates.size() > maxFindings)
        {
            candidates.resize(maxFindings);
            limited = true;
        }
        std::vector<UncalledFunction> result;
        for (const auto candidate : candidates)
            result.push_back({candidate->location, candidate->name.value});
        return result;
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

using FunctionLocations = std::set<std::pair<Position, Position>>;

// The public return pack can merge differently shaped exit paths. Keep the
// checked expression types from each authored module return as well. Skip
// ordinary expression and function bodies when finding those returns.
struct ReturnValues : AstVisitor
{
    const Module& module;
    FrontendCancellationToken& cancellation;
    std::vector<TypeId> types;
    size_t statements = 0;
    bool complete = true;

    ReturnValues(const Module& module, FrontendCancellationToken& cancellation)
        : module(module), cancellation(cancellation)
    {
    }

    bool visit(AstNode*) override { return false; }
    bool visit(AstStatIf*) override { return true; }
    bool visit(AstStatWhile*) override { return true; }
    bool visit(AstStatRepeat*) override { return true; }
    bool visit(AstStatFor*) override { return true; }
    bool visit(AstStatForIn*) override { return true; }

    bool visit(AstStatBlock* block) override
    {
        for (const auto statement : block->body)
        {
            if (++statements > 16384 || cancellation.requested())
                complete = false;
            if (!complete)
                break;
            statement->visit(this);
        }
        return false;
    }

    bool visit(AstStatReturn* statement) override
    {
        for (size_t index = 0; index < statement->list.size; ++index)
        {
            const auto value = statement->list.data[index];
            const auto pack = module.astTypePacks.find(value);
            if (pack && index + 1 == statement->list.size)
            {
                auto [head, tail] = flatten(*pack);
                if (tail)
                    complete = false;
                types.insert(types.end(), head.begin(), head.end());
            }
            else if (const auto type = module.astTypes.find(value))
                types.push_back(*type);
            else if (pack)
            {
                if (const auto type = first(*pack))
                    types.push_back(*type);
            }
            else
                complete = false;
            if (types.size() > 4096 || !complete || cancellation.requested())
            {
                complete = false;
                break;
            }
        }
        return false;
    }
};

template<typename AuthoredLocation>
std::optional<FunctionLocations> returnedFunctionLocations(const Module& module, const SourceModule& source, AuthoredLocation authored,
    FrontendCancellationToken& cancellation)
{
    FunctionLocations result;
    if (!module.returnType)
        return result;
    // A rejected return can be absent from the inferred export pack. An
    // unrelated error elsewhere in the file does not invalidate that pack.
    if (module.errors.size() > 512)
        return std::nullopt;
    for (const auto& error : module.errors)
    {
        if (cancellation.requested())
            return std::nullopt;
        if (error.moduleName != module.name)
            continue;
        for (const auto node : findAstAncestryOfPosition(source, error.location.begin, true))
        {
            if (node->is<AstExprFunction>())
                break;
            if (node->is<AstStatReturn>())
                return std::nullopt;
        }
    }
    ReturnValues returned(module, cancellation);
    source.root->visit(&returned);
    if (!returned.complete)
        return std::nullopt;
    auto& pending = returned.types;
    std::set<TypeId> visited;
    while (!pending.empty())
    {
        if (cancellation.requested() || pending.size() + visited.size() > 4096)
            return std::nullopt;
        const auto type = follow(pending.back());
        pending.pop_back();
        if (!visited.insert(type).second)
            continue;
        if (get<AnyType>(type) || get<UnknownType>(type) || get<ErrorType>(type) ||
            get<FreeType>(type) || get<GenericType>(type) || get<BlockedType>(type) ||
            get<PendingExpansionType>(type) || get<TypeFunctionInstanceType>(type))
            return std::nullopt;
        if (const auto function = get<FunctionType>(type))
        {
            if (!function->definition)
                return std::nullopt;
            if (function->definition->definitionModuleName == module.name)
                if (const auto location = authored(function->definition->originalNameLocation))
                    result.emplace(location->begin, location->end);
        }
        else if (const auto table = get<TableType>(type))
        {
            for (const auto& [_, property] : table->props)
                if (property.readTy)
                    pending.push_back(*property.readTy);
            if (table->indexer)
                pending.push_back(table->indexer->indexResultType);
        }
        else if (const auto metatable = get<MetatableType>(type))
        {
            pending.push_back(metatable->table);
            pending.push_back(metatable->metatable);
        }
        else if (const auto either = get<UnionType>(type))
            pending.insert(pending.end(), either->options.begin(), either->options.end());
        else if (const auto both = get<IntersectionType>(type))
            pending.insert(pending.end(), both->parts.begin(), both->parts.end());
    }
    return result;
}
}
