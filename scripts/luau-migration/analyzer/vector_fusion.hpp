#pragma once

// Qualified Vec2 optimization from actual checked upstream TypeIds. This is
// a source-backed emitter recipe, never a second expression type engine.
// Ordinary operators remain when an operand, runtime or source shape is not
// precisely eligible. All effectful table/index reads are staged in original
// evaluation order; intermediate vectors are represented by numeric pairs.
#include <Luau/Frontend.h>
#include <Luau/ToString.h>
#include "asset_magic.hpp"

#include <cmath>
#include <tuple>

namespace tua_vector_fusion
{
using namespace Luau;
using tua_assets::Json;
using tua_assets::span;

struct Constructor final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext&) override { return false; }
};

inline std::optional<TypeId> registerConstructor(GlobalTypes& globals)
{
    const auto factory = tua_ecs_spike::lookupHostBinding(globals, "vec2");
    const auto type = globals.globalScope->lookupType("Vec2");
    if (!factory || !type) return std::nullopt;
    const auto nominal = follow(type->type);
    const auto function = get<FunctionType>(follow(*factory));
    if (!get<ExternType>(nominal) || !function || function->magic)
        return std::nullopt; // older explicit feasibility definitions may be structural
    attachMagicFunction(follow(*factory), std::make_shared<Constructor>());
    return nominal;
}

struct Part
{
    Location location;
    std::optional<std::string> text;
};
using Parts = std::vector<Part>;
inline Part copy(const Location& location) { return {location, std::nullopt}; }
inline Part generated(std::string text, const Location& location) { return {location, std::move(text)}; }
inline void append(Parts& into, const Parts& from) { into.insert(into.end(), from.begin(), from.end()); }
inline bool owns(Location outer, Location inner) { return outer.begin <= inner.begin && inner.end <= outer.end; }
inline bool overlaps(Location a, Location b) { return a.begin < b.end && b.begin < a.end; }

inline Parts binary(const Parts& left, std::string_view op, const Parts& right, Location anchor)
{
    Parts result{generated("(", anchor)};
    append(result, left);
    result.push_back(generated(" " + std::string(op) + " ", anchor));
    append(result, right);
    result.push_back(generated(")", anchor));
    return result;
}

struct Pair { Parts x, y; };
inline Pair components(Parts value, Location anchor)
{
    Parts x = value, y = std::move(value);
    x.push_back(generated(".x", anchor));
    y.push_back(generated(".y", anchor));
    return {std::move(x), std::move(y)};
}
inline Pair zipped(const Pair& left, std::string_view op, const Pair& right, Location anchor)
{
    return {binary(left.x, op, right.x, anchor), binary(left.y, op, right.y, anchor)};
}
inline Pair scaled(const Pair& vector, std::string_view op, const Parts& scalar, Location anchor)
{
    return {binary(vector.x, op, scalar, anchor), binary(vector.y, op, scalar, anchor)};
}

struct AliasOrigins final : AstVisitor
{
    std::map<const AstLocal*,const AstExpr*> initializers;
    std::set<const AstLocal*> writes;
    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }
    bool visit(AstStatLocal* node) override
    {
        if (node->vars.size == 1 && node->values.size == 1)
            initializers[node->vars.data[0]] = node->values.data[0];
        return true;
    }
    void write(AstExpr* expression)
    {
        if (auto local = expression->as<AstExprLocal>()) writes.insert(local->local);
    }
    bool visit(AstStatAssign* node) override
    {
        for (auto var : node->vars) write(var);
        return true;
    }
    bool visit(AstStatCompoundAssign* node) override { write(node->var); return true; }
    bool visit(AstStatFunction* node) override { write(node->name); return true; }

    bool constructor(const AstExpr* expression, size_t depth = 0) const
    {
        if (!expression || depth > 32) return false;
        expression = tua_assets::staticExpression(expression);
        if (auto global = expression->as<AstExprGlobal>()) return global->name == "vec2";
        if (auto local = expression->as<AstExprLocal>(); local && !writes.count(local->local))
            if (const auto found = initializers.find(local->local); found != initializers.end())
                return constructor(found->second, depth + 1);
        return false;
    }
};

