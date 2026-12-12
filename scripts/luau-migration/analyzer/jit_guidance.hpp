#pragma once

#include <Luau/Ast.h>
#include <Luau/Cancellation.h>
#include <Luau/Frontend.h>
#include <Luau/ToString.h>
#include <Luau/Type.h>
#include <Luau/TypePack.h>

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

namespace tua_jit
{
using namespace Luau;

enum class Rule
{
    TableShape,
    HotLoop,
};

struct Finding
{
    Rule rule;
    Location location;
    std::string message;
};

using Shape = uint32_t;

inline Shape primitiveShape(PrimitiveType::Type type)
{
    return Shape{1} << type;
}

// Compare runtime categories already established by Luau. Unknown, dynamic,
// or partially solved types do not support an additional performance warning.
inline Shape runtimeShape(TypeId type, unsigned depth = 0)
{
    if (depth == 12)
        return 0;
    type = follow(type);
    if (auto primitive = get<PrimitiveType>(type))
        return primitiveShape(primitive->type);
    if (get<SingletonType>(type))
        return primitiveShape(isString(type) ? PrimitiveType::String : PrimitiveType::Boolean);
    if (get<TableType>(type) || get<MetatableType>(type))
        return primitiveShape(PrimitiveType::Table);
    if (get<FunctionType>(type))
        return primitiveShape(PrimitiveType::Function);
    if (auto members = get<UnionType>(type))
    {
        Shape shape = 0;
        for (auto member : members->options)
        {
            auto memberShape = runtimeShape(member, depth + 1);
            if (!memberShape)
                return 0;
            shape |= memberShape;
        }
        return shape;
    }
    return 0;
}

inline const AstExpr* ungroup(const AstExpr* expression)
{
    while (auto group = expression->as<AstExprGroup>())
        expression = group->expr;
    return expression;
}

inline bool literalKey(const AstExpr* key)
{
    key = ungroup(key);
    if (auto unary = key->as<AstExprUnary>(); unary && unary->op == AstExprUnary::Minus)
        return ungroup(unary->expr)->is<AstExprConstantNumber>();
    return key->is<AstExprConstantString>() || key->is<AstExprConstantNumber>() || key->is<AstExprConstantBool>();
}

inline bool dynamicKey(const AstExpr* expression)
{
    while (expression)
    {
        expression = ungroup(expression);
        if (auto field = expression->as<AstExprIndexName>())
            expression = field->expr;
        else if (auto index = expression->as<AstExprIndexExpr>())
        {
            if (!literalKey(index->index))
                return true;
            expression = index->expr;
        }
        else
            break;
    }
    return false;
}

inline std::optional<std::string> fieldPath(const AstExpr* expression, unsigned depth = 0)
{
    if (depth == 32)
        return std::nullopt;
    expression = ungroup(expression);
    if (auto local = expression->as<AstExprLocal>())
        return local->local->name.value;
    if (auto global = expression->as<AstExprGlobal>())
        return global->name.value;
    if (auto field = expression->as<AstExprIndexName>())
        if (auto receiver = fieldPath(field->expr, depth + 1))
            return std::move(*receiver) + "." + field->index.value;
    return std::nullopt;
}

class Guidance final : public AstVisitor
{
public:
    Guidance(const Module& module, bool tableShape, bool hotLoop, FrontendCancellationToken& cancellation)
        : module(module)
        , tableShape(tableShape)
        , hotLoop(hotLoop)
        , cancellation(cancellation)
    {
    }

    bool visit(AstNode*) override
    {
        return findings.size() < maxFindings && !cancellation.requested();
    }

    bool visit(AstStatAssign* assignment) override
    {
        if (!visit(static_cast<AstNode*>(assignment)))
            return false;
        std::vector<TypeId> lastValues;
        if (tableShape && assignment->values.size && assignment->values.size < assignment->vars.size)
            if (auto pack = module.astTypePacks.find(assignment->values.data[assignment->values.size - 1]))
                lastValues = flatten(*pack).first;
        for (size_t i = 0; i < assignment->vars.size && findings.size() < maxFindings; ++i)
        {
            const auto* target = assignment->vars.data[i];
            if (tableShape && assignment->values.size)
            {
                const size_t last = assignment->values.size - 1;
                if (i >= last && i - last < lastValues.size())
                    checkTableShape(target, lastValues[i - last]);
                else if (i <= last)
                    if (auto type = assignedType(assignment->values.data[i]))
                        checkTableShape(target, *type);
            }
            checkHotWrite(target);
        }
        return true;
    }

