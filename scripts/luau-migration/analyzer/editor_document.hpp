#pragma once

// Document structure and inferred hints from the pinned upstream AST/type
// graph. The Luau-LSP cfa5c378 document symbols, folding and inlay visitors
// are the design precedent. All public positions refer to authored source.
#include "editor_intelligence.hpp"

namespace tua_editor
{
constexpr size_t maxDocumentElements = 4096;
constexpr size_t maxDocumentAstVisits = 500000;

inline Location editorSpanLocation(const Json& value)
{
    return Location(Position(value.at("start").at(0), value.at("start").at(1)),
        Position(value.at("end").at(0), value.at("end").at(1)));
}

struct DocumentSourceView
{
    const std::string& text;
    const tua_domain_spike::ProjectedSource* mapping;

    std::optional<Json> selection(const Location& location) const
    {
        if (!(location.begin < location.end))
            return std::nullopt;
        try
        {
            if (mapping)
                return exactProjectedSpan(*mapping, location);
            const auto begin = tua_domain_spike::offset(text, location.begin);
            const auto end = tua_domain_spike::offset(text, location.end);
            if (begin >= end || !tua_domain_spike::boundary(text, begin) || !tua_domain_spike::boundary(text, end))
                return std::nullopt;
            return span(location);
        }
        catch (const std::runtime_error&)
        {
            return std::nullopt;
        }
    }

    // Structural enclosing spans can cross generated interior fragments,
    // unlike symbol selections. Both boundaries must be copied/boundary
    // positions and the range must contain actual copied authored content.
    std::optional<Json> structure(const Location& location) const
    {
        try
        {
            if (!(location.begin < location.end))
                return std::nullopt;
            if (!mapping)
                return selection(location);
            const size_t first = tua_domain_spike::offset(mapping->projected, location.begin);
            const size_t last = tua_domain_spike::offset(mapping->projected, location.end);
            bool copied = false;
            size_t original = 0, projected = 0;
            for (const auto& edit : mapping->edits)
            {
                const size_t begin = projected + edit.begin - original;
                const size_t end = begin + edit.replacement.size();
                if ((begin < first && first < end) || (begin < last && last < end))
                    return std::nullopt;
                copied |= std::max(first, projected) < std::min(last, begin);
                original = edit.end;
                projected = end;
            }
            copied |= std::max(first, projected) < std::min(last, mapping->projected.size());
            if (!copied)
                return std::nullopt;
            auto mapped = mapping->remap(span(location));
            const auto actual = editorSpanLocation(mapped);
            return actual.begin < actual.end ? std::optional<Json>(std::move(mapped)) : std::nullopt;
        }
        catch (const std::runtime_error&)
        {
            return std::nullopt;
        }
    }

    std::optional<Position> point(Position position) const
    {
        try
        {
            const auto offset = tua_domain_spike::offset(text, position);
            if (!tua_domain_spike::boundary(text, offset))
                return std::nullopt;
            if (!mapping)
                return position;
            size_t original = 0, projected = 0;
            for (const auto& edit : mapping->edits)
            {
                const size_t begin = projected + edit.begin - original;
                const size_t end = begin + edit.replacement.size();
                if (begin < offset && offset < end)
                    return std::nullopt;
                original = edit.end;
                projected = end;
            }
            return tua_domain_spike::positionAt(mapping->original, mapping->toOriginal(offset, false));
        }
        catch (const std::runtime_error&)
        {
            return std::nullopt;
        }
    }

    std::optional<Location> authoredToProjected(const Location& location) const
    {
        if (!mapping)
            return location;
        const auto start = tua_domain_spike::offset(mapping->original, location.begin);
        const auto end = tua_domain_spike::offset(mapping->original, location.end);
        return Location(tua_domain_spike::positionAt(mapping->projected, mapping->toProjected(start)),
            tua_domain_spike::positionAt(mapping->projected, mapping->toProjected(end)));
    }

    std::string spelling(const Location& location) const
    {
        try
        {
            const auto begin = tua_domain_spike::offset(text, location.begin);
            const auto end = tua_domain_spike::offset(text, location.end);
            if (end < begin || end - begin > maxLabelBytes)
                return {};
            return text.substr(begin, end - begin);
        }
        catch (const std::runtime_error&)
        {
            return {};
        }
    }
};

struct DocumentTraversal : AstVisitor
{
    const DocumentSourceView view;
    const std::shared_ptr<FrontendCancellationToken> cancellation;
    size_t visited = 0;
    size_t elements = 0;

