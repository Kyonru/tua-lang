#pragma once

// Source-owned static geometry and inspector projection for the actual
// spriteSheet constructor. All syntax comes from the retained Luau AST;
// no authored expression is executed, reparsed or generally inferred.
#include "sprite_magic.hpp"

namespace tua_sprite
{
inline AstExpr* unwrappedStatic(AstExpr* expression)
{
    if (!expression)
        return nullptr;
    while (true)
    {
        expression = unwrapGroup(expression);
        if (auto assertion = expression->as<AstExprTypeAssertion>())
            expression = assertion->expr;
        else
            return expression;
    }
}

// One bounded source pass, not a whole-module scan per nested local.
struct PreviewOwnedTables final : AstVisitor
{
    struct Binding { AstExprTable* initializer = nullptr; size_t references = 0; };
    std::map<AstLocal*, Binding> bindings;
    size_t remaining = 131072;

    explicit PreviewOwnedTables(AstStatBlock* root) { root->visit(this); }
    bool visit(AstNode*) override { if (!remaining) return false; --remaining; return true; }

    bool visit(AstStatLocal* statement) override
    {
        if (!visit(static_cast<AstNode*>(statement)))
            return false;
        if (statement->vars.size == 1 && statement->values.size == 1)
            if (auto table = tableExpr(unwrappedStatic(statement->values.data[0])))
                bindings[statement->vars.data[0]].initializer = table;
        return true;
    }

    bool visit(AstExprLocal* expression) override
    {
        if (!visit(static_cast<AstNode*>(expression)))
            return false;
        ++bindings[expression->local].references;
        return true;
    }

    AstExprTable* table(AstExpr* expression) const
    {
        if (auto direct = tableExpr(expression))
            return direct;
        if (remaining)
            if (auto local = expression->as<AstExprLocal>())
                if (const auto found = bindings.find(local->local); found != bindings.end() && found->second.references == 1)
                    return found->second.initializer;
        return nullptr;
    }
};

struct PreviewCapture
{
    const PreviewOwnedTables& owned;
    size_t remaining = 8192;
    bool truncated = false;

    Json node(AstExpr* expression, size_t depth = 0, bool resolveOwned = true)
    {
        // expressionSpan preserves the authored use even when its uniquely
        // owned local table supplies a separate source declaration span.
        const Location expressionSpan = expression->location;
        auto value = unwrappedStatic(expression);
        Json result{{"span", span(value->location)}, {"expressionSpan", span(expressionSpan)}};
        if (!remaining || depth >= 32)
        {
            truncated = true;
            result["kind"] = "unqualified";
            return result;
        }
        --remaining;
        if (auto table = resolveOwned ? owned.table(value) : tableExpr(value))
        {
            result["kind"] = "table";
            result["span"] = span(table->location);
            result["items"] = Json::array();
            for (const auto& item : table->items)
            {
                if (!remaining)
                {
                    truncated = true;
                    break;
                }
                Json entry{{"value", node(item.value, depth + 1)}};
                if (item.key)
                    entry["key"] = node(item.key, depth + 1, false);
                result["items"].push_back(std::move(entry));
            }
        }
        else if (auto string = literal(value))
        {
            try
            {
                (void)Json(*string).dump();
                result["kind"] = "string";
                result["value"] = std::move(*string);
            }
            catch (const Json::type_error&)
            {
                result["kind"] = "bytes";
            }
        }
        else if (auto number = tua_input::numberLiteral(value))
        {
            if (std::isfinite(*number))
            {
                result["kind"] = "number";
                result["value"] = *number;
            }
            else
                result["kind"] = "nonfinite-number";
        }
        else if (const auto boolean = value->as<AstExprConstantBool>())
        {
            result["kind"] = "boolean";
            result["value"] = boolean->value;
        }
        else if (value->is<AstExprConstantNil>())
            result["kind"] = "nil";
        else
            result["kind"] = "expression";
        return result;
    }
};

inline Json previewFacts(const SourceModule& source, const Module& module)
{
    bool present = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
        if (constructorHook(type)) { present = true; break; }
    if (!present)
        return Json::array();

    struct Visitor final : AstVisitor
    {
        const Module& module;
        const PreviewOwnedTables& owned;
        Json output = Json::array();
        std::map<AstExprCall*, AstLocal*> names;
        size_t remaining = 131072;
        size_t configBudget = 8192;
        Visitor(const Module& module, const PreviewOwnedTables& owned) : module(module), owned(owned) {}

        bool visit(AstNode*) override { if (!remaining) return false; --remaining; return true; }
        bool visit(AstType*) override { return false; }

        bool visit(AstStatLocal* statement) override
        {
            if (!visit(static_cast<AstNode*>(statement)))
                return false;
            for (size_t i = 0; i < statement->vars.size && i < statement->values.size; ++i)
                if (auto expression = unwrappedStatic(statement->values.data[i]))
                    if (auto call = expression->as<AstExprCall>())
                        names.emplace(call, statement->vars.data[i]);
            return true;
        }

        bool visit(AstExprCall* call) override
        {
            if (!visit(static_cast<AstNode*>(call)))
                return false;
            const auto original = module.astOriginalCallTypes.find(call->func);
            if (!original || !constructorHook(*original) || call->self || call->args.size != 1)
                return true;
            auto argument = call->args.data[0];
            if (!owned.table(unwrappedStatic(argument)))
                return true; // no source-static geometry, never guess a preview
            const auto name = names.find(call);
            PreviewCapture capture{owned, configBudget};
            auto config = capture.node(argument);
            configBudget = capture.remaining;
            output.push_back({
                {"callSpan", span(call->location)}, {"nameSpan", span(name == names.end() ? call->func->location : name->second->location)},
                {"name", name == names.end() ? "spriteSheet" : std::string(name->second->name.value)},
                {"config", std::move(config)}, {"truncated", capture.truncated},
            });
            return true;
        }
    };
    const PreviewOwnedTables owned(module.root);
    Visitor visitor(module, owned);
    source.root->visit(&visitor);
    return visitor.output;
}

// Generic asset facts derive from the very same checked Sprite config model,
// including the image span. This lets inventory, hover, navigation, rename
// and asset refresh share the existing model rather than treating raw field
// spelling as a loader.
inline Json imageLoaders(const Json& previews)
{
    Json result = Json::array();
    for (const auto& preview : previews)
    {
        const auto& config = preview.at("config");
        if (config.value("kind", "") != std::string("table"))
            continue;
        const Json* image = nullptr;
        for (const auto& item : config.at("items"))
            if (item.contains("key") && item.at("key").value("kind", "") == std::string("string") &&
                item.at("key").value("value", "") == std::string("image"))
                image = &item.at("value"); // actual last authored field
        if (!image)
            continue;
        const auto kind = image->value("kind", std::string{});
        if (kind != "string" && kind != "bytes")
            continue;
        result.push_back({{"kind", "image"}, {"literal", kind == "string" ? image->at("value") : Json(nullptr)},
            {"span", image->at("span")}, {"callSpan", preview.at("callSpan")}, {"invalidUtf8", kind == "bytes"}});
    }
    return result;
}
} // namespace tua_sprite
