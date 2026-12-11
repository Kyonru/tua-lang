#pragma once

// Static previews of actual checked host constructors. These projections
// never execute game callbacks, simulate runtime state, or infer ordinary
// expressions. Computed BehaviorTree nodes and dynamic state configs keep
// the documented static boundary.
#include "state_machine_magic.hpp"
#include "behavior_magic.hpp"
#include "asset_magic.hpp"

namespace tua_game_inspector
{
using namespace Luau;
using tua_assets::Json;
using tua_assets::span;
using tua_assets::staticExpression;

inline const tua_behavior::Builder* behaviorBuilder(const Module& module, const AstExprCall& call)
{
    if (const auto type = module.astOriginalCallTypes.find(call.func))
        if (auto fn = get<FunctionType>(follow(*type)); fn && fn->magic)
            return dynamic_cast<const tua_behavior::Builder*>(fn->magic.get());
    return nullptr;
}

inline bool rootMethod(const Module& module, const AstExprCall& call)
{
    if (const auto type = module.astOriginalCallTypes.find(call.func))
        if (auto fn = get<FunctionType>(follow(*type)); fn && fn->magic)
            return dynamic_cast<const tua_behavior::RootMethod*>(fn->magic.get()) != nullptr;
    return false;
}

inline bool stateConstructor(const Module& module, const AstExprCall& call)
{
    if (const auto type = module.astOriginalCallTypes.find(call.func))
        return tua_state_machine::constructorHook(*type) != nullptr;
    return false;
}

inline std::optional<std::string> literal(AstExpr* expression)
{
    if (!expression)
        return std::nullopt;
    if (auto string = staticExpression(expression)->as<AstExprConstantString>())
    {
        std::string value(string->value.data, string->value.size);
        try { (void)Json(value).dump(); return value; }
        catch (const Json::type_error&) {}
    }
    return std::nullopt;
}

inline Json stateMachine(const AstStatLocal& declaration, const AstExprCall& call)
{
    auto config = tua_state_machine::options(call);
    if (!config)
        return nullptr; // documented computed-config boundary
    const auto spec = tua_state_machine::Spec::read(*config);
    if (spec.exceeded)
        return nullptr;
    const auto initialExpression = tua_state_machine::field(config, "initial");
    std::string initial = "none";
    if (initialExpression && !staticExpression(initialExpression)->is<AstExprConstantNil>())
        initial = literal(initialExpression).value_or("<dynamic>");
    Json states = Json::array();
    for (const auto& [name, location] : spec.states)
    {
        // Invalid Lua byte names cannot be public JSON text. The checker
        // still owns the source diagnostic; never change the decoded name.
        try { (void)Json(name).dump(); }
        catch (const Json::type_error&) { return nullptr; }
        states.push_back({{"name", name}, {"initial", name == initial}, {"span", span(location)}});
    }
    Json transitions = Json::array();
    if (auto events = tua_state_machine::tableExpr(tua_state_machine::field(config, "events")))
        for (const auto& item : events->items)
        {
            auto event = tua_state_machine::tableExpr(item.value);
            auto nameExpression = tua_state_machine::field(event, "name");
            const auto name = literal(nameExpression);
            const auto to = literal(tua_state_machine::field(event, "to"));
            if (!event || !name || !to)
                continue;
            Json from = Json::array();
            bool wildcard = false;
            auto add = [&](AstExpr* expression) {
                if (auto value = literal(expression))
                {
                    if (*value == "*") wildcard = true;
                    else from.push_back(*value);
                }
            };
            auto source = tua_state_machine::field(event, "from");
            if (auto list = tua_state_machine::tableExpr(source))
                for (const auto& item : list->items)
                    add(item.value);
            else
                add(source);
            transitions.push_back({{"event", *name}, {"from", std::move(from)}, {"wildcardFrom", wildcard}, {"to", *to},
                {"span", span(event->location)}, {"eventSpan", span(nameExpression->location)}});
        }
    return {{"name", declaration.vars.data[0]->name.value}, {"span", span(declaration.location)},
        {"nameSpan", span(declaration.vars.data[0]->location)}, {"initial", initial},
        {"states", std::move(states)}, {"transitions", std::move(transitions)}};
}

inline Json captureStateMachines(const SourceModule& source, const Module& module)
{
    bool present = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
        if (tua_state_machine::constructorHook(type)) { present = true; break; }
    if (!present)
        return Json::array();
    struct Visitor final : AstVisitor
    {
        const Module& module;
        Json result = Json::array();
        size_t remaining = 131072;
        explicit Visitor(const Module& module) : module(module) {}
        bool visit(AstNode*) override { if (!remaining) return false; --remaining; return true; }
        bool visit(AstType*) override { return false; }
        bool visit(AstStatLocal* declaration) override
        {
            if (!visit(static_cast<AstNode*>(declaration)))
                return false;
            if (declaration->vars.size == 1 && declaration->values.size == 1)
                if (auto call = staticExpression(declaration->values.data[0])->as<AstExprCall>();
                    call && stateConstructor(module, *call))
                {
                    auto inspection = stateMachine(*declaration, *call);
                    if (!inspection.is_null())
                        result.push_back(std::move(inspection));
                }
            return true;
        }
    } visitor(module);
    source.root->visit(&visitor);
    return visitor.result;
}

struct TreeCapture
{
    const Module& module;
    size_t remaining = 1000;
    bool truncated = false;