    DocumentTraversal(DocumentSourceView view, std::shared_ptr<FrontendCancellationToken> cancellation)
        : view(view), cancellation(std::move(cancellation))
    {
    }

    bool step()
    {
        if (++visited > maxDocumentAstVisits)
            throw std::runtime_error("Editor document AST visit bound exceeded");
        return !cancellation || !cancellation->requested();
    }

    void element()
    {
        if (++elements > maxDocumentElements)
            throw std::runtime_error("Editor document result element bound exceeded");
    }

    bool visit(AstNode*) override { return step(); }
    bool visit(AstType*) override { return step(); }
    bool visit(AstTypePack*) override { return step(); }
};

struct DocumentSymbolsVisitor : DocumentTraversal
{
    Json symbols = Json::array();
    Json* children = &symbols;
    size_t depth = 0;
    const AstStatBlock* root;

    DocumentSymbolsVisitor(DocumentSourceView view, const AstStatBlock* root,
        const std::shared_ptr<FrontendCancellationToken>& cancellation)
        : DocumentTraversal(view, cancellation), root(root)
    {
    }

    std::optional<Json> symbol(const std::string& name, const char* kind, const Location& range, const Location& selection)
    {
        if (name.empty() || name.size() > maxLabelBytes || name.rfind(tua_domain_spike::prefix, 0) == 0)
            return std::nullopt;
        const auto selected = view.selection(selection);
        const auto enclosing = view.structure(range);
        if (!selected || !enclosing)
            return std::nullopt;
        const auto select = editorSpanLocation(*selected);
        const auto whole = editorSpanLocation(*enclosing);
        if (select.begin < whole.begin || whole.end < select.end)
            return std::nullopt;
        element();
        return Json{{"name", name}, {"kind", kind}, {"range", *enclosing}, {"selectionRange", *selected}, {"children", Json::array()}};
    }

    void functionChildren(AstExprFunction* function, Json& item)
    {
        if (!function || !step())
            return;
        if (++depth > 48)
            throw std::runtime_error("Editor document symbol nesting exceeds bound");
        auto previous = children;
        children = &item["children"];
        for (auto argument : function->args)
            if (auto parameter = symbol(argument->name.value, "parameter", argument->location, argument->location))
                children->push_back(std::move(*parameter));
        if (function->body)
            function->body->visit(this);
        children = previous;
        --depth;
    }

    void tableChildren(AstExprTable* table, Json& item)
    {
        if (!table || !step())
            return;
        if (++depth > 48)
            throw std::runtime_error("Editor document symbol nesting exceeds bound");
        auto previous = children;
        children = &item["children"];
        for (const auto& field : table->items)
            if (auto key = field.key ? field.key->as<AstExprConstantString>() : nullptr)
            {
                Location range(key->location.begin, field.value ? field.value->location.end : key->location.end);
                auto function = field.value ? field.value->as<AstExprFunction>() : nullptr;
                auto nested = field.value ? field.value->as<AstExprTable>() : nullptr;
                if (auto child = symbol(std::string(key->value.data, key->value.size), function ? "function" : "field", range, key->location))
                {
                    if (function)
                        functionChildren(function, *child);
                    else if (nested)
                        tableChildren(nested, *child);
                    children->push_back(std::move(*child));
                }
            }
        children = previous;
        --depth;
    }

    bool visit(AstStatLocal* node) override
    {
        if (!step())
            return false;
        for (size_t i = 0; i < node->vars.size; ++i)
        {
            auto local = node->vars.data[i];
            const auto value = i < node->values.size ? node->values.data[i] : nullptr;
            auto function = value ? value->as<AstExprFunction>() : nullptr;
            auto table = value ? value->as<AstExprTable>() : nullptr;
            if (auto item = symbol(local->name.value, function ? "function" : "variable", node->location, local->location))
            {
                if (function)
                    functionChildren(function, *item);
                else if (table)
                    tableChildren(table, *item);
                children->push_back(std::move(*item));
            }
        }
        return false;
    }

    bool visit(AstStatLocalFunction* node) override
    {
        if (!step())
            return false;
        if (auto item = symbol(node->name->name.value, "function", node->location, node->name->location))
        {
            functionChildren(node->func, *item);
            children->push_back(std::move(*item));
        }
        return false;
    }

    bool visit(AstStatFunction* node) override
    {
        if (!step())
            return false;
        if (auto item = symbol(view.spelling(node->name->location), node->func->self ? "method" : "function",
                node->location, node->name->location))
        {
            functionChildren(node->func, *item);
            children->push_back(std::move(*item));
        }
        return false;
    }

