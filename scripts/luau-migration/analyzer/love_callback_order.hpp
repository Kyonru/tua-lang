#pragma once

#include <Luau/Ast.h>

#include <algorithm>
#include <array>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace tua_love
{
inline std::vector<std::pair<Luau::Location, std::string>> callbackOrder(const Luau::AstStatBlock& root)
{
    using namespace Luau;
    constexpr std::array<std::string_view, 3> order = {"load", "update", "draw"};
    std::vector<size_t> seen;
    std::vector<std::pair<Location, std::string>> result;

    const auto add = [&](const AstExpr* target) {
        const auto* field = target->as<AstExprIndexName>();
        const auto* receiver = field && field->op == '.' ? field->expr->as<AstExprGlobal>() : nullptr;
        if (!receiver || receiver->name != "love")
            return;
        auto callback = std::find(order.begin(), order.end(), field->index.value);
        if (callback == order.end())
            return;
        const size_t rank = callback - order.begin();
        // Reinstalling a callback preserves the position of its first definition.
        if (std::find(seen.begin(), seen.end(), rank) != seen.end())
            return;
        auto earlier = std::find_if(seen.begin(), seen.end(), [=](size_t previous) { return previous > rank; });
        if (earlier != seen.end())
            result.emplace_back(target->location, "`love." + std::string(*callback) + "` is defined after `love." +
                std::string(order[*earlier]) + "`; define LÖVE callbacks in the order they run: `love.load`, `love.update`, `love.draw`");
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
        if (seen.size() == order.size())
            break;
    }
    return result;
}
} // namespace tua_love
