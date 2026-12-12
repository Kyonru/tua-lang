#pragma once

// Factory-derived ObjectPool lifecycle context. This extension only orders
// and binds actual upstream constraints/TypeIds for the trusted constructor.
// It does not interpret the factory's source or infer ordinary expressions.
#include <Luau/GlobalTypes.h>
#include <Luau/MagicFunctionOrderedArguments.h>
#include <Luau/TypeUtils.h>

#include "ecs_magic.hpp"

#include <set>
#include <string_view>

namespace tua_pool
{
using namespace Luau;

struct OptionFields
{
    AstExprTable* table = nullptr;
    AstExpr* create = nullptr;
    AstExpr* reset = nullptr;
    AstExpr* dispose = nullptr;
    AstExpr* initial = nullptr;

    static OptionFields from(const AstExprCall& call)
    {
        OptionFields result;
        if (call.self || call.args.size != 1)
            return result;
        result.table = unwrapGroup(call.args.data[0])->as<AstExprTable>();
        if (!result.table)
            return result;
        for (const auto& field : result.table->items)
        {
            const auto key = field.key ? tua_ecs_spike::literal(field.key) : std::nullopt;
            if (!key)
                continue;
            // Lua table constructor assignments are in authored order;
            // the final named value supplies the runtime field.
            if (*key == "create")
                result.create = field.value;
            else if (*key == "reset")
                result.reset = field.value;
            else if (*key == "dispose")
                result.dispose = field.value;
            else if (*key == "initial")
                result.initial = field.value;
        }
        return result;
    }

    AstExpr* field(const char* name) const
    {
        if (std::string_view(name) == "create")
            return create;
        if (std::string_view(name) == "reset")
            return reset;
        if (std::string_view(name) == "dispose")
            return dispose;
        return initial;
    }
};

inline std::optional<TypeId> property(TypeId type, const char* name)
{
    const auto table = get<TableType>(follow(type));
    if (!table)
        return std::nullopt;
    const auto field = table->props.find(name);
    if (field == table->props.end())
        return std::nullopt;
    return field->second.readTy;
}

inline std::optional<TypeId> factoryItem(TypeId type)
{
    type = follow(type);
    if (get<AnyType>(type) || get<ErrorType>(type))
        return type; // actual explicitly dynamic/error factory boundary
    const auto factory = get<FunctionType>(type);
    if (!factory)
        return std::nullopt;
    const auto [head, tail] = flatten(factory->retTypes);
    if (!head.empty())
        return follow(head.front());
    if (tail)
        if (const auto variadic = get<VariadicTypePack>(follow(*tail)))
            return follow(variadic->ty);
    return std::nullopt;
}

inline TypeId nullable(TypeArena& arena, NotNull<BuiltinTypes> builtins, TypeId type)
{
    return arena.addType(UnionType{{type, builtins->nilType}});
}

inline TypeId expectedOptions(
    TypeArena& arena, NotNull<BuiltinTypes> builtins, TypeId item
)
{
    const auto factory = makeFunction(arena, std::nullopt, {}, {item});
    const auto callback = makeFunction(arena, std::nullopt, {item}, {});
    TableType::Props fields;
    fields.emplace("create", Property::readonly(factory));
    fields.emplace("reset", Property::readonly(nullable(arena, builtins, callback)));
    fields.emplace("dispose", Property::readonly(nullable(arena, builtins, callback)));
    fields.emplace("initial", Property::readonly(nullable(arena, builtins, builtins->numberType)));
    return arena.addType(TableType{std::move(fields), std::nullopt, TypeLevel{}, TableState::Sealed});
}

inline const GeneralizationConstraint* rawLambda(TypeId type)
{
    if (const auto blocked = get<BlockedType>(follow(type)); blocked && blocked->getOwner())
        return get<GeneralizationConstraint>(*blocked->getOwner());
    return nullptr;
}

struct PoolContext final : tua_ecs_spike::NewSolverMagic, MagicFunctionExpectedArguments, MagicFunctionOrderedArguments
{
    bool infer(const MagicFunctionCallContext&) override
    {
        // The declared generic return preserves the actual factory result.
        // Only contextual sibling callbacks and the pinned optional-field
        // checker limitation need a trusted extension.
        return false;
    }

    OrderedArgumentHints orderedArguments(const FunctionCheckConstraint& call) const override
    {
        OrderedArgumentHints hints;
        const auto fields = OptionFields::from(*call.callSite);
        if (!fields.table || !fields.create)
            return hints;
        std::set<const AstExpr*> deferred;
        for (auto callback : {fields.reset, fields.dispose})
        {
            if (!callback)
                continue;
            auto expression = unwrapGroup(callback);
            const auto lambda = expression->as<AstExprFunction>();
            if (!lambda || lambda->args.size == 0 || lambda->args.data[0]->annotation)
                continue;
            if (const auto type = call.astTypes->find(expression))
                if (rawLambda(*type))
                {
                    hints.contextual.push_back(follow(*type));
                    deferred.insert(callback);
                    if (const auto group = call.astTypes->find(callback);
                        group && follow(*group) != follow(*type) && rawLambda(*group))
                        hints.contextual.push_back(follow(*group));
                }
        }
        if (hints.contextual.empty())
            return hints;
        // The zero-argument factory needs no callback-provided expected
        // parameter information. Other noncontextual option expressions are
        // also independent (e.g. an already-computed optional reset).
        // Only these exact source subregions can precede this call check.
        for (const auto& field : fields.table->items)
        {
            if (!deferred.count(field.value))
                hints.independent.push_back(field.value->location);
            if (field.key && field.kind == AstExprTable::Item::General)
                hints.independent.push_back(field.key->location);
        }
        return hints;
    }