struct LocalCount final : AstVisitor
{
    size_t count = 0;
    bool visit(AstExprFunction*) override { return false; }
    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }
    bool visit(AstStatLocal* node) override { count += node->vars.size; return true; }
    bool visit(AstStatLocalFunction*) override { ++count; return false; }
    bool visit(AstStatFor*) override;
    bool visit(AstStatForIn*) override;
};
inline bool LocalCount::visit(AstStatFor*) { count += 4; return true; }
inline bool LocalCount::visit(AstStatForIn* node) { count += node->vars.size + 3; return true; }

class Planner final : public AstVisitor
{
public:
    const SourceModule& source;
    const Module& module;
    const TypeId vectorType;
    const TypeId numberType;
    std::string_view sourceText;
    std::string prefix = "__tua_vecfusion_";
    std::string constructor;
    AliasOrigins origins;
    std::vector<Location> comments;
    size_t availableLocals = 0;
    bool enabled = true;
    Json operations = Json::array();
    size_t capturedParts = 0;
    size_t names = 0;

    Planner(const SourceModule& source, const Module& module, TypeId vectorType, TypeId numberType, std::string_view sourceText)
        : source(source), module(module), vectorType(vectorType), numberType(numberType), sourceText(sourceText)
    {
        for (size_t attempts = 0; sourceText.find(prefix) != std::string_view::npos; ++attempts)
        {
            if (attempts >= 64) { enabled = false; return; }
            prefix.push_back('_');
        }
        constructor = fresh("ctor");
        source.root->visit(&origins);
        for (const auto& comment : source.commentLocations) comments.push_back(comment.location);
        std::sort(comments.begin(), comments.end(), [](Location a, Location b){ return a.begin < b.begin; });
        LocalCount count;
        source.root->visit(&count);
        if (count.count >= 195) enabled = false; // one module-local factory and stock compiler headroom
        availableLocals = count.count >= 185 ? 0 : std::min(size_t{64}, size_t{185} - count.count);
    }

    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }

    std::string fresh(std::string_view role)
    {
        return prefix + std::string(role) + "_" + std::to_string(++names);
    }

    bool visit(AstExprFunction* function) override
    {
        const auto outer = availableLocals;
        LocalCount count;
        function->body->visit(&count);
        count.count += function->args.size + size_t(function->self != nullptr);
        availableLocals = count.count >= 185 ? 0 : std::min(size_t{64},size_t{185} - count.count);
        function->body->visit(this);
        availableLocals = outer;
        return false;
    }

    bool isType(const AstExpr* expression, TypeId type) const
    {
        if (!expression) return false;
        if (auto grouped = expression->as<AstExprGroup>()) return isType(grouped->expr, type);
        if (auto cast = expression->as<AstExprTypeAssertion>())
            return isType(cast->expr, type); // no optimization through an unchecked assertion
        const auto actual = module.astTypes.find(expression);
        return actual && follow(*actual) == follow(type);
    }
    bool vector(const AstExpr* expression) const { return isType(expression, vectorType); }
    bool number(const AstExpr* expression) const { return isType(expression, numberType); }

    bool clean(Location range) const
    {
        // SourceModule comments are actual pinned lexer data. The later
        // syntax composition independently verifies the original source.
        const auto found = std::lower_bound(comments.begin(), comments.end(), range.begin,
            [](Location comment, Position position) { return comment.end <= position; });
        return found == comments.end() || !overlaps(range,*found);
    }

    bool arithmetic(const AstExpr* expression) const
    {
        auto inner = tua_assets::staticExpression(expression);
        return inner && (inner->is<AstExprBinary>() || inner->is<AstExprUnary>());
    }

    bool factory(const AstExprCall& call) const
    {
        if (call.self || call.args.size != 2 || call.typeArguments.size) return false;
        // A function type annotation can carry the trusted Magic of vec2
        // even when a different same-signature authored function is passed.
        // Only an actual immutable source alias of the host value may have
        // its constructor invocation elided; ordinary call types alone do
        // not prove that an arbitrary function is side-effect-free.
        if (!origins.constructor(call.func)) return false;
        auto original = module.astOriginalCallTypes.find(call.func);
        if (!original) return false;
        if (auto type = get<FunctionType>(follow(*original)); type && type->magic)
            return dynamic_cast<const Constructor*>(type->magic.get()) != nullptr;
        return false;
    }

    // Supported read chains can include nested field/index reads, but no
    // calls, arbitrary metamethod arithmetic or repeated dynamic keys.
    bool pureKey(const AstExpr* expression, size_t depth = 0) const
    {
        if (!expression || depth > 32) return false;
        auto value = tua_assets::staticExpression(expression);
        if (value->is<AstExprLocal>() || value->is<AstExprGlobal>() || value->is<AstExprConstantString>()
            || value->is<AstExprConstantNumber>() || value->is<AstExprConstantBool>() || value->is<AstExprConstantNil>()) return true;
        if (auto unary = value->as<AstExprUnary>(); unary && unary->op == AstExprUnary::Minus && number(value))
            return pureKey(unary->expr, depth + 1);
        if (auto op = value->as<AstExprBinary>(); op && number(value))
        {
            if (op->op != AstExprBinary::Add && op->op != AstExprBinary::Sub && op->op != AstExprBinary::Mul
                && op->op != AstExprBinary::Div && op->op != AstExprBinary::Mod && op->op != AstExprBinary::Pow) return false;
            return pureKey(op->left, depth + 1) && pureKey(op->right, depth + 1);
        }
        return false;
    }
    bool readChain(const AstExpr* expression, size_t depth = 0) const
    {
        if (!expression || depth > 32) return false;
        auto value = tua_assets::staticExpression(expression);
        if (value->is<AstExprLocal>() || value->is<AstExprGlobal>()) return true;
        if (auto field = value->as<AstExprIndexName>()) return readChain(field->expr, depth + 1);
        if (auto index = value->as<AstExprIndexExpr>()) return pureKey(index->index) && readChain(index->expr, depth + 1);
        return false;
    }

    struct State
    {
        Planner& planner;
        bool staged;
        Location root;
        Parts statements;
        size_t budget = 256;
        bool reads = false;
        size_t locals = 0;
        bool fits() const { return !staged || locals <= planner.availableLocals; }

        Parts variable(Parts expression, Location anchor, std::string_view role)
        {
            ++locals;
            const auto name = planner.fresh(role);
            statements.push_back(generated("local " + name + " = ", anchor));
            append(statements, expression);
            statements.push_back(generated("; ", anchor));
            return {generated(name, anchor)};
        }
        Parts evaluate(Parts expression, Location anchor, std::string_view role)
        {
            return staged ? variable(std::move(expression), anchor, role) : expression;
        }
        Pair compute(Pair expression, Location anchor)
        {
            if (!staged) return expression;
            locals += 2;
            const auto x = planner.fresh("x"), y = planner.fresh("y");
            statements.push_back(generated("local " + x + ", " + y + " = ", anchor));
            append(statements, expression.x);
            statements.push_back(generated(", ", anchor));
            append(statements, expression.y);
            statements.push_back(generated("; ", anchor));
            return {{generated(x, anchor)}, {generated(y, anchor)}};
        }
        std::optional<Parts> scalar(const AstExpr* expression)
        {
            if (!budget || !planner.number(expression)) return std::nullopt;
            --budget;
            auto value = tua_assets::staticExpression(expression);
            auto anchor = value->location;
            if (auto literal = value->as<AstExprConstantNumber>(); literal && std::isfinite(literal->value))
                return Parts{copy(anchor)};
            if (value->is<AstExprLocal>()) return evaluate({copy(anchor)}, anchor, "scalar");
            if (auto unary = value->as<AstExprUnary>(); unary && unary->op == AstExprUnary::Minus)
            {
                auto operand = scalar(unary->expr);
                if (!operand) return std::nullopt;
                Parts result{generated("-(", anchor)};
                append(result, *operand);
                result.push_back(generated(")", anchor));
                return evaluate(std::move(result), anchor, "scalar");
            }
            if (auto op = value->as<AstExprBinary>())
            {
                if (op->op != AstExprBinary::Add && op->op != AstExprBinary::Sub && op->op != AstExprBinary::Mul
                    && op->op != AstExprBinary::Div && op->op != AstExprBinary::Mod && op->op != AstExprBinary::Pow) return std::nullopt;
                auto left = scalar(op->left), right = scalar(op->right);
                if (!left || !right) return std::nullopt;
                return evaluate(binary(*left, toString(op->op), *right, anchor), anchor, "scalar");
            }
            if (staged && planner.readChain(value))
            {
                reads = true;
                return variable({copy(anchor)}, anchor, "read");
            }
            return std::nullopt;
        }
        std::optional<Parts> divisor(const AstExpr* expression)
        {
            auto value = tua_assets::staticExpression(expression);
            double literal = 0;
            if (auto number = value->as<AstExprConstantNumber>()) literal = number->value;
            else if (auto unary = value->as<AstExprUnary>(); unary && unary->op == AstExprUnary::Minus)
            {
                auto inner = tua_assets::staticExpression(unary->expr)->as<AstExprConstantNumber>();
                if (!inner) return std::nullopt;
                literal = -inner->value;
            }
            if (!std::isfinite(literal) || literal == 0) return std::nullopt;
            return scalar(expression);
        }
        std::optional<Pair> vector(const AstExpr* expression)
        {
            if (!budget || !planner.vector(expression)) return std::nullopt;
            --budget;
            auto value = tua_assets::staticExpression(expression);
            auto anchor = value->location;
            if (value->is<AstExprLocal>()) return components(evaluate({copy(anchor)}, anchor, "vector"), anchor);
            if (auto call = value->as<AstExprCall>(); call && planner.factory(*call))
            {
                auto x = scalar(call->args.data[0]), y = scalar(call->args.data[1]);
                if (!x || !y) return std::nullopt;
                return Pair{std::move(*x), std::move(*y)};
            }
            if (auto unary = value->as<AstExprUnary>(); unary && unary->op == AstExprUnary::Minus)
            {
                auto operand = vector(unary->expr);
                if (!operand) return std::nullopt;
                Parts x{generated("-(", anchor)}, y{generated("-(", anchor)};
                append(x, operand->x); append(y, operand->y);
                x.push_back(generated(")", anchor)); y.push_back(generated(")", anchor));
                return compute({std::move(x), std::move(y)}, anchor);
            }
            if (auto op = value->as<AstExprBinary>())
            {
                if (op->op == AstExprBinary::Add || op->op == AstExprBinary::Sub ||
                    (op->op == AstExprBinary::Mul && planner.vector(op->left) && planner.vector(op->right)))
                {
                    auto left = vector(op->left), right = vector(op->right);
                    if (!left || !right) return std::nullopt;
                    return compute(zipped(*left, toString(op->op), *right, anchor), anchor);
                }
                if (op->op == AstExprBinary::Mul)
                {
                    if (planner.vector(op->left))
                    {
                        auto left = vector(op->left); auto right = scalar(op->right);
                        if (left && right) return compute(scaled(*left, "*", *right, anchor), anchor);
                    }
                    else
                    {
                        auto left = scalar(op->left); auto right = vector(op->right);
                        // BrineVector swaps scalar-on-left before computing components.
                        if (left && right) return compute(scaled(*right, "*", *left, anchor), anchor);
                    }
                    return std::nullopt;
                }
                if (op->op == AstExprBinary::Div)
                {
                    auto left = vector(op->left); auto right = divisor(op->right);
                    if (left && right) return compute(scaled(*left, "/", *right, anchor), anchor);
                }
                return std::nullopt;
            }
            if (staged && planner.readChain(value))
            {
                reads = true;
                return components(variable({copy(anchor)}, anchor, "read"), anchor);
            }
            return std::nullopt;
        }
        std::optional<Pair> compound(const Pair& left, AstExprBinary::Op op, const AstExpr* rhs, Location anchor)
        {
            if (op == AstExprBinary::Add || op == AstExprBinary::Sub || (op == AstExprBinary::Mul && planner.vector(rhs)))
            {
                auto right = vector(rhs);
                if (right) return compute(zipped(left, toString(op), *right, anchor), anchor);
            }
            else if (op == AstExprBinary::Mul || op == AstExprBinary::Div)
            {
                auto right = op == AstExprBinary::Mul ? scalar(rhs) : divisor(rhs);
                if (right) return compute(scaled(left, toString(op), *right, anchor), anchor);
            }
            return std::nullopt;
        }
    };

    Parts constructed(const Pair& value, Location anchor) const
    {
        Parts result{generated(constructor + "(", anchor)};
        append(result, value.x);
        result.push_back(generated(", ", anchor));
        append(result, value.y);
        result.push_back(generated(")", anchor));
        return result;
    }

    bool publish(Location range, Parts result)
    {
        if (operations.size() >= 4096 || capturedParts + result.size() > 32768 || !clean(range)) return false;
        Json segments = Json::array();
        for (auto& part : result)
        {
            if (!owns(range, part.location)) return false;
            if (part.text) segments.push_back({{"text", std::move(*part.text)}, {"anchor", span(part.location)}});
            else segments.push_back({{"copy", span(part.location)}});
        }
        capturedParts += segments.size();
        operations.push_back({{"span", span(range)}, {"segments", std::move(segments)}});
        return true;
    }

    // A compound target snapshots receiver/key exactly as the native
    // compound lowering does. Ordinary stock Lua assignments instead use
    // bare *local* receiver/key registers at the final store (even if RHS
    // getters mutate those locals), but capture globals/computed keys early.
    // Preserve that actual Lua 5.1/LuaJIT distinction; deeper targets keep
    // ordinary lowering.
    std::optional<Parts> target(State& state, const AstExpr* expression, bool compound = false)
    {
        if (expression->is<AstExprLocal>() || expression->is<AstExprGlobal>()) return Parts{copy(expression->location)};
        auto bare = [](const AstExpr* value) { return value->is<AstExprLocal>() || value->is<AstExprGlobal>(); };
        if (auto field = expression->as<AstExprIndexName>(); field && bare(field->expr))
        {
            auto receiver = !compound && field->expr->is<AstExprLocal>() ? Parts{copy(field->expr->location)}
                : state.variable({copy(field->expr->location)}, field->expr->location, "receiver");
            receiver.push_back(generated(".", field->indexLocation));
            receiver.push_back(copy(field->indexLocation));
            return receiver;
        }
        if (auto index = expression->as<AstExprIndexExpr>(); index && bare(index->expr) && pureKey(index->index))
        {
            auto receiver = !compound && index->expr->is<AstExprLocal>() ? Parts{copy(index->expr->location)}
                : state.variable({copy(index->expr->location)}, index->expr->location, "receiver");
            auto keyExpression = tua_assets::staticExpression(index->index);
            const bool lateKey = keyExpression->is<AstExprLocal>() || keyExpression->is<AstExprConstantString>()
                || keyExpression->is<AstExprConstantNumber>() || keyExpression->is<AstExprConstantBool>() || keyExpression->is<AstExprConstantNil>();
            auto key = !compound && lateKey ? Parts{copy(index->index->location)}
                : state.variable({copy(index->index->location)}, index->index->location, "key");
            receiver.push_back(generated("[", index->index->location));
            append(receiver, key);
            receiver.push_back(generated("]", index->index->location));
            return receiver;
        }
        return std::nullopt;
    }

    bool pureExpression(AstExpr* expression)
    {
        if (!arithmetic(expression) || !vector(expression) || !clean(expression->location)) return false;
        State plan{*this,false,expression->location};
        auto value = plan.vector(expression);
        return value && publish(expression->location, constructed(*value, expression->location));
    }

    bool visit(AstExprBinary* node) override { return !pureExpression(node); }
    bool visit(AstExprUnary* node) override { return !pureExpression(node); }

    bool visit(AstStatAssign* node) override
    {
        if (node->vars.size != 1 || node->values.size != 1 || !clean(node->location)) return true;
        auto rhs = node->values.data[0];
        if (!arithmetic(rhs) || !vector(rhs)) return true;
        // Pure expression optimization needs no statement replacement.
        if (pureExpression(rhs)) return false;
        State plan{*this,true,node->location};
        auto lhs = target(plan, node->vars.data[0]);
        auto value = plan.vector(rhs);
        if (!lhs || !value || !plan.reads || !plan.fits()) return true;
        Parts result{generated("do ",node->location)};
        append(result,plan.statements); append(result,*lhs);
        result.push_back(generated(" = ",node->location)); append(result,constructed(*value,rhs->location));
        result.push_back(generated("; end; ",node->location));
        return !publish(node->location,std::move(result));
    }

    bool visit(AstStatLocal* node) override
    {
        if (node->vars.size != 1 || node->values.size != 1 || !clean(node->location)) return true;
        auto rhs = node->values.data[0];
        if (!arithmetic(rhs) || !vector(rhs)) return true;
        if (pureExpression(rhs)) return false;
        // Moving the local declaration before RHS evaluation cannot change
        // which same-spelled outer binding an authored RHS refers to.
        struct NameUse final : AstVisitor
        {
            AstName name; bool present = false;
            explicit NameUse(AstName name): name(name) {}
            bool visit(AstType*) override { return false; }
            bool visit(AstExprLocal* node) override { present |= node->local->name == name; return false; }
            bool visit(AstExprGlobal* node) override { present |= node->name == name; return false; }
        } name(node->vars.data[0]->name);
        rhs->visit(&name);
        if (name.present) return true;
        State plan{*this,true,node->location};
        auto value = plan.vector(rhs);
        if (!value || !plan.reads || !plan.fits()) return true;
        auto binding = node->vars.data[0]->location;
        Parts result{generated("local ",node->location),copy(binding),generated("; do ",node->location)};
        append(result,plan.statements); result.push_back(copy(binding));
        result.push_back(generated(" = ",node->location)); append(result,constructed(*value,rhs->location));
        result.push_back(generated("; end; ",node->location));
        return !publish(node->location,std::move(result));
    }

    bool visit(AstStatReturn* node) override
    {
        if (node->list.size != 1 || !clean(node->location)) return true;
        auto rhs = node->list.data[0];
        if (!arithmetic(rhs) || !vector(rhs)) return true;
        if (pureExpression(rhs)) return false;
        State plan{*this,true,node->location};
        auto value = plan.vector(rhs);
        if (!value || !plan.reads || !plan.fits()) return true;
        Parts result{generated("do ",node->location)}; append(result,plan.statements);
        result.push_back(generated("return ",node->location)); append(result,constructed(*value,rhs->location));
        result.push_back(generated("; end; ",node->location));
        return !publish(node->location,std::move(result));
    }

    bool visit(AstStatCompoundAssign* node) override
    {
        if (!vector(node->var) || !clean(node->location)) return true;
        // Bare local target and entirely pure operands need no staged reads.
        if (node->var->is<AstExprLocal>())
        {
            State pure{*this,false,node->location};
            auto current = components({copy(node->var->location)}, node->var->location);
            if (auto value = pure.compound(current,node->op,node->value,node->location))
            {
                Parts result{copy(node->var->location),generated(" = ",node->location)};
                append(result,constructed(*value,node->location)); result.push_back(generated("; ",node->location));
                if (publish(node->location,std::move(result))) return false;
            }
        }
        State plan{*this,true,node->location};
        auto lhs = target(plan,node->var,true);
        if (!lhs) return true;
        auto current = components(plan.variable(*lhs,node->var->location,"current"),node->var->location);
        auto value = plan.compound(current,node->op,node->value,node->location);
        if (!value || !plan.fits()) return true;
        Parts result{generated("do ",node->location)}; append(result,plan.statements); append(result,*lhs);
        result.push_back(generated(" = ",node->location)); append(result,constructed(*value,node->location));
        result.push_back(generated("; end; ",node->location));
        return !publish(node->location,std::move(result));
    }
};

inline Json capture(const SourceModule& source, const Module& module, TypeId vectorType, TypeId numberType, std::string_view sourceText)
{
    const auto hasVector = std::any_of(module.astTypes.begin(), module.astTypes.end(),
        [&](const auto& entry) { return follow(entry.second) == follow(vectorType); });
    if (!hasVector) return {{"constructor", ""},{"operations",Json::array()}};
    Planner planner(source,module,vectorType,numberType,sourceText);
    if (planner.enabled) source.root->visit(&planner);
    return {{"constructor",planner.constructor},{"operations",std::move(planner.operations)}};
}

} // namespace tua_vector_fusion
