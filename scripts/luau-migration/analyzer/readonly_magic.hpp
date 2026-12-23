#pragma once

// A trusted type function, using the ordinary Luau type-function graph and
// scope binding. This function never executes authored code.
#include <Luau/Frontend.h>
#include <Luau/TypeFunction.h>
#include <Luau/Type.h>
#include <Luau/TypeArena.h>
#include <Luau/ConstraintSolver.h>
#include <Luau/TypeChecker2.h>
#include <Luau/BuiltinDefinitions.h>

#include <map>
#include <set>
#include <stdexcept>

namespace tua_readonly
{
using namespace Luau;

inline constexpr const char* kTag = "tua/readonly";
inline constexpr const char* kClosedRecord = "tua/readonly/closed-record";

inline TypeFunctionReductionResult<TypeId> reduce(TypeId, const std::vector<TypeId>&,
    const std::vector<TypePackId>&, NotNull<TypeFunctionContext>);

inline const TypeFunction kLeaf{"Readonly", reduce, false};
inline const TypeFunction kReadonly{"Readonly", reduce, true};

struct View
{
    TypeArena& arena;
    std::map<TypeId, TypeId> mapped;
    std::set<TypeId> blocked;
    std::vector<TypeId> fresh;
    ConstraintSolver* solver = nullptr;
    size_t remaining = 8192;
    bool exhausted = false;

