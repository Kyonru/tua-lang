#pragma once

#include "readonly_magic.hpp"

// Read-only operands of the stock library still use the active upstream
// function bindings and actual TypeIds. The borrow relation does not turn a
// mutable destination into a writable view or widen nested payload values.
namespace tua_readonly
{
enum class LibraryRead { RawGet, Concat, Unpack, Length, Move };

struct ReaderHook final : MagicFunction
{
    LibraryRead kind;
    std::shared_ptr<MagicFunction> previous;
    explicit ReaderHook(LibraryRead kind, std::shared_ptr<MagicFunction> previous)
        : kind(kind), previous(std::move(previous)) {}

    std::optional<WithPredicate<TypePackId>> handleOldSolver(TypeChecker& checker,
        const std::shared_ptr<Scope>& scope, const AstExprCall& call, WithPredicate<TypePackId> arguments) override
    {
        return previous ? previous->handleOldSolver(checker, scope, call, std::move(arguments)) : std::nullopt;
    }
    void refine(const MagicRefinementContext& context) override
    {
        if (previous)
            previous->refine(context);
    }

    std::optional<TableIndexer> array(TypeId type) const
    {
        const auto record = get<TableType>(follow(type));
        if (!record || !record->indexer)
            return std::nullopt;
        return record->indexer;
    }

    std::optional<TypeId> rawValue(TypeId source, const AstExprCall& call, TypeArena& arena, NotNull<BuiltinTypes> builtins) const
    {
        const auto record = get<TableType>(follow(source));
        if (!record)
            return std::nullopt;
        if (call.args.size >= 2)
            if (auto key = call.args.data[1]->as<AstExprConstantString>())
            {
                const std::string name(key->value.data, key->value.size);
                if (auto field = record->props.find(name); field != record->props.end() && field->second.readTy)
                    return *field->second.readTy;
                if (!record->indexer)
                    return builtins->nilType;
            }
        if (record->indexer)
            return record->indexer->indexResultType;
        std::vector<TypeId> alternatives;
        for (const auto& [_, property] : record->props)
            if (property.readTy)
                alternatives.push_back(*property.readTy);
        if (alternatives.empty())
            return builtins->nilType;
        return alternatives.size() == 1 ? alternatives.front() : arena.addType(UnionType{std::move(alternatives)});
    }

    bool eligible(const AstExprCall& call, const std::vector<TypeId>& args) const
    {
        if (call.self || args.empty() || !isView(args.front()))
            return false;
        // A default/nullable destination mutates the borrowed source.
        // Preserve its normal rejection rather than accepting table.move.
        return kind != LibraryRead::Move ||
            (args.size() == 5 && call.args.size == 5 &&
             get<TableType>(follow(args[4])) && !isView(args[4]));
    }

    bool infer(const MagicFunctionCallContext& context) override
    {
        const auto [args, tail] = flatten(context.arguments);
        if (!eligible(*context.callSite, args) || tail)
            return previous && previous->infer(context);
        auto& arena = *context.solver->arena;
        const auto builtins = context.solver->builtinTypes;
        TypePackId result = nullptr;
        switch (kind)
        {
        case LibraryRead::Concat:
            result = arena.addTypePack({builtins->stringType});
            break;
        case LibraryRead::Length:
            result = arena.addTypePack({builtins->numberType});
            break;
        case LibraryRead::Move:
            result = arena.addTypePack({args[4]});
            break;
        case LibraryRead::RawGet:
            if (auto value = rawValue(args.front(), *context.callSite, arena, builtins))
                result = arena.addTypePack({makeOption(builtins, arena, *value)});
            break;
        case LibraryRead::Unpack:
            if (auto entry = array(args.front()))
                result = arena.addTypePack(VariadicTypePack{entry->indexResultType});
            break;
        }
        if (!result)
            return previous && previous->infer(context);
        asMutable(context.result)->ty.emplace<BoundTypePack>(result);
        return true;
    }