    bool visit(AstStatAssign* node) override
    {
        if (!step())
            return false;
        for (size_t index = 0; index < std::min(node->vars.size, node->values.size); ++index)
        {
            auto lhs = node->vars.data[index];
            auto function = node->values.data[index]->as<AstExprFunction>();
            if (!function || !(lhs->is<AstExprGlobal>() || lhs->is<AstExprIndexName>()))
                continue;
            Location range(lhs->location.begin, function->location.end);
            if (auto item = symbol(view.spelling(lhs->location), "function", range, lhs->location))
            {
                functionChildren(function, *item);
                children->push_back(std::move(*item));
            }
        }
        return false;
    }

    bool visit(AstStatReturn* node) override
    {
        if (!step() || !root || node->list.size != 1)
            return false;
        // An authored direct module return table declares named exports;
        // don't make arbitrary nested return tables workspace declarations.
        if (root->body.size == 0 || root->body.data[root->body.size - 1] != node)
            return false;
        if (auto table = node->list.data[0]->as<AstExprTable>())
        {
            Json exports{{"children", Json::array()}};
            tableChildren(table, exports);
            for (auto& item : exports["children"])
                children->push_back(std::move(item));
        }
        return false;
    }

    bool visit(AstStatTypeAlias* node) override
    {
        if (!step())
            return false;
        if (auto item = symbol(node->name.value, "type-alias", node->location, node->nameLocation))
        {
            if (auto table = node->type->as<AstTypeTable>())
                for (const auto& property : table->props)
                {
                    Location range(property.location.begin, property.type ? property.type->location.end : property.location.end);
                    if (auto field = symbol(property.name.value, "field", range, property.location))
                        (*item)["children"].push_back(std::move(*field));
                }
            children->push_back(std::move(*item));
        }
        return false;
    }
};

// The same visitor is used by the parse-only require/source scan for the
// incremental workspace-symbol index and by the retained editor query.
inline Json documentSymbols(AstStatBlock* root, const std::string& text,
    const tua_domain_spike::ProjectedSource* mapping = nullptr,
    const std::shared_ptr<FrontendCancellationToken>& cancellation = {})
{
    DocumentSymbolsVisitor visitor{{text, mapping}, root, cancellation};
    if (root)
        root->visit(&visitor);
    return std::move(visitor.symbols);
}

struct FoldingVisitor : DocumentTraversal
{
    Json ranges = Json::array();
    const AstStatBlock* root;

    FoldingVisitor(DocumentSourceView view, std::shared_ptr<FrontendCancellationToken> cancellation, const AstStatBlock* root)
        : DocumentTraversal(view, std::move(cancellation)), root(root)
    {
    }

    void add(const Location& location, const char* kind = nullptr)
    {
        auto range = view.structure(location);
        if (!range)
            return;
        const auto original = editorSpanLocation(*range);
        if (original.begin.line >= original.end.line)
            return;
        Json item{{"span", *range}};
        if (kind)
            item["kind"] = kind;
        if (std::find(ranges.begin(), ranges.end(), item) == ranges.end())
        {
            element();
            ranges.push_back(std::move(item));
        }
    }

    bool visit(AstStatBlock* block) override
    {
        if (block != root)
            add(block->location);
        return step();
    }

