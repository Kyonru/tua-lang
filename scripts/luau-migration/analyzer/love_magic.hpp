#pragma once

// The pinned LÖVE catalog contains a variadic middle (one or more color
// tables followed by at most two optional stencil/depth flags). Luau's
// ordinary variadic pack is a type superset, so validate only its ordering
// and finite flag suffix using actual upstream checked operand types.
#include "ecs_magic.hpp"

#include <charconv>
#include <Luau/AstQuery.h>
#include <Luau/Lexer.h>
#include <Luau/Normalize.h>
#include <Luau/MagicFunctionContextualAssignment.h>
#include <Luau/StructuralTypeEquality.h>
#include <Luau/Subtyping.h>
#include <Luau/ToString.h>
#include <Luau/TypeFunctionRuntime.h>
#include <Luau/UnifierSharedState.h>

namespace tua_love
{
using namespace Luau;

inline constexpr std::string_view kSignatureDocumentation = "tua/love-signature/";

inline void attachSignatureDocumentation(TypeId owner, const std::string& target)
{
    const auto attach = [&](TypeId type, size_t variant) {
        type = follow(type);
        if (get<FunctionType>(type))
            attachTag(type, std::string(kSignatureDocumentation) + target + "/" + std::to_string(variant));
    };
    if (const auto overloads = get<IntersectionType>(follow(owner)))
    {
        for (size_t variant = 0; variant < overloads->parts.size(); ++variant)
            attach(overloads->parts[variant], variant);
    }
    else
        attach(owner, 0);
}

inline void registerSignatureDocumentation(TypeId love)
{
    const auto host = get<TableType>(follow(love));
    if (!host)
        return;
    for (const auto& [name, property] : host->props)
        if (property.readTy)
            if (const auto submodule = get<TableType>(follow(*property.readTy)))
                for (const auto& [member, entry] : submodule->props)
                    if (entry.readTy)
                        attachSignatureDocumentation(*entry.readTy, "love." + name + "." + member);
}

inline void registerObjectDocumentation(const Scope& global)
{
    for (const auto& [name, type] : global.exportedTypeBindings)
        if (const auto object = get<ExternType>(follow(type.type));
            object && object->definitionModuleName == "@host" && object->name == name)
            for (const auto& [method, property] : object->props)
                if (property.readTy)
                    attachSignatureDocumentation(*property.readTy, name + ":" + method);
}

inline std::optional<std::pair<std::string_view, size_t>> signatureDocumentation(TypeId type)
{
    const auto function = get<FunctionType>(follow(type));
    if (!function)
        return std::nullopt;
    std::optional<std::pair<std::string_view, size_t>> result;
    for (const std::string& tag : function->tags)
    {
        std::string_view qualified(tag);
        if (qualified.substr(0, kSignatureDocumentation.size()) != kSignatureDocumentation)
            continue;
        qualified.remove_prefix(kSignatureDocumentation.size());
        const size_t separator = qualified.rfind('/');
        if (separator == std::string_view::npos)
            return std::nullopt;
        const auto ordinal = qualified.substr(separator + 1);
        size_t variant = 0;
        const auto parsed = std::from_chars(ordinal.data(), ordinal.data() + ordinal.size(), variant);
        if (parsed.ec != std::errc() || parsed.ptr != ordinal.data() + ordinal.size())
            return std::nullopt;
        const auto value = std::make_pair(qualified.substr(0, separator), variant);
        if (result && *result != value)
            return std::nullopt;
        result = value;
    }
    return result;
}

inline std::optional<std::string_view> hoverDocumentationTarget(TypeId type)
{
    if (const auto function = signatureDocumentation(type))
        return function->first;
    if (const auto overloads = get<IntersectionType>(follow(type)))
    {
        std::optional<std::string_view> target;
        for (TypeId part : overloads->parts)
        {
            const auto function = signatureDocumentation(part);
            if (!function || (target && *target != function->first))
                return std::nullopt;
            target = function->first;
        }
        return target;
    }
    return std::nullopt;
}

// LÖVE's optional callback properties may be defined with ordinary function
// statements or assignments. The existing early-context marker unwraps only
// the actual host callback's function, retaining nil for reads and writes.
struct CallbackAssignment final : tua_ecs_spike::NewSolverMagic, MagicFunctionContextualAssignment
{
    bool infer(const MagicFunctionCallContext&) override
    {
        return false;
    }
};

inline size_t registerCallbackAssignments(TypeId love)
{
    const auto table = get<TableType>(follow(love));
    if (!table)
        return 0;
    size_t attached = 0;
    for (const auto& [_, property] : table->props)
    {
        if (!property.writeTy)
            continue;
        const auto optional = get<UnionType>(follow(*property.writeTy));
        if (!optional || optional->options.size() != 2)
            continue;
        TypeId callback = nullptr;
        bool nullable = false;
        for (const auto option : optional->options)
            if (get<FunctionType>(follow(option)))
                callback = follow(option);
            else if (isNil(follow(option)))
                nullable = true;
        if (callback && nullable)
        {
            if (get<FunctionType>(callback)->magic)
                throw std::runtime_error("Conflicting native LÖVE callback assignment contract");
            attachMagicFunction(callback, std::make_shared<CallbackAssignment>());
            ++attached;
        }
    }
    return attached;
}

enum OperandKind : unsigned
{
    None = 0,
    Color = 1 << 0,
    Flag = 1 << 1,
    Dynamic = 1 << 2,
    Other = 1 << 3,
    Unavailable = 1 << 4,
    TooComplex = 1 << 5,
};

// Use the pinned normalizer for union/intersection/refined types, rather
// than trying to infer the possibilities from source syntax. Simple concrete
// operands use their existing upstream TypeIds directly.
inline unsigned classifyNormal(const NormalizedType& type, unsigned depth = 0)
{
    if (depth >= 64)
        return TooComplex;
    unsigned result = None;
    if (type.hasTables())
        result |= Color;
    if (type.hasBooleans() || type.hasNumbers() || type.hasNils())
        result |= Flag;
    if (type.hasExternTypes() || type.hasStrings() || type.hasThreads() || type.hasBuffers() || type.hasFunctions())
        result |= Other;
    if (type.hasErrors())
        result |= Unavailable;
    if (type.hasTops())
        result |= get<AnyType>(follow(type.tops)) ? Dynamic : Other;
    for (const auto& [_, bound] : type.tyvars)
        result |= classifyNormal(*bound, depth + 1);
    return result;
}

inline unsigned classify(TypeId type, Normalizer& normalizer)
{
    type = follow(type);
    if (get<TableType>(type) || get<MetatableType>(type))
        return Color;
    if (get<AnyType>(type))
        return Dynamic;
    if (get<ErrorType>(type))
        return Unavailable;
    if (get<NeverType>(type))
        return None;
    if (const auto primitive = get<PrimitiveType>(type))
    {
        switch (primitive->type)
        {
        case PrimitiveType::Table: return Color;
        case PrimitiveType::Boolean:
        case PrimitiveType::Number:
        case PrimitiveType::NilType: return Flag;
        default: return Other;
        }
    }
    if (const auto singleton = get<SingletonType>(type))
        return get<BooleanSingleton>(singleton) ? Flag : Other;
    if (const auto normalized = normalizer.normalize(type))
        return classifyNormal(*normalized);
    return TooComplex;
}

struct ClearError
{
    Location location;
    std::string message;
};

inline bool callAlreadyInvalid(const AstExprCall& call, const Module& module)
{
    for (const auto& error : module.errors)
        if (call.location.encloses(error.location))
            return true;
    return false;
}

struct ClearColors final : tua_ecs_spike::NewSolverMagic
{
    bool infer(const MagicFunctionCallContext&) override
    {
        // No specialized return type: the ordinary catalog overload returns
        // nothing. Keep Luau's normal inference and overload resolution.
        return false;
    }

