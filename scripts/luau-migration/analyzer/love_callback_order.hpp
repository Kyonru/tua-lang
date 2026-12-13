#pragma once

#include <Luau/Ast.h>
#include <Luau/Cancellation.h>

#include <algorithm>
#include <array>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace tua_love
{
inline constexpr std::array<std::string_view, 3> coreCallbacks = {"load", "update", "draw"};

inline std::vector<std::pair<Luau::Location, std::string>> callbackOrder(const Luau::AstStatBlock& root)
{
    using namespace Luau;
    std::vector<size_t> seen;
    std::vector<std::pair<Location, std::string>> result;

    const auto add = [&](const AstExpr* target) {
        const auto* field = target->as<AstExprIndexName>();
        const auto* receiver = field && field->op == '.' ? field->expr->as<AstExprGlobal>() : nullptr;
        if (!receiver || receiver->name != "love")
            return;
        auto callback = std::find(coreCallbacks.begin(), coreCallbacks.end(), field->index.value);
        if (callback == coreCallbacks.end())
            return;
        const size_t rank = callback - coreCallbacks.begin();
        // Reinstalling a callback preserves the position of its first definition.
        if (std::find(seen.begin(), seen.end(), rank) != seen.end())
            return;
        auto earlier = std::find_if(seen.begin(), seen.end(), [=](size_t previous) { return previous > rank; });
        if (earlier != seen.end())
            result.emplace_back(target->location, "`love." + std::string(*callback) + "` is defined after `love." +
                std::string(coreCallbacks[*earlier]) + "`; define LÖVE callbacks in the order they run: `love.load`, `love.update`, `love.draw`");
        seen.push_back(rank);
    };

    // Only direct definitions set the order. Scene changes can replace a
    // callback at any time, so nested assignments are irrelevant here.
    for (auto* statement : root.body)
    {
        if (auto* function = statement->as<AstStatFunction>())
            add(function->name);
        else if (auto* assignment = statement->as<AstStatAssign>())
            for (auto* target : assignment->vars)
                add(target);
        if (seen.size() == coreCallbacks.size())
            break;
    }
    return result;
}

struct CoreCallbackWrites : Luau::AstVisitor
{
    explicit CoreCallbackWrites(Luau::FrontendCancellationToken& cancellation) : cancellation(cancellation) {}

    Luau::FrontendCancellationToken& cancellation;
    std::array<bool, coreCallbacks.size()> present{};
    bool qualified = true;
    size_t visited = 0;

    static bool love(const Luau::AstExpr* expression)
    {
        const auto global = expression->as<Luau::AstExprGlobal>();
        return global && global->name == "love";
    }

    static std::optional<size_t> coreCallback(const Luau::AstExpr* target)
    {
        using namespace Luau;
        std::string_view name;
        if (const auto field = target->as<AstExprIndexName>(); field && love(field->expr))
            name = field->index.value;
        else if (const auto field = target->as<AstExprIndexExpr>(); field && love(field->expr))
            if (const auto key = field->index->as<AstExprConstantString>())
                name = {key->value.data, key->value.size};
        const auto callback = std::find(coreCallbacks.begin(), coreCallbacks.end(), name);
        if (callback == coreCallbacks.end())
            return std::nullopt;
        return callback - coreCallbacks.begin();
    }

    void record(const Luau::AstExpr* target)
    {
        using namespace Luau;
        if (const auto index = coreCallback(target))
            present[*index] = true;
        else if (const auto field = target->as<AstExprIndexExpr>(); field && love(field->expr) &&
            !field->index->is<AstExprConstantString>())
            qualified = false;
        else if (love(target))
            qualified = false;
    }

    bool visit(Luau::AstNode*) override
    {
        qualified = qualified && ++visited <= 100000 && !cancellation.requested();
        return qualified;
    }

    bool visit(Luau::AstStatFunction* function) override
    {
        record(function->name);
        return visit(static_cast<Luau::AstNode*>(function));
    }

    bool visit(Luau::AstStatAssign* assignment) override
    {
        for (const auto target : assignment->vars)
            record(target);
        return visit(static_cast<Luau::AstNode*>(assignment));
    }

    bool visit(Luau::AstStatCompoundAssign* assignment) override
    {
        record(assignment->var);
        return visit(static_cast<Luau::AstNode*>(assignment));
    }
};

struct MissingCoreCallback
{
    std::string_view name;
    std::optional<Luau::Position> before;
};

inline std::vector<MissingCoreCallback> missingCoreCallbacks(Luau::AstStatBlock& root,
    Luau::FrontendCancellationToken& cancellation)
{
    using namespace Luau;
    std::array<std::optional<Position>, coreCallbacks.size()> firstDeclarations;
    for (const auto statement : root.body)
    {
        if (statement->is<AstStatReturn>())
            return {};
        if (const auto local = statement->as<AstStatLocal>())
            for (const auto variable : local->vars)
                if (variable->name == "love")
                    return {};
        if (const auto function = statement->as<AstStatLocalFunction>(); function && function->name->name == "love")
            return {};
        const auto record = [&](const AstExpr* target) {
            if (const auto index = CoreCallbackWrites::coreCallback(target); index && !firstDeclarations[*index])
                firstDeclarations[*index] = statement->location.begin;
        };
        if (const auto function = statement->as<AstStatFunction>())
            record(function->name);
        else if (const auto assignment = statement->as<AstStatAssign>())
            for (const auto target : assignment->vars)
                record(target);
    }
    CoreCallbackWrites writes(cancellation);
    root.visit(&writes);
    if (!writes.qualified)
        return {};
    std::vector<MissingCoreCallback> missing;
    for (size_t index = 0; index < coreCallbacks.size(); ++index)
    {
        if (writes.present[index])
            continue;
        std::optional<Position> before;
        for (auto next = firstDeclarations.begin() + index + 1; next != firstDeclarations.end(); ++next)
            if (*next && (!before || **next < *before))
                before = *next;
        if (before && std::any_of(firstDeclarations.begin(), firstDeclarations.begin() + index,
            [&](const auto& prior) { return prior && *prior >= *before; }))
            continue;
        missing.push_back({coreCallbacks[index], before});
    }
    return missing;
}
} // namespace tua_love