    bool visit(AstExprTable* table) override { add(table->location); return step(); }
    bool visit(AstTypeTable* table) override { add(table->location); return step(); }
    bool visit(AstExprCall* call) override { add(call->argLocation); return step(); }
    bool visit(AstExprFunction* function) override
    {
        if (function->argLocation)
            add(*function->argLocation);
        return step();
    }
};

inline Json foldingRanges(const SourceModule& source, DocumentSourceView view,
    const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    FoldingVisitor visitor{view, cancellation, source.root};
    if (source.root)
        source.root->visit(&visitor);
    std::vector<Position> regions;
    for (const auto& comment : source.commentLocations)
    {
        if (!visitor.step())
            break;
        if (comment.type == Lexeme::BlockComment)
            visitor.add(comment.location, "comment");
        else if (comment.type == Lexeme::Comment)
        {
            const auto text = view.spelling(comment.location);
            if (text.rfind("--#region", 0) == 0)
                regions.push_back(comment.location.end);
            else if (text.rfind("--#endregion", 0) == 0 && !regions.empty())
            {
                visitor.add(Location(regions.back(), comment.location.begin), "region");
                regions.pop_back();
            }
        }
    }
    return std::move(visitor.ranges);
}

inline Json selectionRanges(const SourceModule& source, Position position, DocumentSourceView view)
{
    Json ranges = Json::array();
    auto chain = findAstAncestryOfPosition(source, position, true);
    // Identifier subranges of an index/type reference are real AST token
    // locations, not guessed word boundaries.
    auto selected = findExprOrLocalAtPosition(source, position);
    if (auto local = selected.getLocal())
        if (auto mapped = view.selection(local->location))
            ranges.push_back(*mapped);
    if (ranges.empty())
        for (auto node = chain.rbegin(); node != chain.rend(); ++node)
        {
            std::optional<Location> token;
            if (auto member = (*node)->as<AstExprIndexName>(); member && member->indexLocation.contains(position))
                token = member->indexLocation;
            else if (auto reference = (*node)->as<AstTypeReference>(); reference && reference->nameLocation.contains(position))
                token = reference->nameLocation;
            else if (auto reference = (*node)->as<AstTypeReference>(); reference && reference->prefixLocation &&
                reference->prefixLocation->contains(position))
                token = *reference->prefixLocation;
            if (token)
            {
                if (auto mapped = view.selection(*token))
                    ranges.push_back(*mapped);
                break;
            }
        }
    for (auto node = chain.rbegin(); node != chain.rend(); ++node)
    {
        auto mapped = view.structure((*node)->location);
        if (!mapped)
            continue;
        if (!ranges.empty())
        {
            const auto inside = editorSpanLocation(ranges.back());
            const auto outside = editorSpanLocation(*mapped);
            if (outside == inside || outside.begin > inside.begin || outside.end < inside.end)
                continue;
        }
        ranges.push_back(*mapped);
        if (ranges.size() > 256)
            throw std::runtime_error("Editor selection ancestry exceeds bound");
    }
    return ranges;
}

struct HintVisitor : DocumentTraversal
{
    const Module& module;
    std::optional<Location> requested;
    Json hints = Json::array();
    ToStringOptions options;

    HintVisitor(DocumentSourceView view, std::shared_ptr<FrontendCancellationToken> cancellation, const Module& module,
        std::optional<Location> requested)
        : DocumentTraversal(view, std::move(cancellation)), module(module), requested(requested)
    {
        options.hideTableKind = true;
        options.functionTypeArguments = true;
        options.ignoreSyntheticName = true;
        options.maxTableLength = maxLabelBytes / 2;
        options.maxTypeLength = maxLabelBytes;
    }

    bool within(const Location& location)
    {
        return step() && (!requested || !(location.end < requested->begin || requested->end < location.begin));
    }

    bool visit(AstNode* node) override { return within(node->location); }
    bool visit(AstType*) override { return false; } // no hints inside erased type syntax

    void add(Position position, std::string label, const char* kind)
    {
        if (label.empty() || label.size() > maxLabelBytes || label.find(tua_domain_spike::prefix) != std::string::npos)
            return;
        if (requested && !requested->containsClosed(position))
            return;
        auto original = view.point(position);
        if (!original)
            return;
        Json hint{{"position", {original->line, original->column}}, {"label", std::move(label)}, {"kind", kind}};
        if (std::find(hints.begin(), hints.end(), hint) != hints.end())
            return;
        element();
        hints.push_back(std::move(hint));
    }

    void localType(AstLocal* local, TypeId type)
    {
        if (!local || local->annotation || local->name == "_" || !view.selection(local->location))
            return;
        type = follow(type);
        if (get<ErrorType>(type) || get<AnyType>(type) || get<UnknownType>(type))
            return;
        std::string label = toString(type, options);
        if (label == local->name.value)
            return;
        add(local->location.end, ": " + label, "type");
    }

    void localFromScope(AstLocal* local, const ScopePtr& scope)
    {
        if (scope)
            if (auto type = scope->lookup(local))
                localType(local, *type);
    }

    bool visit(AstStatLocal* node) override
    {
        if (!within(node->location))
            return false;
        auto scope = findScopeAtPosition(module, node->location.begin);
        for (size_t index = 0; index < node->vars.size; ++index)
        {
            if (index < node->values.size && node->values.data[index]->is<AstExprFunction>())
                continue; // function parameter/return hints carry the useful information
            localFromScope(node->vars.data[index], scope);
        }
        return true;
    }

    bool visit(AstStatForIn* node) override
    {
        if (!within(node->location))
            return false;
        auto scope = findScopeAtPosition(module, node->body->location.begin);
        for (auto local : node->vars)
            localFromScope(local, scope);
        return true;
    }

