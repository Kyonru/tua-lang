#pragma once

// Source-backed editor facts over the retained upstream Frontend.
// The pinned Luau-LSP cfa5c378's GotoDefinition, SignatureHelp and LuauExt
// operations are the design precedent. These operations consume upstream AST
// identity and checked TypeIds; they do not parse source with another grammar,
// execute project code, or run a separate general-purpose checker.
#include <Luau/AstQuery.h>
#include <Luau/Cancellation.h>
#include <Luau/Clone.h>
#include <Luau/Frontend.h>
#include <Luau/Instantiation2.h>
#include <Luau/Normalize.h>
#include <Luau/Scope.h>
#include <Luau/Subtyping.h>
#include <Luau/TimeTrace.h>
#include <Luau/ToString.h>
#include <Luau/TypeArena.h>
#include <Luau/TypeCheckLimits.h>
#include <Luau/TypeFunctionRuntime.h>
#include <Luau/TypePack.h>
#include <Luau/Unifier.h>
#include <Luau/Unifier2.h>
#include <Luau/VisitType.h>

#include "../domains/projection.hpp"
#include "../domains/signal_index.hpp"
#include "ecs_magic.hpp"
#include "editor_generic_bindings.hpp"
#include "game_magic.hpp"
#include "input_magic.hpp"
#include "i18n_magic.hpp"
#include "audio_magic.hpp"
#include "love_magic.hpp"
#include "save_magic.hpp"
#include "sprite_magic.hpp"
#include "store_magic.hpp"

#include <algorithm>
#include <set>
#include <string>
#include <vector>

namespace tua_doc
{
class Index;
inline const std::vector<std::string>* parameterTagsForType(const Index&, Luau::TypeId);
}

namespace tua_editor
{
using namespace Luau;
using Json = nlohmann::json;

constexpr size_t maxEditorLocations = 512;
constexpr size_t maxTypeGraphNodes = 256;
constexpr size_t maxSignatures = 64;
constexpr size_t maxParameters = 128;
constexpr size_t maxLabelBytes = 8192;

inline bool isRecoveredHover(const Module& module, AstExpr* expression, TypeId type)
{
    for (;;)
    {
        const auto checked = follow(type);
        if (get<ErrorType>(checked))
            return true;
        if (!get<AnyType>(checked))
            return false;
        // A failed receiver can recover to `any` at its member use. Keep
        // authored dynamic receivers visible and follow only the checked AST.
        if (const auto member = expression->as<AstExprIndexName>())
        {
            // A known receiver can also recover after a typo. Use the
            // upstream diagnostic at this access so declared `any` fields
            // and genuinely dynamic keys still produce their real hover.
            if (std::any_of(module.errors.begin(), module.errors.end(), [&](const TypeError& error) {
                    if (!error.location.overlaps(member->indexLocation))
                        return false;
                    if (const auto missing = get<UnknownProperty>(error))
                        return missing->key == member->index.value;
                    if (const auto similar = get<UnknownPropButFoundLikeProp>(error))
                        return similar->key == member->index.value;
                    return false;
                }))
                return true;
            expression = member->expr;
        }
        else if (const auto subscript = expression->as<AstExprIndexExpr>())
            expression = subscript->expr;
        else
            return false;
        const auto receiverType = module.astTypes.find(expression);
        if (!receiverType)
            return false;
        type = *receiverType;
    }
}

inline Json span(const Location& location)
{
    return {{"start", {location.begin.line, location.begin.column}}, {"end", {location.end.line, location.end.column}}};
}

inline std::optional<std::pair<size_t, size_t>> exactSourceInterval(const std::string& source, const Location& location)
{
    try
    {
        const size_t first = tua_domain_spike::offset(source, location.begin);
        const size_t last = tua_domain_spike::offset(source, location.end);
        if (first < last && tua_domain_spike::boundary(source, first) && tua_domain_spike::boundary(source, last))
            return std::pair{first, last};
    }
    catch (const std::runtime_error&)
    {
        // The pinned checker can retain a copied host property's coordinates
        // on a specialized user-owned table. Those are not authored ranges
        // in the claimed module; preserve the type but never invent a link.
    }
    return std::nullopt;
}

// Navigation must not use the diagnostic projection's generated anchors:
// every symbol target must lie wholly in one original copied interval.
inline std::optional<Json> exactProjectedSpan(const tua_domain_spike::ProjectedSource& source, const Location& location)
{
    const auto interval = exactSourceInterval(source.projected, location);
    if (!interval)
        return std::nullopt;
    const auto first = interval->first;
    const auto last = interval->second;

    size_t original = 0;
    size_t projected = 0;
    auto copied = [&](size_t until) -> std::optional<Json> {
        const size_t finish = projected + until - original;
        if (projected <= first && last <= finish)
        {
            const size_t beginOffset = original + first - projected;
            const size_t endOffset = original + last - projected;
            if (!tua_domain_spike::boundary(source.original, beginOffset) || !tua_domain_spike::boundary(source.original, endOffset))
                return std::nullopt;
            return span(Location(tua_domain_spike::positionAt(source.original, beginOffset), tua_domain_spike::positionAt(source.original, endOffset)));
        }
        return std::nullopt;
    };
    for (const auto& edit : source.edits)
    {
        if (auto result = copied(edit.begin))
            return result;
        projected += edit.begin - original + edit.replacement.size();
        original = edit.end;
    }
    return copied(source.original.size());
}

struct LocationCollector
{
    enum class Origin
    {
        CheckedType,
        CurrentDeclaration,
        ModuleEntry,
    };

    const tua_domain_spike::ProjectionMapping& projection;
    const Json& sources;
    const std::string& entry;
    const Json* importPrefixes = nullptr;
    Json locations = Json::array();
    Json omissions = Json::array();

