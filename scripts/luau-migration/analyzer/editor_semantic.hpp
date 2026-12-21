#pragma once

// Dense semantic tokens from checked upstream AST and retained type facts.
// The pinned Luau-LSP SemanticTokens.cpp visitor is the precedent; exact AST
// name locations replace its punctuation assumptions. No inference pass.
#include "editor_source_index.hpp"
#include "editor_property_references.hpp"
#include "editor_type_references.hpp"
#include "document_annotations.hpp"

#include <Luau/GlobalTypes.h>

namespace tua_editor
{
constexpr size_t maxSemanticTokens = 65536;

enum TokenModifier : unsigned
{
    TokenDeclaration = 1 << 0,
    TokenReadonly = 1 << 1,
    TokenDeprecated = 1 << 2,
    TokenModification = 1 << 3,
    TokenDefaultLibrary = 1 << 4,
    TokenChain1 = 1 << 5,
};

inline std::string classifyCallable(TypeId type, const std::string& fallback, size_t& remaining, size_t depth = 0)
{
    if (!type || depth > 16 || remaining == 0)
        return fallback;
    --remaining;
    type = follow(type);
    if (auto function = get<FunctionType>(type))
        return function->hasSelf || (!function->argNames.empty() && function->argNames.front() &&
            function->argNames.front()->name == "self") ? "method" : "function";
    const std::vector<TypeId>* parts = nullptr;
    if (auto intersection = get<IntersectionType>(type))
        parts = &intersection->parts;
    else if (auto unionType = get<UnionType>(type))
        parts = &unionType->options;
    if (!parts || parts->empty() || parts->size() > maxSignatures)
        return fallback;
    std::string common = classifyCallable(parts->front(), fallback, remaining, depth + 1);
    return std::all_of(parts->begin(), parts->end(), [&](TypeId part) {
        return classifyCallable(part, fallback, remaining, depth + 1) == common;
    }) ? common : fallback;
}

inline std::string callableKind(TypeId type, const std::string& fallback)
{
    size_t remaining = maxTypeGraphNodes;
    return classifyCallable(type, fallback, remaining);
}

inline unsigned deprecatedType(TypeId type, const tua_doc::Index& annotations)
{
    if (type)
        if (auto function = get<FunctionType>(follow(type)); function && function->isDeprecatedFunction)
            return TokenDeprecated;
    if (const auto* tags = annotations.forType(type); tags && tags->deprecated)
        return TokenDeprecated;
    return 0;
}

// Metadata is read only from an actual checked receiver property. Ambiguous
// unions/unknown indexers do not acquire guessed readonly/deprecation flags.
inline const Property* semanticProperty(TypeId type, const Name& name, size_t depth = 0)
{
    if (!type || depth > 16)
        return nullptr;
    type = follow(type);
    if (auto table = get<TableType>(type))
    {
        auto found = table->props.find(name);
        return found == table->props.end() ? nullptr : &found->second;
    }
    if (auto external = get<ExternType>(type))
        return lookupExternTypeProp(external, name);
    if (auto metatable = get<MetatableType>(type))
    {
        if (auto own = semanticProperty(metatable->table, name, depth + 1))
            return own;
        if (auto meta = get<TableType>(follow(metatable->metatable)))
        {
            auto index = meta->props.find("__index");
            if (index != meta->props.end() && index->second.readTy)
                return semanticProperty(*index->second.readTy, name, depth + 1);
        }
    }
    return nullptr;
}

inline size_t propertyDepth(AstExpr* expression, size_t depth = 0)
{
    if (depth > 64)
        return 0;
    if (auto member = expression->as<AstExprIndexName>())
        return 1 + propertyDepth(member->expr, depth + 1);
    if (auto member = expression->as<AstExprIndexExpr>())
        return propertyDepth(member->expr, depth + 1);
    if (auto call = expression->as<AstExprCall>())
        return propertyDepth(call->func, depth + 1);
    if (auto group = expression->as<AstExprGroup>())
        return propertyDepth(group->expr, depth + 1);
    return 0;
}

struct SemanticTokenFact
{
    Location location;
    std::string kind;
    unsigned modifiers = 0;
};

struct SemanticVisitor : AstVisitor
{
    Frontend& frontend;
    const Module& module;
    const IndexedEditorSource& view;
    const tua_doc::Index& annotations;
    std::shared_ptr<FrontendCancellationToken> cancellation;
    std::optional<Location> requested;
    const std::map<std::string, Location>* projectedMethods;
    std::map<std::pair<Position, Position>, SemanticTokenFact> tokens;
    std::map<std::string, const Binding*> builtins;
    std::set<std::pair<Position, Position>> imports;
    std::set<AstLocal*> parameters;
    std::map<const AstExpr*, unsigned> writes;
    size_t visited = 0;