    bool visit(AstStatFor* node) override
    {
        if (!within(node->location))
            return false;
        localFromScope(node->var, findScopeAtPosition(module, node->body->location.begin));
        return true;
    }

    bool visit(AstExprFunction* node) override
    {
        if (!within(node->location))
            return false;
        if (auto type = module.astTypes.find(node))
            if (auto function = get<FunctionType>(follow(*type)))
            {
                auto argument = begin(function->argTypes);
                if (node->self && argument != end(function->argTypes))
                    argument++;
                for (auto parameter : node->args)
                {
                    if (argument == end(function->argTypes))
                        break;
                    localType(parameter, *argument);
                    argument++;
                }
                if (node->vararg && !node->varargAnnotation && argument.tail())
                {
                    const auto tail = *argument.tail();
                    if (auto variadic = get<VariadicTypePack>(tail); variadic && !variadic->hidden)
                        add(node->varargLocation.end, ": " + toString(variadic->ty, options), "type");
                }
                if (!node->returnAnnotation && node->argLocation && !isEmpty(function->retTypes))
                    add(node->argLocation->end, ": " + toString(function->retTypes, options), "type");
            }
        return true;
    }

    bool visit(AstExprCall* node) override
    {
        if (!within(node->location))
            return false;
        // A trusted domain projection can insert a receiver/factory selector
        // call around copied authored arguments. Its parameter names are not
        // authored call-site metadata; retain only actual callback type hints.
        if (!view.selection(node->func->location))
            return true;
        auto type = module.astOriginalCallTypes.find(node->func);
        if (!type)
            type = module.astTypes.find(node->func);
        if (!type)
            return true;
        std::vector<TypeId> functions;
        std::set<TypeId> seen;
        collectCallable(*type, functions, seen);
        if (functions.empty())
            return true;
        const auto raw = module.astTypes.find(node->func);
        const bool metamethod = raw && !get<FunctionType>(follow(*raw)) && !get<IntersectionType>(follow(*raw)) &&
            !get<UnionType>(follow(*raw));
        const size_t receiver = node->self || metamethod ? 1 : 0;
        for (size_t index = 0; index < node->args.size && index < maxParameters; ++index)
        {
            const size_t parameter = index + receiver;
            std::optional<std::string> common;
            bool qualified = true;
            for (TypeId candidate : functions)
            {
                auto function = get<FunctionType>(candidate);
                if (parameter >= function->argNames.size() || !function->argNames[parameter] ||
                    function->argNames[parameter]->name == "_" || function->argNames[parameter]->name.empty())
                {
                    qualified = false;
                    break;
                }
                const auto& name = function->argNames[parameter]->name;
                if (common && *common != name)
                {
                    qualified = false;
                    break;
                }
                common = name;
            }
            auto value = node->args.data[index];
            if (qualified && common && view.selection(value->location))
            {
                if (auto local = value->as<AstExprLocal>(); local && local->local->name.value == *common)
                    continue;
                add(value->location.begin, *common + ": ", "parameter");
            }
        }
        return true;
    }
};

inline Json documentDetails(const Module& module, const SourceModule& source, const ModuleName& entry,
    Position position, const std::string& operation, const tua_domain_spike::ProjectionMapping& projection,
    const std::shared_ptr<FrontendCancellationToken>& cancellation, const Json& request, const Json& query)
{
    const auto text = request.at("sources").at(entry).get<std::string>();
    auto projected = projection.modules.find(entry);
    const auto mapping = projection.applied && projected != projection.modules.end() ? &projected->second : nullptr;
    DocumentSourceView view{text, mapping};
    if (operation == "document-symbols")
        return {{"kind", operation}, {"symbols", documentSymbols(source.root, text, mapping, cancellation)}};
    if (operation == "folding-ranges")
        return {{"kind", operation}, {"ranges", foldingRanges(source, view, cancellation)}};
    if (operation == "selection-range")
        return {{"kind", operation}, {"ranges", selectionRanges(source, position, view)}};
    if (operation == "inlay-hints")
    {
        std::optional<Location> requested;
        if (query.contains("range"))
            requested = view.authoredToProjected(editorSpanLocation(query.at("range")));
        HintVisitor visitor{view, cancellation, module, requested};
        if (source.root)
            source.root->visit(&visitor);
        return {{"kind", operation}, {"hints", std::move(visitor.hints)}};
    }
    throw std::runtime_error("Unknown upstream document query operation");
}
} // namespace tua_editor