    void expectedArguments(
        NotNull<ConstraintSolver> solver,
        NotNull<const Constraint> constraint,
        const FunctionCheckConstraint& call,
        std::vector<TypeId>& expected
    ) const override
    {
        const auto fields = OptionFields::from(*call.callSite);
        if (!fields.create || expected.empty())
            return;
        const auto factory = call.astTypes->find(unwrapGroup(fields.create));
        if (!factory)
            return;
        const auto item = factoryItem(*factory);
        if (!item)
            return;
        expected[0] = expectedOptions(*solver->arena, solver->builtinTypes, *item);
        // The ordinary pinned literal pusher does not propagate nested
        // lambda parameters through an options table. The ordered extension
        // leaves their raw signatures deferred; bind only unannotated
        // formal parameters to the actual solved factory's return TypeId.
        for (auto callback : {fields.reset, fields.dispose})
        {
            if (!callback)
                continue;
            auto expression = unwrapGroup(callback);
            const auto lambda = expression->as<AstExprFunction>();
            const auto actual = call.astTypes->find(expression);
            if (!lambda || !actual || lambda->args.size == 0)
                continue;
            auto type = follow(*actual);
            if (const auto raw = rawLambda(type))
                type = follow(raw->sourceType);
            const auto fn = get<FunctionType>(type);
            if (!fn)
                continue;
            const auto parameters = flatten(fn->argTypes).first;
            if (parameters.empty())
                continue;
            auto parameter = follow(parameters.front());
            if (!lambda->args.data[0]->annotation && get<FreeType>(parameter) && parameter != follow(*item))
                solver->bind(constraint, parameter, *item);
            const auto contextual = makeFunction(*solver->arena, std::nullopt, {*item}, {});
            (*call.astExpectedTypes)[expression] = contextual;
        }
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto [arguments, tail] = flatten(context.arguments);
        if (!context.callSite || arguments.size() != 1 || tail || context.callSite->args.size != 1)
            return false; // upstream arity/argument-pack checking owns this
        const auto options = follow(arguments.front());
        const auto table = get<TableType>(options);
        const auto factory = property(options, "create");
        if (!table || !factory)
            return false; // upstream required-member/record check
        const auto fields = OptionFields::from(*context.callSite);
        auto location = [&](const char* name) {
            const auto field = fields.field(name);
            return field ? field->location : context.callSite->args.data[0]->location;
        };
        const auto item = factoryItem(*factory);
        if (!item)
        {
            if (get<FunctionType>(follow(*factory)))
            {
                context.typechecker->reportError(GenericError{"objectPool create must return a non-nil object"}, location("create"));
                return true;
            }
            return false; // not callable; ordinary declared contract diagnoses
        }
        auto& arena = context.typechecker->module->internalTypes;
        const auto expectedFactory = makeFunction(arena, std::nullopt, {}, {*item});
        context.typechecker->testIsSubtype(*factory, expectedFactory, location("create"));
        const auto nonNil = arena.addType(NegationType{context.builtinTypes->nilType});
        context.typechecker->testIsSubtype(*item, nonNil, location("create"));
        const auto callback = makeFunction(arena, std::nullopt, {*item}, {});
        const auto optionalCallback = nullable(arena, context.builtinTypes, callback);
        const auto optionalNumber = nullable(arena, context.builtinTypes, context.builtinTypes->numberType);
        for (const char* name : {"reset", "dispose", "initial"})
            if (const auto field = property(options, name))
                context.typechecker->testIsSubtype(*field,
                    std::string_view(name) == "initial" ? optionalNumber : optionalCallback, location(name));
        // The pinned generic optional-record check incorrectly rejects
        // omitted fields, even with no lifecycle callbacks. We checked every
        // actual known option against upstream concrete TypeIds above.
        // Retain all ordinary body/call/return checking elsewhere.
        return true;
    }
};

inline void registerHook(GlobalTypes& globals)
{
    const auto constructor = tua_ecs_spike::lookupHostBinding(globals, "objectPool");
    if (!constructor)
        return;
    const auto type = follow(*constructor);
    const auto fn = get<FunctionType>(type);
    if (!fn || fn->magic)
        throw std::runtime_error("Missing/conflicting trusted objectPool constructor");
    attachMagicFunction(type, std::make_shared<PoolContext>());
}
} // namespace tua_pool