    SemanticVisitor(Frontend& frontend, const Module& module, const IndexedEditorSource& view, const ScopePtr& globalScope,
        std::shared_ptr<FrontendCancellationToken> cancellation, std::optional<Location> requested,
        const Json& facts, const std::map<std::string, Location>* projectedMethods, const tua_doc::Index& annotations)
        : frontend(frontend), module(module), view(view), annotations(annotations), cancellation(std::move(cancellation)), requested(requested),
          projectedMethods(projectedMethods)
    {
        for (auto scope = globalScope; scope; scope = scope->parent)
            for (const auto& [symbol, binding] : scope->bindings)
                if (!symbol.local && symbol.global.value)
                    builtins.emplace(symbol.global.value, &binding);
        if (facts.contains("globalUses"))
            for (const auto& fact : facts.at("globalUses"))
                if (fact.value("write", false))
                    builtins.erase(fact.at("name").get<std::string>());
        if (facts.contains("projectOwnedHelpers"))
            for (const auto& name : facts.at("projectOwnedHelpers"))
                builtins.erase(name.get<std::string>());
        if (facts.contains("importBindings"))
            for (const auto& fact : facts.at("importBindings"))
            {
                const auto binding = readEditorSpan(fact.at("binding"));
                imports.emplace(binding.begin, binding.end);
            }
    }

    bool step()
    {
        if (++visited > 500000)
            throw std::runtime_error("Semantic token AST visit bound exceeded");
        return !cancellation->requested();
    }
    bool visit(AstNode*) override { return step(); }
    bool visit(AstType*) override { return step(); }
    bool visit(AstTypePack*) override { return step(); }

    TypeId type(const AstExpr* expression) const
    {
        if (auto type = module.astTypes.find(expression))
            return *type;
        return nullptr;
    }

    unsigned writeModifiers(const AstExpr* expression) const
    {
        auto write = writes.find(expression);
        return write == writes.end() ? 0 : write->second;
    }

    unsigned deprecatedDeclaration(const ModuleName& owner, Position position) const
    {
        const auto* annotation = annotations.at(owner, position);
        return annotation && annotation->deprecated ? TokenDeprecated : 0;
    }

    void addAuthored(const Location& location, std::string kind, unsigned modifiers = 0)
    {
        const auto first = view.authored.offset(location.begin);
        const auto last = view.authored.offset(location.end);
        if (!first || !last || *last <= *first || location.begin.line != location.end.line ||
            (requested && (location.end <= requested->begin || requested->end <= location.begin)))
            return;
        const auto key = std::make_pair(location.begin, location.end);
        if (auto previous = tokens.find(key); previous != tokens.end())
        {
            previous->second.modifiers |= modifiers;
            return;
        }
        if (tokens.size() >= maxSemanticTokens)
            throw std::runtime_error("Semantic token result exceeds 65536 authored ranges");
        tokens.emplace(key, SemanticTokenFact{location, std::move(kind), modifiers});
    }

    void add(const Location& location, std::string kind, unsigned modifiers = 0)
    {
        if (auto actual = view.exact(location))
            addAuthored(*actual, std::move(kind), modifiers);
    }