    bool typeCheck(const MagicFunctionTypeCheckContext& context) override
    {
        const auto flattened = flatten(context.arguments);
        const auto& args = flattened.first;
        if (!eligible(*context.callSite, args) || flattened.second)
            return previous && previous->typeCheck(context);
        const auto builtins = context.builtinTypes;
        auto& arena = context.typechecker->module->internalTypes;
        auto report = [&](std::string message, Location at) {
            context.typechecker->reportError(GenericError{std::move(message)}, at);
        };
        size_t minimum = 1, maximum = 1;
        switch (kind)
        {
        case LibraryRead::RawGet: minimum = maximum = 2; break;
        case LibraryRead::Concat: maximum = 4; break;
        case LibraryRead::Unpack: maximum = 3; break;
        case LibraryRead::Length: break;
        case LibraryRead::Move: minimum = maximum = 5; break;
        }
        if (args.size() < minimum || args.size() > maximum)
        {
            report("Invalid read-only library argument count", context.callSite->location);
            return true;
        }
        auto at = [&](size_t index) {
            return index < context.callSite->args.size ? context.callSite->args.data[index]->location : context.callSite->location;
        };
        auto check = [&](size_t index, TypeId expected) {
            if (index < args.size())
                context.typechecker->testIsSubtype(args[index], expected, at(index));
        };
        const auto entry = array(args.front());
        if (kind == LibraryRead::RawGet)
        {
            if (entry)
                check(1, entry->indexType);
            else if (!get<TableType>(follow(args.front())))
                report("rawget requires a read-only record or dictionary", at(0));
            return true;
        }
        if (!entry)
        {
            report("Read-only library operation requires an indexed collection", at(0));
            return true;
        }
        context.typechecker->testIsSubtype(builtins->numberType, entry->indexType, at(0));
        if (kind == LibraryRead::Concat)
        {
            auto expected = arena.addType(UnionType{{builtins->stringType, builtins->numberType}});
            context.typechecker->testIsSubtype(entry->indexResultType, expected, at(0));
            check(1, makeOption(builtins, arena, builtins->stringType));
            check(2, makeOption(builtins, arena, builtins->numberType));
            check(3, makeOption(builtins, arena, builtins->numberType));
        }
        else if (kind == LibraryRead::Unpack)
        {
            check(1, makeOption(builtins, arena, builtins->numberType));
            check(2, makeOption(builtins, arena, builtins->numberType));
        }
        else if (kind == LibraryRead::Move)
        {
            for (size_t index = 1; index <= 3; ++index)
                check(index, builtins->numberType);
            const auto destination = array(args[4]);
            if (!destination)
                report("table.move requires a writable indexed destination", at(4));
            else
            {
                context.typechecker->testIsSubtype(builtins->numberType, destination->indexType, at(4));
                context.typechecker->testIsSubtype(entry->indexResultType, destination->indexResultType, at(4));
            }
        }
        return true;
    }
};

inline void registerReaderHooks(GlobalTypes& globals)
{
    auto attach = [](TypeId type, LibraryRead kind) {
        type = follow(type);
        if (auto function = get<FunctionType>(type))
            attachMagicFunction(type, std::make_shared<ReaderHook>(kind, function->magic));
    };
    for (const auto& [name, kind] : std::map<std::string, LibraryRead>{
        {"rawget", LibraryRead::RawGet}, {"unpack", LibraryRead::Unpack}})
        if (auto binding = tryGetGlobalBindingRef(globals, name.c_str()))
            attach(binding->typeId, kind);
    if (const auto binding = tryGetGlobalBindingRef(globals, "table"))
        if (const auto record = get<TableType>(follow(binding->typeId)))
            for (const auto& [name, kind] : std::map<std::string, LibraryRead>{
                {"concat", LibraryRead::Concat}, {"unpack", LibraryRead::Unpack},
                {"maxn", LibraryRead::Length}, {"getn", LibraryRead::Length}, {"move", LibraryRead::Move}})
                if (auto member = record->props.find(name); member != record->props.end() && member->second.readTy)
                    attach(*member->second.readTy, kind);
}
}