    TypeId project(TypeId source, size_t depth = 0)
    {
        source = follow(source);
        if (auto found = mapped.find(source); found != mapped.end())
            return found->second;
        if (!remaining || depth >= 128)
        {
            exhausted = true;
            return source;
        }
        --remaining;
        if (is<GenericType>(source))
        {
            auto deferred = arena.addType(TypeFunctionInstanceType{NotNull{&kLeaf}, {source}, {}});
            mapped.emplace(source, deferred);
            fresh.push_back(deferred);
            return deferred;
        }
        if (isPending(source, solver) || is<FreeType>(source))
        {
            blocked.insert(source);
            return source;
        }
        if (auto base = get<TableType>(source))
        {
            if (hasTag(source, kTag))
                return source;
            // The pinned property counter can retain a write to an existing
            // field even after sealing. A sealed table has an exact shape;
            // do not leave such a borrow indefinitely pending on that counter.
            if (base->state == TableState::Free || (base->state != TableState::Sealed && base->remainingProps))
            {
                blocked.insert(source);
                return source;
            }
            auto result = arena.addType(TableType{TableState::Sealed, TypeLevel{}});
            mapped.emplace(source, result);
            auto output = getMutable<TableType>(result);
            for (const auto& [name, field] : base->props)
                if (field.readTy)
                {
                    auto read = Property::readonly(project(*field.readTy, depth + 1));
                    read.location = field.location;
                    read.documentationSymbol = field.documentationSymbol;
                    output->props[name] = std::move(read);
                }
            // A nil-only fallback forbids extra options. Requiring an actual
            // dictionary here would reject sealed records returned by helpers.
            const bool closedRecord = !base->props.empty() && base->indexer &&
                isString(follow(base->indexer->indexType)) && isNil(follow(base->indexer->indexResultType));
            if (base->indexer && !closedRecord)
                output->indexer = TableIndexer{base->indexer->indexType, project(base->indexer->indexResultType, depth + 1)};
            output->definitionModuleName = base->definitionModuleName;
            output->definitionLocation = base->definitionLocation;
            // A borrowed domain handle retains its real immutable contract
            // identity. Read-only is a restriction on storage writes, not a
            // new runtime object or different registry.
            if (!base->tags.empty())
            {
                output->tags = base->tags;
                output->instantiatedTypeParams = base->instantiatedTypeParams;
                output->instantiatedTypePackParams = base->instantiatedTypePackParams;
            }
            attachTag(result, kTag);
            if (closedRecord)
                attachTag(result, kClosedRecord);
            return result;
        }
        if (auto alternatives = get<UnionType>(source))
        {
            auto result = arena.addType(UnionType{});
            mapped.emplace(source, result);
            auto output = getMutable<UnionType>(result);
            for (auto member : alternatives->options)
                output->options.push_back(project(member, depth + 1));
            return result;
        }
        if (auto parts = get<IntersectionType>(source))
        {
            auto result = arena.addType(IntersectionType{});
            mapped.emplace(source, result);
            auto output = getMutable<IntersectionType>(result);
            for (auto member : parts->parts)
                output->parts.push_back(project(member, depth + 1));
            return result;
        }
        if (auto meta = get<MetatableType>(source))
        {
            // Preserve method identity. Only the borrowed table's storage
            // changes its static write permissions.
            auto result = arena.addType(MetatableType{meta->table, meta->metatable, meta->syntheticName});
            mapped.emplace(source, result);
            getMutable<MetatableType>(result)->table = project(meta->table, depth + 1);
            return result;
        }
        // Primitive, singleton, function and explicit dynamic boundaries
        // keep ordinary Luau behavior.
        return source;
    }
};

inline TypeId view(TypeArena& arena, TypeId source)
{
    View projection{arena};
    const auto result = projection.project(source);
    if (projection.exhausted || !projection.blocked.empty())
        throw std::runtime_error("Read-only domain value exceeds its resolved projection bound");
    return result;
}

inline TypeFunctionReductionResult<TypeId> reduce(TypeId, const std::vector<TypeId>& args,
    const std::vector<TypePackId>& packs, NotNull<TypeFunctionContext> ctx)
{
    if (args.size() != 1 || !packs.empty())
        return {std::nullopt, Reduction::Erroneous, {}, {}};
    View projection{*ctx->arena};
    projection.solver = ctx->solver;
    const auto result = projection.project(args.front());
    if (projection.exhausted)
        return {std::nullopt, Reduction::Erroneous, {}, {}};
    if (!projection.blocked.empty())
    {
        std::vector<TypeId> blocked(projection.blocked.begin(), projection.blocked.end());
        return {std::nullopt, Reduction::MaybeOk, std::move(blocked), {}};
    }
    return {result, Reduction::MaybeOk, {}, {}, {}, {}, std::move(projection.fresh)};
}

inline void registerTypeFunction(GlobalTypes& globals)
{
    // Same unary TypeFun/TypeFunctionInstanceType representation used by
    // BuiltinTypeFunctions::addToScope for keyof, len, etc.
    TypeId generic = globals.globalTypes.addType(GenericType{"T", Polarity::Negative});
    auto type = globals.globalTypes.addType(TypeFunctionInstanceType{NotNull{&kReadonly}, {generic}, {}});
    globals.globalScope->addBuiltinTypeBinding("Readonly", TypeFun{{GenericTypeDefinition{generic}}, type});
}

inline bool isView(TypeId type, size_t depth = 0)
{
    if (depth >= 32)
        return false;
    type = follow(type);
    if (hasTag(type, kTag))
        return true;
    if (auto function = get<TypeFunctionInstanceType>(type); function && function->function->name == "Readonly")
        return true;
    if (auto meta = get<MetatableType>(type))
        return isView(meta->table, depth + 1);
    if (auto alternatives = get<UnionType>(type))
        return std::any_of(alternatives->options.begin(), alternatives->options.end(),
            [&](TypeId item) { return isView(item, depth + 1); });
    if (auto parts = get<IntersectionType>(type))
        return std::any_of(parts->parts.begin(), parts->parts.end(),
            [&](TypeId item) { return isView(item, depth + 1); });
    return false;
}

enum class Iteration { Pairs, Ipairs, Next };

struct IteratorHook final : MagicFunction
{
    Iteration kind;
    explicit IteratorHook(Iteration kind): kind(kind) {}
    std::optional<WithPredicate<TypePackId>> handleOldSolver(TypeChecker&,
        const std::shared_ptr<Scope>&, const AstExprCall&, WithPredicate<TypePackId>) override
    {
        return std::nullopt;
    }