    void exactName(const Location& location, const char* name, const std::string& kind, unsigned modifiers = 0)
    {
        if (name && view.spelling(location) == name)
            add(location, kind, modifiers);
    }

    void leadingName(const Location& location, const char* name, const std::string& kind, unsigned modifiers = 0)
    {
        if (!name || !*name)
            return;
        // AstGenericTypePack includes the ellipsis/default syntax. Verify
        // its name's exact prefix, never highlight punctuation.
        const Location exact(location.begin, unsigned(strlen(name)));
        if (exact.end <= location.end)
            exactName(exact, name, kind, modifiers);
    }

    std::string localKind(AstLocal* local, TypeId type) const
    {
        if (imports.count({local->location.begin, local->location.end}))
            return "module";
        return callableKind(type, parameters.count(local) ? "parameter" : "variable");
    }

    void local(AstLocal* local, const ScopePtr& scope, std::optional<std::string> kind = std::nullopt)
    {
        if (local)
        {
            auto type = scope ? scope->lookup(local) : std::nullopt;
            const auto ty = type.value_or(nullptr);
            exactName(local->location, local->name.value, kind.value_or(localKind(local, ty)),
                TokenDeclaration | deprecatedType(ty, annotations));
        }
    }

    bool visit(AstStatLocal* node) override
    {
        if (!step())
            return false;
        auto scope = findScopeAtPosition(module, node->location.begin);
        for (auto variable : node->vars)
            local(variable, scope);
        return true;
    }
    bool visit(AstStatLocalFunction* node) override
    {
        if (!step())
            return false;
        local(node->name, findScopeAtPosition(module, node->location.begin), "function");
        return true;
    }
    bool visit(AstExprFunction* node) override
    {
        if (!step())
            return false;
        if (node->self)
            parameters.insert(node->self);
        auto scope = findScopeAtPosition(module, node->body ? node->body->location.begin : node->location.begin);
        for (auto argument : node->args)
        {
            parameters.insert(argument);
            local(argument, scope, "parameter");
        }
        return true;
    }
    bool visit(AstStatFor* node) override
    {
        if (!step())
            return false;
        local(node->var, findScopeAtPosition(module, node->body ? node->body->location.begin : node->location.begin));
        return true;
    }
    bool visit(AstStatForIn* node) override
    {
        if (!step())
            return false;
        auto scope = findScopeAtPosition(module, node->body ? node->body->location.begin : node->location.begin);
        for (auto variable : node->vars)
            local(variable, scope);
        return true;
    }
    bool visit(AstStatAssign* node) override
    {
        for (auto variable : node->vars)
            writes[variable] = TokenModification;
        return step();
    }
    bool visit(AstStatCompoundAssign* node) override
    {
        writes[node->var] = TokenModification;
        return step();
    }
    bool visit(AstStatFunction* node) override
    {
        writes[node->name] = TokenDeclaration | TokenModification;
        return step();
    }
    bool visit(AstExprLocal* node) override
    {
        if (!step())
            return false;
        const auto ty = type(node);
        exactName(node->location, node->local->name.value, localKind(node->local, ty),
            deprecatedType(ty, annotations) | writeModifiers(node));
        return true;
    }
    bool visit(AstExprGlobal* node) override
    {
        if (!step())
            return false;
        if (!node->name.value)
            return true;
        const auto ty = type(node);
        auto kind = callableKind(ty, "global");
        unsigned modifiers = deprecatedType(ty, annotations) | writeModifiers(node);
        if (auto builtin = builtins.find(node->name.value); builtin != builtins.end())
        {
            kind = callableKind(builtin->second->typeId, kind);
            modifiers |= TokenDefaultLibrary | TokenReadonly;
            if (builtin->second->deprecated)
                modifiers |= TokenDeprecated;
        }
        exactName(node->location, node->name.value, kind, modifiers);
        return true;
    }