    LocationCollector(const tua_domain_spike::ProjectionMapping& projection, const Json& request)
        : projection(projection), sources(request.at("sources")), entry(request.at("entry").get_ref<const std::string&>())
    {
        if (const auto prefixes = request.find("retainedImportPrefixes"); prefixes != request.end() && prefixes->is_object())
            importPrefixes = &*prefixes;
    }

    void omit(const std::optional<ModuleName>& module, const std::string& reason)
    {
        Json value{{"reason", reason}};
        if (module)
            value["module"] = *module;
        if (omissions.size() >= maxEditorLocations)
            throw std::runtime_error("Editor navigation omission limit exceeded");
        if (std::find(omissions.begin(), omissions.end(), value) == omissions.end())
            omissions.push_back(std::move(value));
    }

    void add(const std::optional<ModuleName>& module, const Location& location, Origin origin = Origin::CheckedType)
    {
        if (!module || module->empty())
        {
            omit(module, "Upstream type location has no declaration module identity");
            return;
        }
        if (!sources.contains(*module))
        {
            omit(module, "Upstream declaration is outside the retained authored/host inputs");
            return;
        }
        Json targetSpan = span(location);
        if (origin != Origin::ModuleEntry)
        {
            if (!(location.begin < location.end))
            {
                omit(module, "Upstream declaration location is empty");
                return;
            }
            if (origin == Origin::CheckedType && importPrefixes && *module != entry)
                if (const auto prefix = importPrefixes->find(*module); prefix != importPrefixes->end())
                {
                    const auto interval = exactSourceInterval(sources.at(*module).get_ref<const std::string&>(), location);
                    if (!interval || interval->second > prefix->get<size_t>())
                    {
                        omit(module, "Retained import declaration has no exact range in the current provider");
                        return;
                    }
                }
            auto projected = projection.modules.find(*module);
            if (projection.applied && projected != projection.modules.end())
            {
                auto exact = exactProjectedSpan(projected->second, location);
                if (!exact)
                {
                    omit(module, "Generated domain declaration has no exact copied authored range");
                    return;
                }
                targetSpan = std::move(*exact);
            }
            else if (!exactSourceInterval(sources.at(*module).get_ref<const std::string&>(), location))
            {
                omit(module, "Upstream declaration position is outside its claimed source");
                return;
            }
        }
        Json value{{"module", *module}, {"span", std::move(targetSpan)}};
        if (origin == Origin::ModuleEntry)
            value["moduleEntry"] = true;
        if (locations.size() >= maxEditorLocations)
            throw std::runtime_error("Editor navigation location limit exceeded");
        if (std::find(locations.begin(), locations.end(), value) == locations.end())
            locations.push_back(std::move(value));
    }

