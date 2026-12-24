#pragma once

#include <Luau/Ast.h>
#include <cmath>
#include <map>
#include <optional>
#include <set>
#include <sstream>
#include <string>
#include <vector>

// Retain only findings from direct calls, during the existing authored AST walk.
namespace tua_layout
{
using namespace Luau;
struct Finding
{
    Location location;
    std::string message;
};

inline std::optional<double> number(const AstExpr* expression)
{
    if (const auto value = expression->as<AstExprConstantNumber>())
        return value->value;
    if (const auto unary = expression->as<AstExprUnary>(); unary && unary->op == AstExprUnary::Minus)
        if (const auto value = unary->expr->as<AstExprConstantNumber>())
            return -value->value;
    return std::nullopt;
}

using Fields = std::map<std::string, const AstExprTable::Item*>;

inline std::optional<Fields> literalFields(const AstExprTable& table)
{
    if (table.items.size > 128)
        return std::nullopt;
    Fields fields;
    for (const auto& item : table.items)
    {
        const auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr;
        if (!key || item.kind != AstExprTable::Item::Record || key->value.size > 128 ||
            !fields.emplace(std::string(key->value.data, key->value.size), &item).second)
            return std::nullopt; // Computed or repeated keys may replace earlier values.
    }
    return fields;
}

inline std::optional<Finding> axisError(const Fields& fields, const std::string& axis)
{
    const auto literal = [&](const std::string& key) {
        return fields.count(key) ? number(fields.at(key)->value) : std::nullopt;
    };
    const auto key = axis == "Width" ? "width" : "height";
    const auto fixed = literal(key), low = literal("min" + axis), high = literal("max" + axis);
    if ((fixed && *fixed < 0) || (low && *low < 0) || (high && *high < 0))
    {
        const auto field = fixed && *fixed < 0 ? std::string(key) : low && *low < 0 ? "min" + axis : "max" + axis;
        return Finding{fields.at(field)->key->location, field + " cannot be negative"};
    }
    if (low && high && *low > *high)
    {
        std::ostringstream description;
        description << "min" << axis << " " << *low << " exceeds max" << axis << " " << *high;
        return Finding{fields.at("min" + axis)->key->location, description.str()};
    }
    if (!fixed || ((!low || *fixed >= *low) && (!high || *fixed <= *high)))
        return std::nullopt;
    std::ostringstream description;
    description << "fixed " << key << " " << *fixed;
    if (low && *fixed < *low)
        description << " is below min" << axis << " " << *low;
    else
        description << " exceeds max" << axis << " " << *high;
    return Finding{fields.at(key)->key->location, description.str()};
}

// Type-check the receiver separately. A user object may also have setWidth.
inline std::optional<Finding> invalidSetter(const AstExprCall& call)
{
    if (!call.self || call.args.size == 0 || call.args.size > 3)
        return std::nullopt;
    const auto member = call.func->as<AstExprIndexName>();
    if (!member)
        return std::nullopt;
    if (member->index == "setConstraints" && call.args.size == 1)
    {
        const auto table = call.args.data[0]->as<AstExprTable>();
        const auto fields = table ? literalFields(*table) : std::nullopt;
        if (!fields)
            return std::nullopt;
        if (auto error = axisError(*fields, "Width"))
            return error;
        return axisError(*fields, "Height");
    }
    if ((member->index == "setPadding" || member->index == "setGap") && call.args.size == 1)
    {
        if (const auto value = number(call.args.data[0]); value && *value < 0)
            return Finding{call.args.data[0]->location, "must be nonnegative"};
        return std::nullopt;
    }
    if (member->index != "setWidth" && member->index != "setHeight")
        return std::nullopt;
    const auto fixed = number(call.args.data[0]);
    const auto minimum = call.args.size > 1 ? number(call.args.data[1]) : std::nullopt;
    const auto maximum = call.args.size > 2 ? number(call.args.data[2]) : std::nullopt;
    if ((fixed && *fixed < 0) || (minimum && *minimum < 0) || (maximum && *maximum < 0))
        return Finding{call.location, "sizes and limits must be nonnegative"};
    if (minimum && maximum && *minimum > *maximum)
        return Finding{call.location, "minimum exceeds maximum"};
    if (fixed && minimum && *fixed < *minimum)
        return Finding{call.location, "fixed value is below the minimum (second argument)"};
    if (fixed && maximum && *fixed > *maximum)
        return Finding{call.location, "fixed value exceeds the maximum (third argument)"};
    return std::nullopt;
}

inline void check(const AstExprCall& call, std::vector<Finding>& findings)
{
    if (call.self || call.args.size != 1 || findings.size() >= 128)
        return;
    const auto member = call.func->as<AstExprIndexName>();
    const auto global = member ? member->expr->as<AstExprGlobal>() : nullptr;
    if (!global || global->name != "Layout")
        return;
    const std::string kind(member->index.value);
    const auto arg = call.args.data[0];
    if (kind == "fill")
    {
        if (auto weight = number(arg); weight && *weight <= 0)
            findings.push_back({arg->location, "Layout.fill needs a positive weight"});
        return;
    }
    static const std::set<std::string> constructors{"box", "row", "column", "stack", "wrap", "grid", "fan", "arc"};
    const auto table = arg->as<AstExprTable>();
    if (!table || !constructors.count(kind))
        return;
    const auto options = literalFields(*table);
    if (!options)
        return;
    const auto& fields = *options;
    static const std::set<std::string> common{"width", "height", "minWidth", "maxWidth", "minHeight",
        "maxHeight", "padding", "anchor", "visible"};
    static const std::set<std::string> fan{"spacing", "curve", "tilt", "spread", "lift"};
    static const std::map<std::string, std::string> fixes{
        {"widht", "width"}, {"heigth", "height"}, {"pading", "padding"}, {"spacing", "gap"}};
    const bool supportsGap = kind == "row" || kind == "column" || kind == "wrap" || kind == "grid";
    const bool virtualGroup = kind == "grid" || kind == "arc" || kind == "fan";
    const auto report = [&](const std::string& key, const std::string& message) {
        if (findings.size() < 128)
            findings.push_back({fields.at(key)->key->location, "Layout." + kind + " " + message});
    };
    for (const auto& [key, item] : fields)
    {
        const bool known = common.count(key) || (kind == "box" ? key == "measure" :
            key == "children" || key == "gap" || key == "align") ||
            (virtualGroup && key == "count") ||
            (kind == "grid" && (key == "cellWidth" || key == "cellHeight")) ||
            ((kind == "arc" || kind == "fan") && (key == "itemWidth" || key == "itemHeight")) ||
            (kind == "arc" && (key == "radius" || key == "startAngle" || key == "sweep")) ||
            (kind == "fan" && fan.count(key));
        if (!known)
        {
            std::string reason = "does not support `" + key + "`";
            if (kind == "box" && key == "align")
                reason += ". Groups align their children. Use anchor on a box";
            else if (auto fix = fixes.find(key); fix != fixes.end() && !fields.count(fix->second)
                && (key != "spacing" || supportsGap))
                reason += ". Use `" + fix->second + "`";
            report(key, reason);
        }
        else if (auto value = number(item->value))
        {
            if ((key == "cellWidth" || key == "cellHeight") && *value <= 0)
                report(key, key + " must be positive");
            else if (key == "count" && (*value < 0 || std::floor(*value) != *value))
                report(key, "count must be a nonnegative integer");
            else if (key == "sweep" && std::abs(*value) > 2 * std::acos(-1.0))
                report(key, "sweep exceeds one turn (2π radians)");
            else if (*value < 0 && (key == "padding" || key == "gap" || key == "radius" ||
                         key == "itemWidth" || key == "itemHeight" || (fan.count(key) && key != "tilt")))
                report(key, key + " cannot be negative");
        }
    }
    if (virtualGroup && fields.count("count") && fields.count("children") &&
        number(fields.at("count")->value) && fields.at("children")->value->is<AstExprTable>())
        report("count", "takes either a virtual count or retained children. Remove one.");
    for (const std::string axis : {"Width", "Height"})
        if (auto error = axisError(fields, axis); error && findings.size() < 128)
            findings.push_back({error->location, "Layout." + kind + " " + error->message});
}
} // namespace tua_layout