    void member(const Location& location, const Name& name, AstExpr* receiver, AstExpr* node, size_t depth, bool self = false)
    {
        auto exact = view.property(location, name);
        if (!exact)
            return;
        const TypeId ty = type(node);
        auto kind = callableKind(ty, "property");
        if (self && kind == "function")
            kind = "method";
        unsigned modifiers = deprecatedType(ty, annotations) | writeModifiers(node);
        if (const auto* tags = annotations.forProperty(type(receiver), name); tags && tags->deprecated)
            modifiers |= TokenDeprecated;
        if (auto property = semanticProperty(type(receiver), name))
        {
            if (property->deprecated)
                modifiers |= TokenDeprecated;
            if (!property->writeTy)
                modifiers |= TokenReadonly;
        }
        if (auto global = receiver->as<AstExprGlobal>(); global && global->name.value && builtins.count(global->name.value))
            modifiers |= TokenDefaultLibrary;
        if (kind == "property" && depth)
            modifiers |= TokenChain1 << ((depth - 1) % 4);
        add(*exact, kind, modifiers);
    }

    bool visit(AstExprIndexName* node) override
    {
        if (!step())
            return false;
        if (node->index.value)
            member(node->indexLocation, node->index.value, node->expr, node, propertyDepth(node), node->op == ':');
        return true;
    }
    bool visit(AstExprIndexExpr* node) override
    {
        if (!step())
            return false;
        if (auto key = node->index->as<AstExprConstantString>())
            member(key->location, Name(key->value.data, key->value.size), node->expr, node, 0);
        return true;
    }
    bool visit(AstExprCall* node) override
    {
        if (!step())
            return false;
        if (auto global = node->func->as<AstExprGlobal>(); global && global->name.value &&
            std::string_view(global->name.value) == "require" && builtins.count("require") &&
            !node->self && node->args.size == 1)
            if (auto literal = node->args.data[0]->as<AstExprConstantString>())
                if (auto exact = view.property(literal->location, std::string_view(literal->value.data, literal->value.size)))
                    add(*exact, "module");

        if (!projectedMethods || view.exact(node->func->location))
            return true;
        std::string name;
        if (auto local = node->func->as<AstExprLocal>(); local && local->local->name.value)
            name = local->local->name.value;
        else if (auto global = node->func->as<AstExprGlobal>(); global && global->name.value)
            name = global->name.value;
        auto method = projectedMethods->find(name);
        if (method != projectedMethods->end())
        {
            const auto original = module.astOriginalCallTypes.find(node->func);
            const TypeId callable = original ? *original : type(node->func);
            // Only the actual checked trusted selector authorizes the
            // erased method token, never a matching authored spelling.
            if (callableKind(callable, "") != "")
                addAuthored(method->second, "method", deprecatedType(callable, annotations));
        }
        return true;
    }
    bool visit(AstExprTable* node) override
    {
        if (!step())
            return false;
        for (const auto& item : node->items)
            if (auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr)
                if (auto exact = view.property(key->location, std::string_view(key->value.data, key->value.size)))
                    add(*exact, callableKind(type(item.value), "property"), TokenDeclaration | deprecatedType(type(item.value), annotations));
        return true;
    }
    bool visit(AstStatTypeAlias* node) override
    {
        if (!step())
            return false;
        exactName(node->nameLocation, node->name.value, "type-alias",
            TokenDeclaration | deprecatedDeclaration(module.name, node->location.begin));
        return true;
    }
    bool visit(AstTypeTable* node) override
    {
        if (!step())
            return false;
        for (const auto& property : node->props)
            if (auto exact = property.name.value ? view.property(property.location, property.name.value) : std::nullopt)
                add(*exact, "property", TokenDeclaration | (property.access == AstTableAccess::Read ? TokenReadonly : 0));
        return true;
    }
    bool visit(AstTypeReference* node) override
    {
        if (!step())
            return false;
        if (node->prefix && node->prefixLocation)
            exactName(*node->prefixLocation, node->prefix->value, "namespace");
        // Synthetic optional/array types have no exact authored spelling.
        unsigned modifiers = 0;
        std::string kind = "type-alias";
        if (!node->prefix && node->name.value)
            if (auto scope = findScopeAtPosition(module, node->nameLocation.begin))
                for (auto current = scope; current; current = current->parent)
                    if (current->builtinTypeNames.contains(node->name.value))
                    {
                        modifiers |= TokenDefaultLibrary;
                        kind = "builtin-type";
                        break;
                    }
        if (annotations.hasGuidance() && kind == "type-alias")
            if (auto alias = resolvedAlias(frontend, module, module.name, *node))
                modifiers |= deprecatedDeclaration(alias->module, alias->declaration.begin);
        exactName(node->nameLocation, node->name.value, kind, modifiers);
        return true;
    }
    bool visit(AstGenericType* node) override
    {
        if (!step())
            return false;
        leadingName(node->location, node->name.value, "type-alias", TokenDeclaration);
        return true;
    }
    bool visit(AstGenericTypePack* node) override
    {
        if (!step())
            return false;
        leadingName(node->location, node->name.value, "type-alias", TokenDeclaration);
        return true;
    }
    bool visit(AstTypePackGeneric* node) override
    {
        if (!step())
            return false;
        leadingName(node->location, node->genericName.value, "type-alias");
        return true;
    }