    bool visit(AstStatCompoundAssign* assignment) override
    {
        if (!visit(static_cast<AstNode*>(assignment)))
            return false;
        checkHotWrite(assignment->var);
        return true;
    }

    bool visit(AstStatFor* loop) override
    {
        if (!visit(static_cast<AstNode*>(loop)))
            return false;
        loop->from->visit(this);
        loop->to->visit(this);
        if (loop->step)
            loop->step->visit(this);
        visitLoopBody(loop->body);
        return false;
    }

    bool visit(AstStatForIn* loop) override
    {
        if (!visit(static_cast<AstNode*>(loop)))
            return false;
        for (auto* value : loop->values)
            value->visit(this);
        visitLoopBody(loop->body);
        return false;
    }

    bool visit(AstStatWhile* loop) override
    {
        if (!visit(static_cast<AstNode*>(loop)))
            return false;
        loop->condition->visit(this);
        visitLoopBody(loop->body);
        return false;
    }

    bool visit(AstStatRepeat* loop) override
    {
        if (!visit(static_cast<AstNode*>(loop)))
            return false;
        visitLoopBody(loop->body);
        loop->condition->visit(this);
        return false;
    }

    std::vector<Finding> findings;

private:
    static constexpr size_t maxFindings = 4096;
    const Module& module;
    bool tableShape;
    bool hotLoop;
    FrontendCancellationToken& cancellation;
    unsigned loopDepth = 0;

    std::optional<TypeId> assignedType(const AstExpr* value) const
    {
        if (auto type = module.astTypes.find(value))
            return *type;
        if (auto pack = module.astTypePacks.find(value))
            return first(*pack);
        return std::nullopt;
    }

    void visitLoopBody(AstStatBlock* body)
    {
        ++loopDepth;
        body->visit(this);
        --loopDepth;
    }

    void checkHotWrite(const AstExpr* target)
    {
        if (hotLoop && loopDepth && findings.size() < maxFindings && dynamicKey(target))
            findings.push_back({Rule::HotLoop, target->location,
                "LuaJIT hot loop uses a dynamic table write; consider a stable literal field or pre-shaped table"});
    }

    void checkTableShape(const AstExpr* target, TypeId value)
    {
        auto field = ungroup(target)->as<AstExprIndexName>();
        if (!field)
            return;
        auto receiver = module.astTypes.find(field->expr);
        auto table = receiver ? get<TableType>(follow(*receiver)) : nullptr;
        if (!table)
            return;
        auto assigned = runtimeShape(value);
        if (!assigned)
            return;
        auto property = table->props.find(field->index.value);
        if (property == table->props.end())
        {
            // A dictionary can already accommodate new keys without a shape change.
            if (table->indexer)
                return;
        }
        else
        {
            const auto& member = property->second;
            // Inferred fields are retained with the source position of the first insertion.
            // Rewrites through the same table or any of its aliases keep that position.
            const bool firstInsertion = member.location == field->indexLocation &&
                (table->definitionModuleName.empty() || table->definitionModuleName == module.name);
            if (!firstInsertion)
            {
                if (!member.writeTy)
                    return;
                auto previous = runtimeShape(*member.writeTy);
                if (!previous || !(assigned & ~previous))
                    return;
                if (auto path = fieldPath(target))
                    findings.push_back({Rule::TableShape, target->location, "LuaJIT table field type drift for `" + *path +
                        "`: expected " + toString(*member.writeTy) + ", assigned " + toString(value)});
                return;
            }
        }
        if (auto path = fieldPath(target))
            findings.push_back({Rule::TableShape, target->location, "LuaJIT table shape drift: late field insertion `" + *path + "`"});
    }
};
} // namespace tua_jit