    Json finish(const std::string& operation) &&
    {
        return {{"kind", operation}, {"locations", std::move(locations)}, {"omittedTargets", std::move(omissions)}};
    }
};

inline std::optional<ModuleName> importedModule(const Scope& scope, const Name& name)
{
    for (auto current = &scope; current; current = current->parent.get())
        if (auto it = current->importedModules.find(name); it != current->importedModules.end())
            return it->second;
    return std::nullopt;
}

inline std::optional<Location> aliasLocation(const Scope& scope, const Name& name)
{
    for (auto current = &scope; current; current = current->parent.get())
        if (auto it = current->typeAliasLocations.find(name); it != current->typeAliasLocations.end())
            return it->second;
    return std::nullopt;
}

inline std::optional<Location> aliasNameLocation(const Scope& scope, const Name& name)
{
    for (auto current = &scope; current; current = current->parent.get())
        if (current->privateTypeBindings.count(name) || current->exportedTypeBindings.count(name))
        {
            const auto location = current->typeAliasNameLocations.find(name);
            if (location != current->typeAliasNameLocations.end())
                return location->second;
            return std::nullopt;
        }
    return std::nullopt;
}

inline bool typeAliasTarget(Frontend& frontend, const Module& module, const ModuleName& entry,
    const AstTypeReference& type, Position position, LocationCollector& result)
{
    auto scope = findScopeAtPosition(module, position);
    if (!scope)
        return false;
    if (type.prefix)
    {
        auto owner = importedModule(*scope, type.prefix->value);
        auto imported = owner ? frontend.moduleResolver.getModule(*owner) : nullptr;
        if (!imported)
            return false;
        if (imported->exportedTypeBindings.count(type.name.value))
            if (auto location = aliasNameLocation(*imported->getModuleScope(), type.name.value))
            {
                result.add(owner, *location, LocationCollector::Origin::CurrentDeclaration);
                return true;
            }
    }
    else if (auto location = aliasNameLocation(*scope, type.name.value))
    {
        result.add(entry, *location);
        return true;
    }
    return false;
}

inline bool visitType(std::set<TypeId>& seen, TypeId ty)
{
    if (seen.size() >= maxTypeGraphNodes)
        throw std::runtime_error("Editor navigation type graph limit exceeded");
    return seen.insert(ty).second;
}

inline void typeTargets(TypeId ty, LocationCollector& result, std::set<TypeId>& seen)
{
    ty = follow(ty);
    if (!visitType(seen, ty))
        return;
    if (auto fn = get<FunctionType>(ty))
    {
        if (fn->definition)
            result.add(fn->definition->definitionModuleName, fn->definition->originalNameLocation);
    }
    else if (auto table = get<TableType>(ty))
        result.add(getDefinitionModuleName(ty), table->definitionLocation);
    else if (auto external = get<ExternType>(ty))
    {
        if (external->definitionLocation)
            result.add(getDefinitionModuleName(ty), *external->definitionLocation);
    }
    else if (auto meta = get<MetatableType>(ty))
        typeTargets(meta->table, result, seen);
    else if (auto unionType = get<UnionType>(ty))
        for (TypeId part : unionType->options)
            typeTargets(part, result, seen);
    else if (auto intersection = get<IntersectionType>(ty))
        for (TypeId part : intersection->parts)
            typeTargets(part, result, seen);
}

// Lookup property metadata through upstream table/intersection/union and
// metatable identities. A function-valued __index is not a declaration map:
// do not synthesize target locations from it.
inline bool propertyTargets(TypeId ty, const Name& name, LocationCollector& result, std::set<TypeId>& seen)
{
    ty = follow(ty);
    if (!visitType(seen, ty))
        return false;
    auto fromProps = [&](const TableType::Props& props) {
        auto it = props.find(name);
        if (it == props.end())
            return false;
        const Property& property = it->second;
        auto location = property.location ? property.location : property.typeLocation;
        if (location)
            result.add(getDefinitionModuleName(ty), *location);
        else if (property.readTy)
        {
            std::set<TypeId> propertySeen;
            // A function's original definition is a legitimate declaration
            // even when the enclosing inferred field has no key location.
            if (get<FunctionType>(follow(*property.readTy)))
                typeTargets(*property.readTy, result, propertySeen);
        }
        return true;
    };
    if (auto table = get<TableType>(ty))
        return fromProps(table->props);
    if (auto external = get<ExternType>(ty))
    {
        if (fromProps(external->props))
            return true;
        return external->parent && propertyTargets(*external->parent, name, result, seen);
    }
    if (auto meta = get<MetatableType>(ty))
    {
        if (propertyTargets(meta->table, name, result, seen))
            return true;
        if (auto table = get<TableType>(follow(meta->metatable)))
        {
            auto it = table->props.find("__index");
            if (it != table->props.end() && it->second.readTy)
                return propertyTargets(*it->second.readTy, name, result, seen);
        }
    }
    bool found = false;
    if (auto intersect = get<IntersectionType>(ty))
        for (TypeId part : intersect->parts)
            found |= propertyTargets(part, name, result, seen);
    if (auto unionType = get<UnionType>(ty))
        for (TypeId part : unionType->options)
            found |= propertyTargets(part, name, result, seen);
    return found;
}

struct StoreKey
{
    TypeId state;
    Name name;
    const AstExprConstantString* literal;
};

inline const AstExprConstantString* ecsSchemaLabel(const Module& module, const std::vector<AstNode*>& chain)
{
    if (chain.size() < 3)
        return nullptr;
    const auto label = chain.back()->as<AstExprConstantString>();
    const auto table = chain[chain.size() - 2]->as<AstExprTable>();
    const auto call = chain[chain.size() - 3]->as<AstExprCall>();
    if (!label || !table || !call || tua_ecs_spike::checkedSchema(module, *call) != table)
        return nullptr;
    for (const auto& field : table->items)
        if (field.value == label && field.key && field.key->is<AstExprConstantString>())
            return label;
    return nullptr;
}

struct EcsAliasTarget
{
    ModuleName module;
    Location declaration;
    Location name;
};

inline std::optional<EcsAliasTarget> ecsAliasTarget(Frontend& frontend, const Scope& scope,
    const ModuleName& entry, const tua_ecs_spike::SchemaTypeName& name)
{
    const auto target = [&](const Scope& owner, const ModuleName& module) -> std::optional<EcsAliasTarget> {
        const auto declaration = owner.typeAliasLocations.find(name.alias);
        const auto location = owner.typeAliasNameLocations.find(name.alias);
        if (declaration != owner.typeAliasLocations.end() && location != owner.typeAliasNameLocations.end())
            return EcsAliasTarget{module, declaration->second, location->second};
        return std::nullopt;
    };
    if (name.prefix)
    {
        const auto owner = tua_ecs_spike::importedSchemaScope(scope, name);
        if (!owner)
            return std::nullopt;
        const auto imported = owner->importedModules.find(*name.prefix);
        if (imported == owner->importedModules.end())
            return std::nullopt;
        const auto module = frontend.moduleResolver.getModule(imported->second);
        if (!module || !module->exportedTypeBindings.count(name.alias))
            return std::nullopt;
        return target(*module->getModuleScope(), imported->second);
    }
    else
        for (auto owner = &scope; owner; owner = owner->parent.get())
            if (owner->privateTypeBindings.count(name.alias) || owner->exportedTypeBindings.count(name.alias))
                return target(*owner, entry);
    return std::nullopt;
}

inline std::optional<StoreKey> storeKey(const Module& module, const std::vector<AstNode*>& chain)
{
    if (chain.empty())
        return std::nullopt;
    const auto literal = chain.back()->as<AstExprConstantString>();
    if (!literal)
        return std::nullopt;
    for (size_t index = chain.size() - 1; index > 0; --index)
    {
        const auto parent = chain[index - 1];
        if (parent->is<AstExprGroup>())
            continue;
        if (const auto call = parent->as<AstExprCall>())
            if (const auto watch = tua_store::checkedWatch(module, *call); watch && watch->key == literal)
                return StoreKey{watch->state, Name(literal->value.data, literal->value.size), literal};
        break;
    }
    return std::nullopt;
}

inline void checkedPropertyTargets(const Module& module, const std::vector<AstNode*>& chain,
    Position position, LocationCollector& locations)
{
    // Dot/colon and literal bracket keys share the checked receiver type.
    for (auto it = chain.rbegin(); it != chain.rend(); ++it)
    {
        const AstExpr* receiver = nullptr;
        Name name;
        if (auto index = (*it)->as<AstExprIndexName>(); index && index->indexLocation.containsClosed(position))
        {
            receiver = index->expr;
            name = index->index.value;
        }
        else if (auto index = (*it)->as<AstExprIndexExpr>())
            if (auto literal = index->index->as<AstExprConstantString>(); literal && literal->location.containsClosed(position))
            {
                receiver = index->expr;
                name.assign(literal->value.data, literal->value.size);
            }
        if (receiver)
        {
            if (auto ty = module.astTypes.find(receiver))
            {
                std::set<TypeId> seen;
                propertyTargets(*ty, name, locations, seen);
            }
            return;
        }
    }
}

inline Json navigation(Frontend& frontend, const Module& module, const SourceModule& source,
    const ModuleName& entry, Position position, const std::string& operation,
    const tua_domain_spike::ProjectionMapping& projection, const Json& request)
{
    LocationCollector locations{projection, request};
    const bool typeDefinition = operation == "type-definition";
    auto chain = findAstAncestryOfPosition(source, position, true);
    if (chain.empty())
        return std::move(locations).finish(operation);

    if (const auto label = ecsSchemaLabel(module, chain))
        if (const auto scope = findScopeAtPosition(module, position))
        {
            const auto name = tua_ecs_spike::schemaTypeName({label->value.data, label->value.size});
            if (auto target = ecsAliasTarget(frontend, *scope, entry, name))
                locations.add(target->module, target->name);
            return std::move(locations).finish(operation);
        }

    // Type-reference identity must be checked before a value binding: a
    // namespace-qualified alias can share a spelling with a value local.
    if (auto generic = selectedGenericBinding(module, chain, position))
    {
        locations.add(entry, generic->declaration);
        return std::move(locations).finish(operation);
    }
    for (auto it = chain.rbegin(); it != chain.rend(); ++it)
        if (auto reference = (*it)->as<AstTypeReference>())
        {
            typeAliasTarget(frontend, module, entry, *reference, position, locations);
            return std::move(locations).finish(operation);
        }

    if (typeDefinition)
    {
        auto selected = findExprOrLocalAtPosition(source, position);
        const auto declaration = selected.getLocal();
        const AstLocal* local = declaration;
        if (!local)
            if (auto expr = selected.getExpr())
                if (auto binding = expr->as<AstExprLocal>())
                    local = binding->local;
        const auto ty = findTypeAtPosition(module, source, position);
        if (local && local->annotation)
            if (const auto reference = local->annotation->as<AstTypeReference>())
                if (const auto annotated = module.astResolvedTypes.find(reference);
                    annotated && (declaration || (ty && follow(*annotated) == follow(*ty))) &&
                    typeAliasTarget(frontend, module, entry, *reference, reference->location.begin, locations))
                    return std::move(locations).finish(operation);
        if (ty)
        {
            std::set<TypeId> seen;
            typeTargets(*ty, locations, seen);
        }
        if (locations.locations.empty() && locations.omissions.empty())
            checkedPropertyTargets(module, chain, position, locations);
        return std::move(locations).finish(operation);
    }

    if (auto field = storeKey(module, chain))
    {
        std::set<TypeId> seen;
        propertyTargets(field->state, field->name, locations, seen);
        return std::move(locations).finish(operation);
    }

    // A global may have been reassigned since its scope binding was seeded.
    // Use the expression's checked function and the upstream source range
    // for an anonymous replacement with no declared function name.
    auto exprOrLocal = findExprOrLocalAtPosition(source, position);
    if (const auto expr = exprOrLocal.getExpr(); expr && expr->is<AstExprGlobal>())
        if (const auto type = module.astTypes.find(expr))
            if (const auto function = get<FunctionType>(follow(*type));
                function && function->definition && function->definition->definitionModuleName)
            {
                const auto& definition = *function->definition;
                const auto& name = definition.originalNameLocation;
                locations.add(definition.definitionModuleName,
                    name.begin < name.end ? name : definition.definitionLocation);
                return std::move(locations).finish(operation);
            }

    if (auto binding = findBindingAtPosition(module, source, position))
    {
        // Follow an imported function value to the actual upstream
        // definition; other locals navigate to their lexical binding.
        if (auto function = get<FunctionType>(follow(binding->typeId));
            function && function->definition && function->definition->definitionModuleName)
            locations.add(function->definition->definitionModuleName, function->definition->originalNameLocation);
        else if (binding->location.begin < binding->location.end)
            locations.add(entry, binding->location);
        return std::move(locations).finish(operation);
    }

    // Binding declarations and local references have an exact upstream AST
    // local identity even if a recovered type scope has no Binding entry.
    if (auto local = exprOrLocal.getLocal())
    {
        locations.add(entry, local->location);
        return std::move(locations).finish(operation);
    }
    if (auto expr = exprOrLocal.getExpr())
    {
        if (auto local = expr->as<AstExprLocal>())
        {
            locations.add(entry, local->local->location);
            return std::move(locations).finish(operation);
        }
    }

    // Direct lexical require literals use the host's already resolved
    // module edge, never filesystem resolution.
    if (auto string = chain.back()->as<AstExprConstantString>(); string && chain.size() >= 2)
        if (auto call = chain[chain.size() - 2]->as<AstExprCall>(); call && call->args.size && call->args.data[0] == string)
            if (auto global = call->func->as<AstExprGlobal>(); global && global->name == "require")
            {
                const std::string literal(string->value.data, string->value.size);
                for (const auto& edge : request.at("edges"))
                    if (edge.at("from") == entry && edge.at("literal") == literal)
                    {
                        locations.add(edge.at("to").get<ModuleName>(), Location(Position(0, 0), Position(0, 0)),
                            LocationCollector::Origin::ModuleEntry);
                        return std::move(locations).finish(operation);
                    }
            }

    checkedPropertyTargets(module, chain, position, locations);
    return std::move(locations).finish(operation);
}

inline void collectCallable(TypeId ty, std::vector<TypeId>& functions, std::set<TypeId>& seen)
{
    ty = follow(ty);
    if (!visitType(seen, ty))
        return;
    if (get<FunctionType>(ty))
    {
        if (functions.size() >= maxSignatures)
            throw std::runtime_error("Editor signature overload limit exceeded");
        functions.push_back(ty);
    }
    else if (auto intersection = get<IntersectionType>(ty))
        for (TypeId part : intersection->parts)
            collectCallable(part, functions, seen);
    else if (auto unionType = get<UnionType>(ty))
        for (TypeId part : unionType->options)
            collectCallable(part, functions, seen);
}

inline std::optional<size_t> storeSignatures(const Module& module, const AstExprCall& call,
    TypeId callee, TypeArena& arena, std::vector<TypeId>& functions)
{
    const auto watch = tua_store::checkedWatch(module, call);
    const auto table = watch ? get<TableType>(follow(watch->state)) : nullptr;
    if (!table || table->props.size() > tua_store::maxWatchKeys)
        return std::nullopt;
    const auto original = get<FunctionType>(follow(callee));
    if (!original)
        return std::nullopt;

    const auto current = watch->key ? tua_ecs_spike::literal(watch->key) : std::nullopt;
    std::optional<size_t> selected;
    for (const auto& [name, property] : table->props)
    {
        if (!property.readTy)
            continue;
        const auto key = arena.addType(SingletonType{StringSingleton{name}});
        const auto field = *property.readTy;
        const auto callback = makeFunction(arena, std::nullopt, {field, field, watch->state}, {});
        auto signature = *original;
        signature.argTypes = arena.addTypePack({watch->receiver, key, callback});
        if (current == name)
            selected = functions.size();
        functions.push_back(arena.addType(std::move(signature)));
    }
    return selected;
}

template<typename Type>
std::string renderPublicSignalType(Type type, ToStringOptions& options)
{
    std::string text = toString(type, options);
    const auto& reserved = tua_domain_spike::prefix;
    if (text.find(reserved + "IndexedArg") != std::string::npos || text.find(reserved + "SignalContract") != std::string::npos)
    {
        // Expand only actual private projected argument aliases. This is
        // the upstream type stringifier, not another type resolution pass.
        auto expanded = options;
        expanded.exhaustive = true;
        expanded.hideTableKind = true;
        expanded.ignoreSyntheticName = true;
        text = toString(type, expanded);
    }
    const std::string bus = reserved + "IndexedBus";
    size_t at = 0;
    while ((at = text.find(bus, at)) != std::string::npos)
    {
        size_t end = at + bus.size();
        while (end < text.size() && text[end] >= '0' && text[end] <= '9')
            ++end;
        if (end > at + bus.size())
        {
            text.replace(at, end - at, "SignalBus");
            at += 9;
        }
        else
            at = end;
    }
    return text;
}

inline std::string render(TypeId type, ToStringOptions& options)
{
    options.maxTypeLength = maxLabelBytes;
    options.maxTableLength = maxLabelBytes / 2;
    auto text = renderPublicSignalType(type, options);
    if (text.size() > maxLabelBytes)
        throw std::runtime_error("Editor signature label limit exceeded");
    return text;
}

inline std::string render(TypePackId type, ToStringOptions& options)
{
    options.maxTypeLength = maxLabelBytes;
    options.maxTableLength = maxLabelBytes / 2;
    auto text = renderPublicSignalType(type, options);
    if (text.size() > maxLabelBytes)
        throw std::runtime_error("Editor signature type pack limit exceeded");
    return text;
}

inline Json signature(TypeId ty, bool omitFirst, bool generatedReceiver, size_t activeParameter, const ScopePtr& scope,
    const tua_doc::Index& documentationIndex, const std::vector<std::string>* signalPayloadNames)
{
    auto fn = get<FunctionType>(follow(ty));
    ToStringOptions options;
    options.functionTypeArguments = !generatedReceiver || signalPayloadNames;
    options.hideTableKind = true;
    options.scope = scope;
    Json parameters = Json::array();
    std::vector<TypeId> visibleArguments;
    std::vector<std::optional<FunctionArgument>> signalArgumentNames;
    auto iterator = begin(fn->argTypes);
    size_t index = 0;
    for (; iterator != end(fn->argTypes); iterator++, index++)
    {
        if (omitFirst && index == 0)
            continue;
        visibleArguments.push_back(*iterator);
        std::string label;
        if (signalPayloadNames)
        {
            std::optional<FunctionArgument> argument;
            if (index >= 2 && index - 2 < signalPayloadNames->size())
            {
                const auto& name = (*signalPayloadNames)[index - 2];
                if (!name.empty() && name != "_")
                {
                    label = name + ": ";
                    argument = FunctionArgument{name, {}};
                }
            }
            signalArgumentNames.push_back(std::move(argument));
        }
        else if (!generatedReceiver && index < fn->argNames.size() && fn->argNames[index] && fn->argNames[index]->name != "_")
            label = fn->argNames[index]->name + ": ";
        label += render(*iterator, options);
        if (label.size() > maxLabelBytes || parameters.size() >= maxParameters)
            throw std::runtime_error("Editor signature parameter limit exceeded");
        parameters.push_back({{"label", std::move(label)}});
    }
    if (auto tail = iterator.tail())
    {
        auto vararg = get<VariadicTypePack>(*tail);
        if (!vararg || !vararg->hidden)
        {
            std::string label = "...: " + (vararg ? render(vararg->ty, options) : render(*tail, options));
            if (label.size() > maxLabelBytes || parameters.size() >= maxParameters)
                throw std::runtime_error("Editor signature vararg limit exceeded");
            parameters.push_back({{"label", std::move(label)}});
        }
    }
    // The checked function retains its true receiver type. Rendering a
    // colon/metamethod call hides that implicit receiver in a scratch copy
    // only; it never mutates the upstream module or type arena.
    TypeArena displayArena;
    TypeId display = ty;
    if (omitFirst && index > 0)
    {
        FunctionType view = *fn;
        view.argTypes = displayArena.addTypePack(std::move(visibleArguments), iterator.tail());
        if (signalPayloadNames)
            view.argNames = std::move(signalArgumentNames);
        else if (!view.argNames.empty())
            view.argNames.erase(view.argNames.begin());
        view.hasSelf = false;
        display = displayArena.addType(std::move(view));
    }
    Json result{{"label", render(display, options)}, {"parameters", std::move(parameters)}};
    if (const auto documentation = tua_save::editorDocumentation(ty))
        result["builtinDocumentation"] = documentation;
    else if (const auto documentation = tua_game::editorDocumentation(ty))
        result["builtinDocumentation"] = documentation;
    if (const auto description = tua_love::signatureDocumentation(ty))
        result["loveDocumentation"] = {{"target", description->first}, {"variant", description->second}};
    if (const auto* authored = tua_doc::parameterTagsForType(documentationIndex, ty))
        result["authoredParameterTags"] = *authored;
    if (!result["parameters"].empty())
        result["activeParameter"] = std::min(activeParameter, result["parameters"].size() - 1);
    return result;
}

inline bool hasSignatureArgument(TypeId type, size_t index)
{
    const auto* function = get<FunctionType>(follow(type));
    auto argument = begin(function->argTypes);
    for (size_t slot = 0; argument != end(function->argTypes); ++argument, ++slot)
        if (slot == index)
            return true;
    if (const auto tail = argument.tail())
    {
        const auto* variadic = get<VariadicTypePack>(*tail);
        return !variadic || !variadic->hidden;
    }
    return false;
}

// Pinned Luau-LSP uses an upstream prefix-pack subtype check to highlight an
// overload during incomplete calls. No authored type function reaches this
// operation (the adapter's all-source preflight forbids them). Use a scratch
// arena and bounded native limits; never mutate the checked module.
inline std::optional<size_t> matchIncompleteOverload(Frontend& frontend, const Module& module, const AstExprCall& call,
    const std::vector<TypeId>& functions, bool isMetamethod, std::optional<size_t> expectedArgument, const ScopePtr& scope,
    const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    if (!scope || functions.empty() || cancellation->requested())
        return std::nullopt;
    TypeArena arena;
    InternalErrorReporter ice;
    UnifierSharedState unifier(&ice);
    unifier.counters.recursionLimit = 128;
    unifier.counters.iterationLimit = 10000;
    Normalizer normalizer{&arena, frontend.builtinTypes, NotNull{&unifier}, SolverMode::New};
    TypeCheckLimits limits;
    limits.finishTime = TimeTrace::getClock() + 0.05;
    limits.cancellationToken = cancellation;
    limits.instantiationChildLimit = 10000;
    limits.unifierIterationLimit = 10000;
    TypeFunctionRuntime runtime{NotNull{&ice}, NotNull{&limits}};
    Subtyping subtyping{frontend.builtinTypes, NotNull{&arena}, NotNull{&normalizer}, NotNull{&runtime}, NotNull{&ice}};
    std::vector<TypeId> prefix;
    if (isMetamethod)
    {
        if (auto receiver = module.astTypes.find(call.func))
            prefix.push_back(follow(*receiver));
        else
            return std::nullopt;
    }
    else if (call.self)
        if (auto member = call.func->as<AstExprIndexName>())
            if (auto receiver = module.astTypes.find(member->expr))
                prefix.push_back(follow(*receiver));
    for (auto arg : call.args)
    {
        if (arg->is<AstExprError>())
            break;
        if (auto ty = module.astTypes.find(arg))
            prefix.push_back(follow(*ty));
        else
            break;
    }
    if (prefix.size() > maxParameters)
        return std::nullopt;
    if (prefix.empty() && !expectedArgument)
        for (size_t index = 0; index < functions.size(); ++index)
            if (isEmpty(get<FunctionType>(functions[index])->argTypes))
                return index;
    TypePackId arguments = arena.addTypePack(prefix, frontend.builtinTypes->anyTypePack);
    std::optional<size_t> firstMatch;
    for (size_t index = 0; index < functions.size(); ++index)
    {
        if (cancellation->requested() || TimeTrace::getClock() > *limits.finishTime)
            return std::nullopt;
        auto fn = get<FunctionType>(functions[index]);
        if (subtyping.isSubtype(fn->argTypes, arguments, NotNull{scope.get()}, {}).isSubtype)
        {
            if (!expectedArgument || hasSignatureArgument(functions[index], *expectedArgument))
                return index;
            if (!firstMatch)
                firstMatch = index;
        }
    }
    return firstMatch;
}

// Trusted builders can refine the return pack of an individual call. Display
// that checked pack with the declaration's argument list in a scratch arena.
inline bool hasCheckedDomainSignature(TypeId callee)
{
    const auto translation = tua_i18n::hook(callee);
    return tua_save::isContractBuilder(callee) || (translation && translation->operation == tua_i18n::Operation::Translate);
}

inline TypeId checkedDomainSignature(const Module& module, const AstExprCall& call, TypeId callee, TypeArena& arena)
{
    if (!hasCheckedDomainSignature(callee))
        return callee;
    const auto function = get<FunctionType>(follow(callee));
    if (!function)
        return callee;
    TypePackId result = nullptr;
    if (const auto pack = module.astTypePacks.find(&call))
        result = *pack;
    else if (const auto type = module.astTypes.find(&call))
        result = arena.addTypePack(std::vector<TypeId>{*type});
    if (!result)
        return callee;
    FunctionType view = *function;
    view.retTypes = result;
    return arena.addType(std::move(view));
}

struct SignatureInstantiationLimit
{
};

// Bound the editor projection to one already checked callable.
// The retained frontend owns the persistent host types.
struct SignatureInstantiationGraph : TypeOnceVisitor
{
    FrontendCancellationToken& cancellation;