    std::optional<TableIndexer> indexer(TypeId source, TypeArena& arena, NotNull<BuiltinTypes> builtins) const
    {
        if (!isView(source))
            return std::nullopt;
        const auto record = get<TableType>(follow(source));
        if (!record)
            return std::nullopt;
        if (record->indexer)
            return record->indexer;
        if (kind == Iteration::Ipairs || record->props.empty())
            return std::nullopt;
        std::vector<TypeId> values;
        std::vector<TypeId> names;
        for (const auto& [name, field] : record->props)
            if (field.readTy)
            {
                names.push_back(arena.addType(SingletonType{StringSingleton{name}}));
                values.push_back(*field.readTy);
            }
        if (values.empty())
            return std::nullopt;
        auto key = names.size() == 1 ? names.front() : arena.addType(UnionType{std::move(names)});
        auto value = values.size() == 1 ? values.front() : arena.addType(UnionType{std::move(values)});
        (void)builtins;
        return TableIndexer{key, value};
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto [arguments, tail] = flatten(context.arguments);
        if (arguments.empty() || context.callSite->self || tail)
            return false;
        const auto source = follow(arguments.front());
        auto& arena = *context.solver->arena;
        const auto builtins = context.solver->builtinTypes;
        auto entry = indexer(source, arena, builtins);
        if (!entry)
            return false;
        auto key = kind == Iteration::Ipairs ? builtins->numberType : entry->indexType;
        auto optionalKey = makeOption(builtins, arena, key);
        if (kind == Iteration::Next)
            asMutable(context.result)->ty.emplace<BoundTypePack>(
                arena.addTypePack({optionalKey, entry->indexResultType}));
        else
        {
            auto iterator = arena.addType(FunctionType{arena.addTypePack({source, kind == Iteration::Ipairs ? key : optionalKey}),
                arena.addTypePack({optionalKey, entry->indexResultType})});
            asMutable(context.result)->ty.emplace<BoundTypePack>(
                arena.addTypePack({iterator, source, kind == Iteration::Ipairs ? key : builtins->nilType}));
        }
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        if (context.callSite->self || context.callSite->args.size == 0)
            return false;
        auto module = context.typechecker->module;
        auto source = module->astTypes.find(context.callSite->args.data[0]);
        if (!source)
            return false;
        auto entry = indexer(*source, module->internalTypes, context.builtinTypes);
        if (!entry)
            return false;
        const auto [arguments, tail] = flatten(context.arguments);
        if (tail || arguments.empty() || arguments.size() > (kind == Iteration::Next ? 2 : 1))
        {
            context.typechecker->reportError(GenericError{"Invalid read-only iterator argument count"}, context.callSite->location);
            return true;
        }
        if (kind == Iteration::Ipairs)
            context.typechecker->testIsSubtype(context.builtinTypes->numberType, entry->indexType, context.callSite->args.data[0]->location);
        if (kind == Iteration::Next && arguments.size() == 2)
            context.typechecker->testIsSubtype(arguments[1],
                makeOption(context.builtinTypes, module->internalTypes, entry->indexType), context.callSite->location);
        return true;
    }
};

inline void registerIteratorHooks(GlobalTypes& globals)
{
    for (const auto& [name, kind] : std::map<std::string, Iteration>{
        {"pairs", Iteration::Pairs}, {"ipairs", Iteration::Ipairs}, {"next", Iteration::Next}})
        if (const auto binding = tryGetGlobalBindingRef(globals, name.c_str()))
            if (const auto function = get<FunctionType>(follow(binding->typeId)); function && !function->magic)
                attachMagicFunction(follow(binding->typeId), std::make_shared<IteratorHook>(kind));
}

inline ErrorVec writes(const SourceModule& source, const Module& module, GlobalTypes& globals,
    std::string message = "Read-only view cannot be mutated")
{
    // Width subtyping allows extra fields. Only opt-in closed views check
    // named fields here, using the upstream contextual and inferred types.
    ErrorVec errors;
    size_t fieldsLeft = 131072;
    const auto actualType = [&](const AstExpr* expr) -> std::optional<TypeId> {
        if (const auto actual = module.astTypes.find(expr))
            return *actual;
        if (const auto pack = module.astTypePacks.find(expr))
            return first(*pack);
        return std::nullopt;
    };
    for (const auto& [expression, expected] : module.astExpectedTypes)
    {
        const auto type = follow(expected);
        const auto record = get<TableType>(type);
        if (!record || !hasTag(type, kClosedRecord))
            continue;
        const auto check = [&](const std::string& name, TypeId value, const Location& location)
        {
            value = follow(value);
            if (!record->props.count(name) && !isNil(value) && !is<AnyType>(value) && !is<ErrorType>(value))
                errors.push_back(TypeError{location, module.name, GenericError{"Unknown read-only field '" + name + "'"}});
        };
        if (const auto literal = expression->as<AstExprTable>())
        {
            if (literal->items.size > fieldsLeft)
                return {TypeError{source.root->location, module.name, CodeTooComplex{}}};
            fieldsLeft -= literal->items.size;
            for (const auto& item : literal->items)
                if (const auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr)
                    if (const auto value = actualType(item.value))
                        check(std::string(key->value.data, key->value.size), *value, key->location);
        }
        else if (const auto actual = actualType(expression))
        {
            if (const auto table = get<TableType>(follow(*actual)))
            {
                if (table->props.size() > fieldsLeft)
                    return {TypeError{source.root->location, module.name, CodeTooComplex{}}};
                fieldsLeft -= table->props.size();
                for (const auto& [name, field] : table->props)
                    if (field.readTy)
                        check(name, *field.readTy, expression->location);
            }
        }
    }
    // Most freshly checked modules contain no borrowed values or reserved
    // alias declarations. Skip their AST walk using actual retained types
    // and scope binding facts; warm checks don't call this visitor at all.
    const auto hasView = std::any_of(module.astTypes.begin(), module.astTypes.end(),
        [](const auto& entry) { return isView(entry.second); });
    const auto hasAlias = std::any_of(module.scopes.begin(), module.scopes.end(), [](const auto& entry) {
        return entry.second->privateTypeBindings.count("Readonly") ||
               entry.second->exportedTypeBindings.count("Readonly");
    });
    if (!hasView && !hasAlias && !module.exportedTypeBindings.count("Readonly"))
        return errors;
    // Retain ordinary upstream read-property diagnostics. Only the indexer
    // mutability gap and trusted mutator identities need source-domain facts.
    struct Visitor final : AstVisitor
    {
        const Module& module;
        std::string message;
        std::map<TypeId, size_t> mutators;
        ErrorVec errors;
        size_t budget = 131072;
        explicit Visitor(const Module& module, GlobalTypes& globals, std::string message)
            : module(module), message(std::move(message))
        {
            for (const char* name : {"rawset", "setmetatable"})
                if (auto binding = tryGetGlobalBindingRef(globals, name))
                    mutators.emplace(follow(binding->typeId), 1);
            if (auto binding = tryGetGlobalBindingRef(globals, "table"))
                if (auto table = get<TableType>(follow(binding->typeId)))
                    for (const char* name : {"insert", "remove", "sort", "clear", "move"})
                        if (auto field = table->props.find(name); field != table->props.end() && field->second.readTy)
                            mutators.emplace(follow(*field->second.readTy), name == std::string("move") ? 5 : 1);
        }
        bool visit(AstNode*) override
        {
            if (!budget)
                return false;
            --budget;
            return true;
        }
        bool readonly(AstExpr* expression) const
        {
            while (auto group = expression->as<AstExprGroup>())
                expression = group->expr;
            if (auto actual = module.astTypes.find(expression))
                return isView(*actual);
            return false;
        }
        void report(const Location& at)
        {
            errors.push_back(TypeError{at, module.name, GenericError{message}});
        }
        void assignment(AstExpr* expression)
        {
            if (auto index = expression->as<AstExprIndexExpr>(); index && readonly(index->expr))
                report(expression->location);
            else if (auto index = expression->as<AstExprIndexName>(); index && readonly(index->expr))
            {
                // Explicit readonly properties already receive Luau's
                // diagnostic. Named accesses through a dictionary indexer
                // need the same extra check as computed bracket indexes.
                const auto type = module.astTypes.find(index->expr);
                const auto table = type ? get<TableType>(follow(*type)) : nullptr;
                if (!table || !table->props.count(index->index.value))
                    report(expression->location);
            }
        }
        bool visit(AstStatAssign* statement) override
        {
            if (!visit(static_cast<AstNode*>(statement)))
                return false;
            for (auto target : statement->vars)
                assignment(target);
            return true;
        }
        bool visit(AstStatCompoundAssign* statement) override
        {
            if (!visit(static_cast<AstNode*>(statement)))
                return false;
            assignment(statement->var);
            return true;
        }
        bool visit(AstStatFunction* statement) override
        {
            if (!visit(static_cast<AstNode*>(statement)))
                return false;
            assignment(statement->name);
            return true;
        }
        bool visit(AstStatTypeAlias* statement) override
        {
            if (!visit(static_cast<AstNode*>(statement)))
                return false;
            if (statement->name == "Readonly")
                errors.push_back(TypeError{statement->location, module.name, GenericError{"Readonly is a reserved borrowed-view type"}});
            return true;
        }
        bool visit(AstExprCall* call) override
        {
            if (!visit(static_cast<AstNode*>(call)))
                return false;
            const auto actual = module.astOriginalCallTypes.find(call->func);
            const auto found = actual ? mutators.find(follow(*actual)) : mutators.end();
            if (found != mutators.end() && !call->self && call->args.size)
            {
                const auto target = found->second == 5 && call->args.size >= 5 ? 4 : 0;
                if (readonly(call->args.data[target]))
                    report(call->args.data[target]->location);
            }
            return true;
        }
    } visitor(module, globals, std::move(message));
    visitor.errors = std::move(errors);
    source.root->visit(&visitor);
    if (!visitor.budget)
        visitor.errors.push_back(TypeError{source.root->location, module.name,
            GenericError{"Read-only source facts exceed their static qualification bound"}});
    return std::move(visitor.errors);
}
}