    static std::optional<ClearError> validate(const AstExprCall& call, const Module& module, Normalizer& normalizer)
    {
        struct Operand
        {
            TypeId type;
            Location location;
        };
        std::vector<Operand> operands;
        std::optional<TypePackId> tail;
        Location tailLocation = call.location;
        auto append = [&](AstExpr* expr) {
            if (const auto type = module.astTypes.find(expr))
            {
                operands.push_back({*type, expr->location});
                return true;
            }
            return false;
        };

        // Mirror the checked call's Lua argument-pack semantics, including
        // the last expression's expanded multi-return pack and colon self.
        if (call.self)
        {
            const auto index = call.func->as<AstExprIndexName>();
            if (!index || !append(index->expr))
                return std::nullopt;
        }
        for (size_t i = 0; i < call.args.size; ++i)
        {
            auto expr = call.args.data[i];
            if (i + 1 == call.args.size)
            {
                if (const auto pack = module.astTypePacks.find(expr))
                {
                    auto [head, rest] = flatten(*pack);
                    for (auto type : head)
                        operands.push_back({type, expr->location});
                    tail = rest;
                    tailLocation = expr->location;
                    continue;
                }
            }
            if (!append(expr))
                return std::nullopt;
        }

        // Other overloads keep their ordinary behavior. Only a statically
        // table-first call establishes the multiple-Canvas contract; an
        // explicitly dynamic first value is not guessed to be a table.
        if (operands.empty() || classify(operands.front().type, normalizer) != Color)
            return std::nullopt;

        size_t flags = 0;
        for (size_t i = 1; i < operands.size(); ++i)
        {
            const unsigned kind = classify(operands[i].type, normalizer);
            if (kind & TooComplex)
                return ClearError{operands[i].location, "love.graphics.clear: color/flag argument type is too complex to establish its ordering"};
            if ((kind & Unavailable) || kind == None)
                return std::nullopt; // Error-suppressed or unreachable value.
            if (kind & Other)
                return ClearError{operands[i].location,
                    "love.graphics.clear: expected a color table or trailing boolean, number, or nil flag; got " + toString(operands[i].type)};
            if ((kind & Color) && flags > 0)
                return ClearError{operands[i].location,
                    "love.graphics.clear: color tables must precede the trailing stencil/depth flags"};
            // For a static union, require every permitted category to obey
            // the sequence. An explicitly any value is a runtime boundary,
            // but known preceding flags still limit where it can fit.
            if ((kind & Flag) || ((kind & Dynamic) && flags > 0))
            {
                if (++flags > 2)
                    return ClearError{operands[i].location,
                        "love.graphics.clear: expected at most two trailing stencil/depth flags"};
            }
        }
        if (tail)
        {
            const auto pack = follow(*tail);
            if (const auto variadic = get<VariadicTypePack>(pack))
            {
                const auto kind = classify(variadic->ty, normalizer);
                if (kind & TooComplex)
                    return ClearError{tailLocation, "love.graphics.clear: variadic color/flag type is too complex to establish its ordering"};
                if (kind == Dynamic || kind == None || (kind & Unavailable))
                    return std::nullopt;
                if (kind & Other)
                    return ClearError{tailLocation,
                        "love.graphics.clear: expected variadic color tables or trailing flags; got " + toString(variadic->ty)};
                if (kind == Color && flags == 0)
                    return std::nullopt;
            }
            return ClearError{tailLocation,
                "love.graphics.clear: variadic color tables must precede flags; the stencil/depth suffix must contain at most two values"};
        }
        return std::nullopt;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        if (!callAlreadyInvalid(*context.callSite, *context.typechecker->module))
            if (auto error = validate(*context.callSite, *context.typechecker->module, context.typechecker->normalizer))
                context.typechecker->reportError(GenericError{error->message}, error->location);
        return false; // Retain upstream's actual subtype/arity checks.
    }
};

inline bool sameType(TypeId left, TypeId right)
{
    SeenSet seen;
    return areEqual(seen, *follow(left), *follow(right));
}

inline bool matchingClearOverload(TypeId type, TypeId catalogTable)
{
    const auto fn = get<FunctionType>(follow(type));
    if (!fn || !fn->generics.empty() || !fn->genericPacks.empty() || fn->hasSelf)
        return false;
    const auto [head, tail] = flatten(fn->argTypes);
    const auto [result, resultTail] = flatten(fn->retTypes);
    if (head.size() != 1 || !tail || !result.empty() || resultTail || !sameType(head.front(), catalogTable))
        return false;
    const auto variadic = get<VariadicTypePack>(follow(*tail));
    const auto options = variadic ? get<UnionType>(follow(variadic->ty)) : nullptr;
    if (!options || options->options.size() != 4)
        return false;
    bool table = false, boolean = false, number = false, nil = false;
    for (const auto option : options->options)
    {
        if (sameType(option, catalogTable))
            table = true;
        else if (const auto primitive = get<PrimitiveType>(follow(option)))
        {
            boolean |= primitive->type == PrimitiveType::Boolean;
            number |= primitive->type == PrimitiveType::Number;
            nil |= primitive->type == PrimitiveType::NilType;
        }
    }
    return table && boolean && number && nil;
}

inline std::optional<TypeId> member(TypeId type, const char* name)
{
    const auto table = get<TableType>(follow(type));
    if (!table)
        return std::nullopt;
    const auto property = table->props.find(name);
    return property == table->props.end() ? std::nullopt : property->second.readTy;
}

inline void registerCatalogTypes(GlobalTypes& globals, NotNull<BuiltinTypes> builtins)
{
    // The pinned parser has no exposed top table/function annotation names.
    // The upstream types themselves are real primitives (used by upstream
    // builtins such as table.freeze). Expose their exact TypeIds only for
    // the generated LÖVE catalog environment.
    for (const auto& [name, type] : {
             std::pair{"TuaLoveCatalogTable", builtins->tableType},
             std::pair{"TuaLoveCatalogFunction", builtins->functionType}})
    {
        if (globals.globalScope->lookupType(name))
            throw std::runtime_error(std::string("Conflicting generated LÖVE type ") + name);
        globals.globalScope->exportedTypeBindings[name] = TypeFun{{}, type};
    }
}

inline bool registerHooks(GlobalTypes& globals, NotNull<BuiltinTypes> builtins)
{
    const auto catalogTable = globals.globalScope->lookupType("TuaLoveCatalogTable");
    const auto catalogFunction = globals.globalScope->lookupType("TuaLoveCatalogFunction");
    if (!catalogTable || !sameType(catalogTable->type, builtins->tableType) ||
        !catalogFunction || !sameType(catalogFunction->type, builtins->functionType))
        throw std::runtime_error("Generated LÖVE catalog must use the native primitive table/function aliases");
    const auto love = tua_ecs_spike::lookupHostBinding(globals, "love");
    if (love)
    {
        registerCallbackAssignments(*love);
        registerSignatureDocumentation(*love);
        registerObjectDocumentation(*globals.globalScope);
    }
    const auto graphics = love ? member(*love, "graphics") : std::nullopt;
    const auto clear = graphics ? member(*graphics, "clear") : std::nullopt;
    if (!clear)
        return false;

    size_t attached = 0;
    auto attach = [&](TypeId type) {
        type = follow(type);
        if (!matchingClearOverload(type, catalogTable->type))
            return;
        const auto fn = get<FunctionType>(type);
        if (fn->magic)
            throw std::runtime_error("Conflicting native LÖVE clear contract");
        attachMagicFunction(type, std::make_shared<ClearColors>());
        ++attached;
    };
    if (const auto intersection = get<IntersectionType>(follow(*clear)))
    {
        for (auto part : intersection->parts)
            attach(part);
    }
    else
        attach(*clear);
    if (attached > 1)
        throw std::runtime_error("Duplicate native LÖVE clear contract");
    return attached == 1;
}

inline bool containsClearHook(TypeId type, unsigned depth = 0)
{
    if (depth >= 32)
        return false;
    type = follow(type);
    if (const auto function = get<FunctionType>(type))
        return function->magic && dynamic_cast<const ClearColors*>(function->magic.get());
    if (const auto overloads = get<IntersectionType>(type))
        for (const auto part : overloads->parts)
            if (containsClearHook(part, depth + 1))
                return true;
    return false;
}

// The declaration context supplies types to unannotated parameters but
// does not validate how LÖVE invokes a registered function. Walk only
// newly checked LÖVE modules that mention the host, using the same
// marked catalog declarations and upstream subtyping for explicit types.
inline void checkCallbackDeclarations(const SourceModule& source, Module& module, GlobalTypes& globals,
    NotNull<BuiltinTypes> builtins, FrontendCancellationToken& cancellation)
{
    const auto host = tua_ecs_spike::lookupHostBinding(globals, "love");
    if (!host || !source.names->get("love").value)
        return;

    struct Visitor : AstVisitor
    {
        Module& module;
        TypeId host;
        NotNull<BuiltinTypes> builtins;
        FrontendCancellationToken& cancellation;
        TypeArena arena;
        InternalErrorReporter ice;
        UnifierSharedState shared{&ice};
        Normalizer normalizer{&arena, builtins, NotNull{&shared}, SolverMode::New};
        TypeCheckLimits limits;
        TypeFunctionRuntime runtime{NotNull{&ice}, NotNull{&limits}};
        Subtyping subtyping{builtins, NotNull{&arena}, NotNull{&normalizer}, NotNull{&runtime}, NotNull{&ice}};

        Visitor(Module& module, TypeId host, NotNull<BuiltinTypes> builtins, FrontendCancellationToken& cancellation)
            : module(module), host(host), builtins(builtins), cancellation(cancellation)
        {
        }

        bool visit(AstNode*) override { return !cancellation.requested(); }
        bool visit(AstType*) override { return false; }

        void report(const Location& location, std::string_view code, const std::string& message)
        {
            module.errors.emplace_back(location, module.name, tua_domain_diagnostics::error(code, message));
        }

        void check(AstStatFunction& declaration)
        {
            auto field = declaration.name->as<AstExprIndexName>();
            const auto receiver = field && field->op == '.' ? field->expr->as<AstExprGlobal>() : nullptr;
            if (!receiver || receiver->name != "love")
                return;
            const auto scope = findScopeAtPosition(module, field->location.begin);
            if (!scope)
                return;
            const auto binding = scope->lookup(Symbol(receiver->name));
            if (!binding || follow(*binding) != follow(host))
                return;

            auto value = member(host, field->index.value);
            if (!value)
            {
                report(field->indexLocation, "TuaLoveUnknownCallback", field->index.value);
                return;
            }
            const auto optional = get<UnionType>(follow(*value));
            if (!optional)
                return;
            for (const auto option : optional->options)
            {
                const auto callback = get<FunctionType>(follow(option));
                if (callback && callback->magic && dynamic_cast<const CallbackAssignment*>(callback->magic.get()))
                {
                    validate(declaration, *field, *callback, NotNull{scope.get()});
                    return;
                }
            }
        }

        void validate(const AstStatFunction& declaration, const AstExprIndexName& field, const FunctionType& callback,
            NotNull<Scope> scope)
        {
            const auto [parameters, tail] = flatten(callback.argTypes);
            if (tail)
                return;
            size_t required = declaration.func->args.size;
            bool incompatible = false;
            for (size_t i = 0; i < declaration.func->args.size; ++i)
            {
                const auto annotation = declaration.func->args.data[i]->annotation;
                const auto actual = annotation ? module.astResolvedTypes.find(annotation) : nullptr;
                if (i < parameters.size())
                {
                    if (actual && !subtyping.isSubtype(parameters[i], *actual, scope).isSubtype)
                        incompatible = true;
                }
                else if (actual && subtyping.isSubtype(builtins->nilType, *actual, scope).isSubtype)
                    --required;
            }
            const std::string name = std::string("LOVE callback `love.") + field.index.value + "`";
            if (required > parameters.size())
                report(field.indexLocation, "TL5006", name + " receives at most " + std::to_string(parameters.size()) +
                    (parameters.size() == 1 ? " parameter" : " parameters") + ", but this declaration requires " + std::to_string(required));
            else if (incompatible)
                report(field.indexLocation, "TuaLoveIncompatibleCallback", field.index.value);
        }

        bool visit(AstStatFunction* declaration) override
        {
            if (cancellation.requested())
                return false;
            check(*declaration);
            return true;
        }
    };
    Visitor visitor{module, *host, builtins, cancellation};
    source.root->visit(&visitor);
}

inline void checkDotMethodCalls(Module& module, FrontendCancellationToken& cancellation)
{
    for (const auto& [expression, _] : module.astTypePacks)
    {
        if (cancellation.requested())
            return;
        const auto call = expression->as<AstExprCall>();
        const auto field = call && !call->self ? call->func->as<AstExprIndexName>() : nullptr;
        if (!field || field->op != '.')
            continue;
        const auto receiver = module.astTypes.find(field->expr);
        const auto object = receiver ? get<ExternType>(follow(*receiver)) : nullptr;
        if (!object || object->definitionModuleName != "@host")
            continue;
        const auto original = module.astOriginalCallTypes.find(field);
        if (!original)
            continue;
        const auto hostMethod = [](TypeId type) {
            const auto fn = get<FunctionType>(follow(type));
            return fn && fn->hasSelf && fn->definition && fn->definition->definitionModuleName == "@host";
        };
        const auto overloads = get<IntersectionType>(follow(*original));
        if (overloads ? !std::all_of(overloads->parts.begin(), overloads->parts.end(), hostMethod) : !hostMethod(*original))
            continue;
        if (call->args.size)
        {
            const auto first = module.astTypes.find(call->args.data[0]);
            // An explicit self is valid in a dot call. Warn only when the
            // first argument is definitely a non-object value; upstream
            // remains responsible for every ordinary arity and type error.
            if (!first)
                continue;
            const auto type = follow(*first);
            if (!get<PrimitiveType>(type) && !get<SingletonType>(type) && !get<TableType>(type))
                continue;
        }
        module.errors.emplace_back(field->indexLocation, module.name,
            tua_domain_diagnostics::error("TuaLoveDotMethod",
                "LOVE method `" + std::string(field->index.value) + "` should be called with `:` so self is passed"));
    }
}

// This pin's TypeChecker2 does not invoke typeCheck on intersection members.
// Apply only the attached overload's relational rule after the upstream
// module check, precisely like the ECS metadata restoration. Each newly
// checked module is visited only when its resolved call map contains this
// actual native overload. Diagnostics live in the retained upstream Module,
// so accumulated dependency errors and warm queries see the same facts.
inline size_t checkOverloadedCalls(const SourceModule& source, Module& module, NotNull<BuiltinTypes> builtins)
{
    bool hasClear = false;
    for (const auto& [_, type] : module.astOriginalCallTypes)
    {
        if (get<IntersectionType>(follow(type)) && containsClearHook(type))
        {
            hasClear = true;
            break;
        }
    }
    if (!hasClear)
        return 0;

    TypeArena scratch;
    InternalErrorReporter ice;
    UnifierSharedState state{&ice};
    state.counters.recursionLimit = 128;
    state.counters.iterationLimit = 10000;
    Normalizer normalizer{&scratch, builtins, NotNull{&state}, SolverMode::New};

    struct Visitor : AstVisitor
    {
        Module& module;
        Normalizer& normalizer;
        size_t calls = 0;
        Visitor(Module& module, Normalizer& normalizer) : module(module), normalizer(normalizer) {}

        bool visit(AstType*) override { return true; }

        bool visit(AstExprCall* call) override
        {
            const auto original = module.astOriginalCallTypes.find(call->func);
            // A selected overload is evidence that ordinary argument
            // checking reached the superset. Do not duplicate diagnostics
            // for calls with no viable ordinary overload. Monomorphic
            // aliases use the real upstream magic typeCheck path.
            if (original && get<IntersectionType>(follow(*original)) && containsClearHook(*original) &&
                module.astOverloadResolvedTypes.find(call))
            {
                ++calls;
                if (!callAlreadyInvalid(*call, module))
                    if (auto error = ClearColors::validate(*call, module, normalizer))
                        module.errors.emplace_back(error->location, module.name, GenericError{error->message});
            }
            return true;
        }
    };
    Visitor visitor{module, normalizer};
    source.root->visit(&visitor);
    return visitor.calls;
}
} // namespace tua_love