    void addAnnotationTags(const SourceModule& source)
    {
        for (const auto& comment : source.commentLocations)
        {
            if (!step())
                return;
            if (comment.type != Lexeme::Comment || comment.location.begin.line != comment.location.end.line)
                continue;
            auto spelling = view.spelling(comment.location);
            if (spelling.substr(0, 4) != "---@")
                continue;
            spelling.remove_prefix(4);
            const auto end = spelling.find_first_not_of("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_");
            auto name = spelling.substr(0, end);
            if (name.empty())
                continue;
            const Position marker(comment.location.begin.line, comment.location.begin.column + 3);
            add(Location(marker, unsigned(name.size() + 1)), "annotation-tag",
                name == "deprecated" ? TokenDeprecated : 0);
        }
    }

    Json finish()
    {
        Json result = Json::array();
        std::optional<Location> previous;
        static const char* names[] = {"declaration", "readonly", "deprecated", "modification", "default-library",
            "property-chain1", "property-chain2", "property-chain3", "property-chain4"};
        for (const auto& [key, token] : tokens)
        {
            if (previous && token.location.begin < previous->end)
                throw std::runtime_error("Upstream semantic token locations overlap");
            previous = token.location;
            Json modifiers = Json::array();
            for (unsigned bit = 0; bit < std::size(names); ++bit)
                if (token.modifiers & (1 << bit))
                    modifiers.push_back(names[bit]);
            result.push_back({{"span", span(token.location)}, {"kind", token.kind}, {"modifiers", std::move(modifiers)}});
        }
        return {{"kind", "semantic-tokens"}, {"tokens", std::move(result)}};
    }
};

inline Json semanticTokensDetails(Frontend& frontend, const Module& module, const SourceModule& source, const ModuleName& entry,
    const tua_domain_spike::ProjectionMapping& projection, const std::shared_ptr<FrontendCancellationToken>& cancellation,
    const Json& request, const Json& query, const Json& facts, const ScopePtr& globalScope, const tua_doc::Index& annotations)
{
    const auto text = request.at("sources").at(entry).get<std::string>();
    const auto mapped = projection.modules.find(entry);
    const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
    IndexedEditorSource view{text, mapping};
    const std::optional<Location> range = query.contains("range") ?
        std::optional<Location>(readEditorSpan(query.at("range"))) : std::nullopt;
    const auto methods = projection.editorMethods.find(entry);
    const auto methodNames = projection.applied && projection.sourceAwareSignalIndex &&
        methods != projection.editorMethods.end() ? &methods->second : nullptr;
    SemanticVisitor visitor{frontend, module, view, globalScope, cancellation, range, facts, methodNames, annotations};
    if (source.root)
        source.root->visit(&visitor);
    visitor.addAnnotationTags(source);
    return visitor.finish();
}
} // namespace tua_editor
