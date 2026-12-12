// Structural source facts from the pinned upstream parser. No type checking,
// inference, project execution, or filesystem resolution occurs in this tool.
#include <Luau/Allocator.h>
#include <Luau/Ast.h>
#include <Luau/Parser.h>
#include <nlohmann/json.hpp>

#include <iostream>
#include <iterator>
#include <string>
#include <string_view>

using namespace Luau;
using Json = nlohmann::json;

namespace
{
Json span(const Location& location)
{
    return {{"start", {location.begin.line, location.begin.column}}, {"end", {location.end.line, location.end.column}}};
}

const AstExprIndexName* globalLoveMember(AstExpr* expression)
{
    const auto member = expression->as<AstExprIndexName>();
    if (!member || member->op != '.')
        return nullptr;
    const auto global = member->expr->as<AstExprGlobal>();
    return global && std::string_view(global->name.value) == "love" ? member : nullptr;
}

struct Facts : AstVisitor
{
    Json callbacks = Json::array();
    Json inlineShaders = Json::array();

    void callback(AstExpr* target, AstExprFunction* function, const Location& statement, bool declaration)
    {
        const auto member = globalLoveMember(target);
        if (!member || function->self)
            return;
        Json parameters = Json::array();
        for (AstLocal* argument : function->args)
        {
            parameters.push_back({
                {"name", argument->name.value},
                {"span", span(argument->location)},
                {"annotated", argument->annotation != nullptr},
            });
        }
        callbacks.push_back({
            {"member", member->index.value},
            {"nameSpan", span(target->location)},
            {"statementSpan", span(statement)},
            {"declaration", declaration},
            {"parameters", parameters},
            {"vararg", function->vararg},
        });
    }

    bool visit(AstStatFunction* node) override
    {
        callback(node->name, node->func, node->location, true);
        return true;
    }

    bool visit(AstStatAssign* node) override
    {
        if (node->vars.size == node->values.size)
        {
            for (size_t index = 0; index < node->vars.size; ++index)
            {
                if (auto function = node->values.data[index]->as<AstExprFunction>())
                    callback(node->vars.data[index], function, node->location, false);
            }
        }
        return true;
    }

    bool visit(AstExprCall* node) override
    {
        const auto make = node->func->as<AstExprIndexName>();
        if (!make || make->op != '.' || std::string_view(make->index.value) != "newShader" || node->self || node->args.size != 1)
            return true;
        const auto graphics = globalLoveMember(make->expr);
        if (!graphics || std::string_view(graphics->index.value) != "graphics")
            return true;
        const auto literal = node->args.data[0]->as<AstExprConstantString>();
        if (!literal || literal->quoteStyle != AstExprConstantString::QuotedRaw)
            return true;
        inlineShaders.push_back({
            {"callSpan", span(node->location)},
            {"literalSpan", span(literal->location)},
            {"value", std::string(literal->value.data, literal->value.size)},
        });
        return true;
    }
};
} // namespace

int main()
{
    const std::string source(std::istreambuf_iterator<char>(std::cin), {});
    Allocator allocator;
    AstNameTable names(allocator);
    ParseResult result = Parser::parse(source.data(), source.size(), names, allocator, {});
    if (!result.errors.empty())
    {
        for (const ParseError& error : result.errors)
            std::cerr << error.getMessage() << '\n';
        return 1;
    }
    Facts facts;
    result.root->visit(&facts);
    std::cout << Json{{"callbacks", facts.callbacks}, {"inlineShaders", facts.inlineShaders}}.dump() << '\n';
}