    explicit SignatureInstantiationGraph(FrontendCancellationToken& cancellation)
        : TypeOnceVisitor("editor signature instantiation", true)
        , cancellation(cancellation)
    {
    }

    bool visit(TypeId type) override
    {
        if (seen.size() > maxTypeGraphNodes || cancellation.requested() || get<LazyType>(type) ||
            get<TypeFunctionInstanceType>(type) || get<BlockedType>(type) || get<PendingExpansionType>(type))
            throw SignatureInstantiationLimit{};
        return !type->persistent;
    }

    bool visit(TypePackId pack) override
    {
        if (seen.size() > maxTypeGraphNodes || cancellation.requested() || get<BlockedTypePack>(pack) ||
            get<TypeFunctionInstanceTypePack>(pack))
            throw SignatureInstantiationLimit{};
        return !pack->persistent;
    }
};

inline TypeId checkedGenericSignature(Frontend& frontend, const Module& module, const SourceModule& source, const AstExprCall& call,
    TypeId declaration, const ScopePtr& scope, const std::shared_ptr<FrontendCancellationToken>& cancellation, TypeArena& arena)
{
    const auto function = get<FunctionType>(declaration);
    if (!function || function->magic || (function->generics.empty() && function->genericPacks.empty()))
        return declaration;
    const auto resolved = module.astOverloadResolvedTypes.find(&call);
    if (!resolved || !get<FunctionType>(follow(*resolved)))
        return declaration;
    if (std::any_of(source.parseErrors.begin(), source.parseErrors.end(),
            [&](const ParseError& error) { return error.getLocation().overlaps(call.location); }) ||
        std::any_of(module.errors.begin(), module.errors.end(),
            [&](const TypeError& error) { return error.location.overlaps(call.location); }))
        return declaration;

    try
    {
        SignatureInstantiationGraph graph(*cancellation);
        graph.traverse(declaration);
        graph.traverse(*resolved);
    }
    catch (const SignatureInstantiationLimit&)
    {
        return declaration;
    }

    CloneState state{frontend.builtinTypes, {}, {}};
    const auto declaredType = clone(declaration, arena, state);
    const auto resolvedType = clone(*resolved, arena, state);
    InternalErrorReporter ice;
    Unifier2 unifier{NotNull{&arena}, frontend.builtinTypes, NotNull{scope.get()}, NotNull{&ice}};
    unifier.recursionLimit = 128;
    if (unifier.unify(declaredType, resolvedType) != UnifyResult::Ok || !unifier.incompleteSubtypes.empty() ||
        (unifier.genericSubstitutions.empty() && unifier.genericPackSubstitutions.empty()) || cancellation->requested())
        return declaration;

    UnifierSharedState sharedState(&ice);
    sharedState.counters.recursionLimit = 128;
    sharedState.counters.iterationLimit = 10000;
    Normalizer normalizer{&arena, frontend.builtinTypes, NotNull{&sharedState}, SolverMode::New};
    TypeCheckLimits limits;
    limits.finishTime = TimeTrace::getClock() + 0.05;
    limits.cancellationToken = cancellation;
    limits.instantiationChildLimit = 10000;
    limits.unifierIterationLimit = 10000;
    TypeFunctionRuntime runtime{NotNull{&ice}, NotNull{&limits}};
    Subtyping subtyping{frontend.builtinTypes, NotNull{&arena}, NotNull{&normalizer}, NotNull{&runtime}, NotNull{&ice}};
    Instantiation2 instantiation{&arena, std::move(unifier.genericSubstitutions), std::move(unifier.genericPackSubstitutions),
        NotNull{&subtyping}, NotNull{scope.get()}};
    const auto arguments = instantiation.substitute(get<FunctionType>(declaredType)->argTypes);
    if (!arguments || cancellation->requested())
        return declaration;

    // Preserve the declared names, optional arguments and documentation. The
    // solver's call type provides the result pack, including multiple results.
    FunctionType view = *function;
    view.argTypes = *arguments;
    view.retTypes = get<FunctionType>(follow(*resolved))->retTypes;
    view.generics.clear();
    view.genericPacks.clear();
    return arena.addType(std::move(view));
}

inline std::optional<Location> explicitAnyReceiver(const Module& module, const AstExpr* expression)
{
    if (!expression)
        return std::nullopt;
    const AstExpr* receiver = nullptr;
    if (const auto field = expression->as<AstExprIndexName>())
        receiver = field->expr;
    else if (const auto index = expression->as<AstExprIndexExpr>())
        receiver = index->expr;
    const auto binding = receiver ? receiver->as<AstExprLocal>() : nullptr;
    if (!binding || !binding->local->annotation)
        return std::nullopt;
    const auto actual = module.astTypes.find(receiver);
    const auto annotation = module.astResolvedTypes.find(binding->local->annotation);
    if (!actual || !annotation || !get<AnyType>(follow(*actual)) || !get<AnyType>(follow(*annotation)))
        return std::nullopt;
    return binding->local->annotation->location;
}

inline Json signatureHelp(Frontend& frontend, const Module& module, const SourceModule& source, const ModuleName& entry,
    Position position, const tua_domain_spike::ProjectionMapping& projection,
    const std::shared_ptr<FrontendCancellationToken>& cancellation, const tua_doc::Index& documentationIndex,
    const tua_domain_spike::SignalIndexCache& signalIndex)
{
    Json result{{"kind", "signature"}, {"signatures", Json::array()}};
    auto chain = findAstAncestryOfPosition(source, position, true);
    const AstExprCall* call = nullptr;
    for (auto it = chain.rbegin(); it != chain.rend(); ++it)
    {
        if (auto candidate = (*it)->as<AstExprCall>(); candidate && candidate->argLocation.containsClosed(position))
        {
            call = candidate;
            break;
        }
        if (auto callback = (*it)->as<AstExprFunction>(); callback && callback->body &&
            callback->body->location.contains(position))
            break;
    }
    auto scope = findScopeAtPosition(module, position);
    if (!call || !scope || cancellation->requested())
        return result;

    auto callee = module.astOriginalCallTypes.find(call->func);
    if (!callee)
        callee = module.astTypes.find(call->func);
    if (!callee)
        return result;
    std::vector<TypeId> functions;
    TypeArena editorTypes;
    auto activeSignature = storeSignatures(module, *call, *callee, editorTypes, functions);
    if (functions.empty())
    {
        std::set<TypeId> seen;
        const auto domainSignature = tua_sprite::editorSignature(module, *call).value_or(
            tua_audio::editorSignature(module, *call).value_or(
                tua_input::editorSignature(module, *call).value_or(
                    checkedDomainSignature(module, *call, *callee, editorTypes))));
        collectCallable(domainSignature, functions, seen);
    }

    auto rawCallee = module.astTypes.find(call->func);
    const bool isMetamethod = rawCallee && !get<FunctionType>(follow(*rawCallee)) &&
        !get<IntersectionType>(follow(*rawCallee)) && !get<UnionType>(follow(*rawCallee)) && !functions.empty();
    // Signal projection inserts a trusted selector taking the original
    // receiver explicitly. Qualify this identity with both the projection
    // source map and the reserved generated selector symbol; an authored
    // function spelling cannot activate it. Show the authored argument list.
    bool generatedReceiver = false;
    const std::vector<std::string>* signalPayloadNames = nullptr;
    if (projection.applied && projection.sourceAwareSignalIndex)
    {
        auto mapped = projection.modules.find(entry);
        if (mapped != projection.modules.end())
        {
            // Literal payload selectors are generated globals; nonliteral
            // contracts generate typed locals. Both have trusted inserted
            // callee bytes and the same reserved selector identity.
            std::string name;
            if (auto local = call->func->as<AstExprLocal>())
                name = local->local->name.value;
            else if (auto global = call->func->as<AstExprGlobal>())
                name = global->name.value;
            generatedReceiver = name.rfind(tua_domain_spike::prefix + "IndexedUse", 0) == 0 &&
                !exactProjectedSpan(mapped->second, call->func->location);
            if (generatedReceiver)
                if (const auto emitter = signalIndex.editorEmitters.find(name); emitter != signalIndex.editorEmitters.end())
                    signalPayloadNames = &signalIndex.editorPayloadNames.at(emitter->second);
        }
    }
    const bool omitFirst = call->self || isMetamethod || generatedReceiver;

    size_t activeParameter = 0;
    for (auto arg : call->args)
    {
        if (arg->location.containsClosed(position) || position < arg->location.begin)
            break;
        ++activeParameter;
    }

    // The solver may resolve the shorter overload using the completed
    // arguments. A recovered argument after a comma belongs to a visible
    // slot in the signature being presented.
    const bool recoveredArgument = activeParameter < call->args.size && call->args.data[activeParameter]->is<AstExprError>();
    // With an editor-inserted closing parenthesis, the pinned parser
    // reports the same missing slot on the closer without an error node.
    const bool trailingComma = activeParameter == call->args.size && activeParameter > 0 &&
        std::any_of(source.parseErrors.begin(), source.parseErrors.end(), [&](const ParseError& error) {
            const auto location = error.getLocation();
            return location.begin == position && location.end == call->argLocation.end &&
                error.getMessage() == "Expected expression after ',' but got ')' instead";
        });
    const bool completingArgument = activeParameter > 0 && (recoveredArgument || trailingComma);
    if (generatedReceiver && activeParameter > 0)
        --activeParameter;
    const auto expectedArgument = completingArgument
        ? std::optional<size_t>{activeParameter + size_t(omitFirst)}
        : std::nullopt;

    if (auto resolved = module.astOverloadResolvedTypes.find(call); !activeSignature && resolved)
    {
        auto selected = follow(*resolved);
        auto match = std::find(functions.begin(), functions.end(), selected);
        if (match != functions.end())
            activeSignature = size_t(match - functions.begin());
        // A solved call type can be an instantiated argument/result pack
        // without declaration parameter names. Never add that ephemeral
        // call shape as a fake extra overload. The original callable keeps
        // its full declared signature; upstream prefix subtyping below
        // selects among its alternatives when pointer identity differs.
    }
    if (!activeSignature && functions.size() == 1)
        activeSignature = 0;
    if (!activeSignature || (functions.size() > 1 && expectedArgument && !hasSignatureArgument(functions[*activeSignature], *expectedArgument)))
    {
        auto matched = matchIncompleteOverload(frontend, module, *call, functions, isMetamethod, expectedArgument, scope, cancellation);
        if (!activeSignature || (matched && expectedArgument && hasSignatureArgument(functions[*matched], *expectedArgument)))
            activeSignature = matched;
    }

    const bool argumentsCompleteAtCursor = call->args.size > 0 && call->args.data[call->args.size - 1]->location.end <= position;
    if (argumentsCompleteAtCursor && !completingArgument && !generatedReceiver && !isMetamethod && functions.size() == 1 &&
        functions.front() == follow(*callee))
        functions.front() = checkedGenericSignature(frontend, module, source, *call, functions.front(), scope, cancellation, editorTypes);

    for (TypeId function : functions)
    {
        if (cancellation->requested())
            return {{"kind", "signature"}, {"signatures", Json::array()}};
        result["signatures"].push_back(signature(function, omitFirst, generatedReceiver, activeParameter, scope,
            documentationIndex, signalPayloadNames));
    }
    if (activeSignature)
    {
        result["activeSignature"] = *activeSignature;
        const Json& selected = result["signatures"].at(*activeSignature);
        if (selected.contains("activeParameter"))
            result["activeParameter"] = selected.at("activeParameter");
    }
    return result;
}

inline Json details(Frontend& frontend, const Module& module, const SourceModule& source, const ModuleName& entry,
    Position position, const std::string& operation, const tua_domain_spike::ProjectionMapping& projection,
    const std::shared_ptr<FrontendCancellationToken>& cancellation, const Json& request)
{
    if (operation == "definition" || operation == "type-definition")
        return navigation(frontend, module, source, entry, position, operation, projection, request);
    throw std::runtime_error("Unknown upstream editor operation");
}
} // namespace tua_editor