    Json node(const AstExpr* expression, size_t depth = 0)
    {
        if (!expression)
            return nullptr;
        if (!remaining)
        {
            truncated = true;
            return nullptr;
        }
        --remaining;
        const auto location = expression->location;
        Json result{{"kind", "dynamic"}, {"span", span(location)}, {"children", Json::array()}};
        if (depth >= 64)
        {
            truncated = true;
            return result;
        }
        const auto call = staticExpression(expression)->as<AstExprCall>();
        const auto builder = call ? behaviorBuilder(module, *call) : nullptr;
        if (!builder || builder->kind == tua_behavior::Kind::Definition || call->self)
            return result;
        const auto kind = builder->kind;
        result["kind"] = kind == tua_behavior::Kind::Repeat ? "repeatN" : tua_behavior::kindName(kind);
        auto add = [&](const AstExpr* child) {
            auto value = node(child, depth + 1);
            if (!value.is_null())
                result["children"].push_back(std::move(value));
        };
        if (tua_behavior::composite(kind) && call->args.size)
        {
            if (auto list = staticExpression(call->args.data[0])->as<AstExprTable>())
            {
                for (const auto& item : list->items)
                {
                    if (!remaining)
                    {
                        truncated = true;
                        break;
                    }
                    if (item.kind == AstExprTable::Item::List)
                        add(item.value);
                }
            }
            else
                add(call->args.data[0]);
        }
        else if (kind == tua_behavior::Kind::Invert && call->args.size)
            add(call->args.data[0]);
        else if (kind == tua_behavior::Kind::Repeat && call->args.size > 1)
            add(call->args.data[1]);
        return result;
    }
};

inline Json captureBehaviorTrees(const SourceModule& source, const Module& module)
{
    using tua_behavior::Kind;
    Json result = Json::array();
    std::map<const AstLocal*, size_t> trees;
    auto treeBinding = [&](const AstExpr* expression) -> std::optional<size_t> {
        if (expression)
            if (auto local = staticExpression(expression)->as<AstExprLocal>())
                if (const auto found = trees.find(local->local); found != trees.end())
                    return found->second;
        return std::nullopt;
    };
    size_t budget = 131072;
    // Match the documented top-level static definition/setRoot preview.
    // Actual local binding identity prevents shadowing/reassignment from
    // modifying a different declaration's source graph.
    for (auto statement : source.root->body)
    {
        if (!budget--)
            break;
        if (auto local = statement->as<AstStatLocal>(); local && local->vars.size == 1 && local->values.size == 1)
        {
            auto expression = local->values.data[0];
            auto call = staticExpression(expression)->as<AstExprCall>();
            auto builder = call ? behaviorBuilder(module, *call) : nullptr;
            if (builder && builder->kind == Kind::Definition && !call->self)
            {
                TreeCapture capture{module};
                auto root = capture.node(call->args.size ? call->args.data[0] : nullptr);
                trees[local->vars.data[0]] = result.size();
                result.push_back({{"name", local->vars.data[0]->name.value}, {"span", span(local->location)},
                    {"nameSpan", span(local->vars.data[0]->location)}, {"root", std::move(root)},
                    {"truncated", capture.truncated}});
            }
            else if (auto alias = treeBinding(expression))
                trees[local->vars.data[0]] = *alias;
        }
        else if (auto assign = statement->as<AstStatAssign>())
        {
            // Assignment is ordinary Lua; no attempt to simulate control
            // flow. A written binding can no longer authorize setRoot on
            // its old definition.
            for (auto target : assign->vars)
                if (auto local = target->as<AstExprLocal>())
                    trees.erase(local->local);
        }
        else if (auto expression = statement->as<AstStatExpr>())
            if (auto call = staticExpression(expression->expr)->as<AstExprCall>(); call && rootMethod(module, *call))
            {
                const AstExpr* receiver = nullptr;
                const size_t rootIndex = call->self ? 0 : 1;
                if (call->self)
                {
                    if (auto method = call->func->as<AstExprIndexName>())
                        receiver = method->expr;
                }
                else if (call->args.size)
                    receiver = call->args.data[0];
                if (auto tree = treeBinding(receiver); tree && call->args.size > rootIndex)
                {
                    TreeCapture capture{module};
                    result[*tree]["root"] = capture.node(call->args.data[rootIndex]);
                    result[*tree]["truncated"] = capture.truncated;
                }
            }
    }
    return result;
}
inline Json capture(const SourceModule& source, const Module& module)
{
    auto trees = captureBehaviorTrees(source, module);
    // Flatten the native tree for the owned JSON boundary; preserve the
    // existing 64-level preview limit without exceeding the transport's
    // recursive JSON decoder limit (two nested containers per node).
    for (auto& tree : trees)
    {
        auto root = std::move(tree["root"]);
        Json nodes = Json::array();
        const auto flatten = [&](auto&& self, Json node) -> size_t {
            const size_t index = nodes.size();
            auto children = std::move(node["children"]);
            node["children"] = Json::array();
            nodes.push_back(std::move(node));
            for (auto& child : children)
            {
                auto childIndex = self(self, std::move(child));
                nodes[index]["children"].push_back(childIndex);
            }
            return index;
        };
        tree["root"] = root.is_null() ? Json(nullptr) : Json(flatten(flatten, std::move(root)));
        tree["nodes"] = std::move(nodes);
    }
    return {{"stateMachines", captureStateMachines(source, module)}, {"behaviorTrees", std::move(trees)}};
}

template<typename Mapping>
inline void remap(Json& facts, const Mapping& mapping)
{
    for (auto& machine : facts.at("stateMachines"))
    {
        for (const auto* key : {"span", "nameSpan"})
            machine[key] = mapping.remap(machine.at(key));
        for (auto& state : machine.at("states"))
            state["span"] = mapping.remap(state.at("span"));
        for (auto& transition : machine.at("transitions"))
            for (const auto* key : {"span", "eventSpan"})
                transition[key] = mapping.remap(transition.at(key));
    }
    for (auto& tree : facts.at("behaviorTrees"))
    {
        for (const auto* key : {"span", "nameSpan"})
            tree[key] = mapping.remap(tree.at(key));
        for (auto& node : tree.at("nodes"))
            node["span"] = mapping.remap(node.at("span"));
    }
}
} // namespace tua_game_inspector
