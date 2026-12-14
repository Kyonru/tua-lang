// M1-EXT-05 structural facts from the pinned Luau AST. A parser global is a
// lexical candidate; project-global replacements are a separate production gate.
#include <Luau/Allocator.h>
#include <Luau/Ast.h>
#include <Luau/Parser.h>
#include <nlohmann/json.hpp>

#include <iostream>
#include <iterator>
#include <optional>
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

const AstExpr* record(const AstExprTable* table, const char* name)
{
    return table ? table->getRecord(name).value_or(nullptr) : nullptr;
}

std::optional<Json> stringFact(const AstExpr* expression)
{
    const auto literal = expression ? expression->as<AstExprConstantString>() : nullptr;
    if (!literal)
        return std::nullopt;
    return Json{{"value", std::string(literal->value.data, literal->value.size)}, {"span", span(literal->location)}};
}

Json parameters(const AstExprFunction* callback)
{
    Json result = Json::array();
    for (const AstLocal* argument : callback->args)
        result.push_back({{"name", argument->name.value}, {"span", span(argument->location)}, {"annotated", argument->annotation != nullptr}});
    return result;
}

struct Facts : AstVisitor
{
    Json machines = Json::array();
    Json stores = Json::array();
    Json watches = Json::array();

    void machine(const AstExprCall* call, const AstExprTable* config)
    {
        auto initial = stringFact(record(config, "initial"));
        const auto eventsExpression = record(config, "events");
        const auto events = eventsExpression ? eventsExpression->as<AstExprTable>() : nullptr;
        if (!initial || !events)
            return; // Dynamic/unknown config does not produce a specialization.
        Json transitions = Json::array();
        for (const auto& item : events->items)
        {
            if (item.kind != AstExprTable::Item::List)
                return;
            const auto event = item.value->as<AstExprTable>();
            auto name = stringFact(record(event, "name"));
            auto to = stringFact(record(event, "to"));
            const auto fromExpr = record(event, "from");
            Json from = Json::array();
            if (auto single = stringFact(fromExpr))
                from.push_back(*single);
            else if (const auto array = fromExpr ? fromExpr->as<AstExprTable>() : nullptr)
            {
                for (const auto& source : array->items)
                {
                    auto fact = stringFact(source.value);
                    if (source.kind != AstExprTable::Item::List || !fact)
                        return;
                    from.push_back(*fact);
                }
            }
            else
                return;
            if (!name || !to)
                return;
            transitions.push_back({{"name", *name}, {"to", *to}, {"from", from}});
        }

        Json callbacks = Json::array();
        if (const auto callbacksExpression = record(config, "callbacks"))
        {
            const auto table = callbacksExpression->as<AstExprTable>();
            if (!table)
                return;
            for (const auto& item : table->items)
            {
                auto name = stringFact(item.key);
                const auto callback = item.value->as<AstExprFunction>();
                if (!name || !callback || callback->vararg)
                    return;
                callbacks.push_back({{"name", *name}, {"parameters", parameters(callback)}});
            }
        }
        machines.push_back({
            {"callee", span(call->func->location)},
            {"initial", *initial},
            {"transitions", transitions},
            {"callbacks", callbacks},
        });
    }

    void store(const AstExprCall* call, const AstExprTable* initial)
    {
        Json keys = Json::array();
        for (const auto& item : initial->items)
        {
            auto key = stringFact(item.key);
            if (!key)
                return;
            keys.push_back(*key);
        }
        stores.push_back({{"callee", span(call->func->location)}, {"keys", keys}});
    }

    bool visit(AstExprCall* call) override
    {
        if (const auto global = call->func->as<AstExprGlobal>(); global && call->args.size == 1)
        {
            const auto table = call->args.data[0]->as<AstExprTable>();
            if (!table)
                return true;
            const std::string_view name = global->name.value;
            if (name == "stateMachine")
                machine(call, table);
            else if (name == "store")
                store(call, table);
        }
        if (const auto member = call->func->as<AstExprIndexName>(); member && call->self && std::string_view(member->index.value) == "watch" && call->args.size == 2)
        {
            const auto key = stringFact(call->args.data[0]);
            const auto callback = call->args.data[1]->as<AstExprFunction>();
            if (key && callback && !callback->vararg)
                watches.push_back({{"receiver", span(member->expr->location)}, {"key", *key}, {"parameters", parameters(callback)}});
        }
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
        return 1;
    Facts facts;
    result.root->visit(&facts);
    std::cout << Json{{"machines", facts.machines}, {"stores", facts.stores}, {"watches", facts.watches}}.dump() << '\n';
}
