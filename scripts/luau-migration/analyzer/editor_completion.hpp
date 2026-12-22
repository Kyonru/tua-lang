#pragma once

#include "document_annotations.hpp"

// Owned metadata and exact authored replacement ranges for actual upstream
// autocomplete entries. Keep the historical label/type map for probes and
// non-editor consumers, but never infer entry kinds from presentation text.
#include "editor_source_index.hpp"
#include "editor_documentation_completion.hpp"
#include "editor_member_usage.hpp"
#include "editor_references.hpp"
#include "editor_property_references.hpp"
#include "love_magic.hpp"
#include "state_machine_magic.hpp"
#include <Luau/AutocompleteTypes.h>

namespace tua_editor
{
constexpr size_t maxCompletionItems = 8192;
constexpr size_t maxCompletionText = 65536;

inline const char* completionKind(AutocompleteEntryKind kind)
{
    switch (kind)
    {
    case AutocompleteEntryKind::Property: return "property";
    case AutocompleteEntryKind::Binding: return "binding";
    case AutocompleteEntryKind::Keyword: return "keyword";
    case AutocompleteEntryKind::String: return "string";
    case AutocompleteEntryKind::Type: return "type";
    case AutocompleteEntryKind::Module: return "module";
    case AutocompleteEntryKind::GeneratedFunction: return "generated-function";
    case AutocompleteEntryKind::RequirePath: return "require-path";
    case AutocompleteEntryKind::HotComment: return "hot-comment";
    }
    throw std::runtime_error("Unknown upstream completion kind");
}

inline const char* completionTypeCorrect(TypeCorrectKind kind)
{
    switch (kind)
    {
    case TypeCorrectKind::None: return "none";
    case TypeCorrectKind::Correct: return "correct";
    case TypeCorrectKind::CorrectFunctionResult: return "correct-function-result";
    }
    throw std::runtime_error("Unknown upstream completion type-correctness");
}

inline const char* completionParentheses(ParenthesesRecommendation recommendation)
{
    switch (recommendation)
    {
    case ParenthesesRecommendation::None: return "none";
    case ParenthesesRecommendation::CursorAfter: return "cursor-after";
    case ParenthesesRecommendation::CursorInside: return "cursor-inside";
    }
    throw std::runtime_error("Unknown upstream completion parentheses recommendation");
}

inline std::string quoteCompletionString(std::string_view decoded, char quote)
{
    std::string result(1, quote);
    for (unsigned char character : decoded)
    {
        if (character == quote || character == '\\')
        {
            result += '\\';
            result += char(character);
        }
        else if (character == '\n')
            result += "\\n";
        else if (character == '\r')
            result += "\\r";
        else if (character == '\t')
            result += "\\t";
        else if (character < 32 || character == 127)
        {
            // Three digits ensure a following numeral isn't consumed by
            // the escape. This spelling also works on stock LuaJIT.
            result += '\\';
            result += char('0' + character / 100);
            result += char('0' + character / 10 % 10);
            result += char('0' + character % 10);
        }
        else
            result += char(character);
    }
    result += quote;
    return result;
}

inline bool callableCompletion(const AutocompleteEntry& entry)
{
    if (!entry.type || entry.kind == AutocompleteEntryKind::Type)
        return false;
    const auto type = follow(*entry.type);
    return get<FunctionType>(type) || isOverloadedFunction(type);
}

inline bool deprecatedCompletion(const AutocompleteEntry& entry)
{
    if (entry.deprecated)
        return true;
    if (!entry.type)
        return false;
    // The pinned upstream LSP checks FunctionType deprecation when the
    // upstream completion flag doesn't include it (upstream issue 2158).
    const auto type = follow(*entry.type);
    if (const auto function = get<FunctionType>(type))
        return function->isDeprecatedFunction;
    if (const auto intersection = get<IntersectionType>(type))
        return !intersection->parts.empty() && std::all_of(intersection->parts.begin(), intersection->parts.end(),
            [](TypeId part) {
                const auto function = get<FunctionType>(follow(part));
                return function && function->isDeprecatedFunction;
            });
    return false;
}

inline bool completionTextAllowed(std::string_view text)
{
    if (text.empty() || text.size() > maxCompletionText || text.find('\0') != std::string_view::npos ||
        text.find(tua_domain_spike::prefix) != std::string_view::npos)
        return false;
    // Decoded Lua strings may contain arbitrary bytes. They are valid Lua
    // values, but an invalid UTF-8 completion key must not corrupt the
    // complete JSON response or be changed into a different identifier.
    if (std::any_of(text.begin(), text.end(), [](unsigned char byte) { return byte >= 128; }))
        try { (void)Json(text).dump(); }
        catch (const Json::type_error&) { return false; }
    return true;
}

inline std::optional<Location> identifierCompletionToken(const AutocompleteResult& result, const IndexedEditorSource& view,
    Position cursor)
{
    if (result.ancestry.empty())
        return std::nullopt;
    const auto last = result.ancestry.back();
    Location token;
    AstName name;
    if (result.context == AutocompleteContext::Expression || result.context == AutocompleteContext::Statement)
    {
        token = last->location;
        if (const auto local = last->as<AstExprLocal>())
            name = local->local->name;
        else if (const auto global = last->as<AstExprGlobal>())
            name = global->name;
    }
    else if (result.context == AutocompleteContext::Type)
    {
        if (const auto reference = last->as<AstTypeReference>())
        {
            token = reference->nameLocation;
            name = reference->name;
        }
    }
    if (!name.value || token.begin == token.end || cursor.line != token.begin.line ||
        !token.containsClosed(cursor) || view.spelling(token) != name.value)
        return std::nullopt;
    return view.exact(token);
}

inline std::optional<Json> completionMetadata(const std::string& name, const AutocompleteEntry& entry,
    const AutocompleteResult& result, const IndexedEditorSource& view, Position cursor, bool stateCallbackKey,
    const std::optional<Location>& identifierToken)
{
    const bool callable = callableCompletion(entry);
    // Keep method completion on the callable members identified by Luau.
    // The same non-callable properties remain available after a dot.
    if ((entry.kind == AutocompleteEntryKind::Property && entry.indexedWithSelf && !callable) ||
        !completionTextAllowed(name))
        return std::nullopt;
    Json metadata{{"kind", completionKind(entry.kind)},
        {"callable", callable}, {"deprecated", deprecatedCompletion(entry)},
        {"wrongIndexType", entry.wrongIndexType}, {"typeCorrect", completionTypeCorrect(entry.typeCorrect)},
        {"parentheses", completionParentheses(entry.parens)}, {"indexedWithSelf", entry.indexedWithSelf}};
    if (entry.documentationSymbol && completionTextAllowed(*entry.documentationSymbol))
        metadata["documentationSymbol"] = *entry.documentationSymbol;
    if (entry.insertText)
    {
        if (!completionTextAllowed(*entry.insertText))
            return std::nullopt; // do not expose generated/internal code
        metadata["insertText"] = *entry.insertText;
    }
    const auto last = result.ancestry.empty() ? nullptr : result.ancestry.back();
    const auto attachEdit = [&](Location location, const std::string& replacement) {
        if (!completionTextAllowed(replacement) || location.begin.line != location.end.line ||
            !(location.begin <= cursor && cursor <= location.end))
            return false;
        const auto actual = view.exact(location);
        if (!actual || actual->begin.line != actual->end.line)
            return false;
        metadata["replacement"] = span(*actual);
        metadata["insertText"] = replacement;
        return true;
    };

    // Luau's property candidate may not be an identifier. A normal
    // completion would emit invalid a.bad-name syntax. Use the real AST
    // operator/index span, not a regex/word boundary guess. Colon cannot be
    // rewritten to brackets without changing receiver call semantics.
    if (stateCallbackKey)
    {
        const auto key = validRenameIdentifier(name) ? name : "[" + quoteCompletionString(name, '"') + "]";
        std::string escaped;
        for (char character : key)
        {
            if (character == '\\' || character == '$' || character == '}')
                escaped += '\\';
            escaped += character;
        }
        metadata["insertText"] = key;
        metadata["snippet"] = escaped + " = function(self, event, from, to, ...)\n  $0\nend,";
    }
    else if (entry.kind == AutocompleteEntryKind::Property && !validRenameIdentifier(name))
    {
        const auto index = last ? last->as<AstExprIndexName>() : nullptr;
        if (!index || index->op != '.')
            return std::nullopt;
        const Position operatorEnd(index->opPosition.line, index->opPosition.column + 1);
        if (view.spelling(Location(index->opPosition, operatorEnd)) != ".")
            return std::nullopt;
        // Parser recovery for a trailing dot assigns a zero-width missing
        // identifier at the next token (possibly the following line). The
        // real authored operator still supplies an exact insertion range.
        auto end = index->indexLocation.end;
        if (end.line != operatorEnd.line && index->indexLocation.begin == end && cursor == operatorEnd)
            end = operatorEnd;
        if (!attachEdit(Location(index->opPosition, end), "[" + quoteCompletionString(name, '"') + "]"))
            return std::nullopt; // no safe insertion for this actual syntax
    }
    else if (entry.kind == AutocompleteEntryKind::Property)
    {
        const auto index = last ? last->as<AstExprIndexName>() : nullptr;
        if (index && index->index.value && view.spelling(index->indexLocation) == index->index.value)
            attachEdit(index->indexLocation, entry.insertText.value_or(name));
    }
    else if (identifierToken && (entry.kind == AutocompleteEntryKind::Binding || entry.kind == AutocompleteEntryKind::Type ||
        entry.kind == AutocompleteEntryKind::Module || entry.kind == AutocompleteEntryKind::Keyword))
    {
        metadata["replacement"] = span(*identifierToken);
        metadata["insertText"] = entry.insertText.value_or(name);
    }
    // Upstream String/RequirePath candidates are decoded values. Replace a
    // whole actual simple string token (including quotes) so pathname
    // separators, quotes and UTF-8 never corrupt the authored literal.
    if (result.context == AutocompleteContext::String || entry.kind == AutocompleteEntryKind::RequirePath)
    {
        const auto string = last ? last->as<AstExprConstantString>() : nullptr;
        if (string && (string->quoteStyle == AstExprConstantString::QuotedSimple ||
            string->quoteStyle == AstExprConstantString::QuotedSingle))
        {
            const auto spelling = view.spelling(string->location);
            if (spelling.size() < 2 || (spelling.front() != '"' && spelling.front() != '\'') ||
                spelling.back() != spelling.front())
                return std::nullopt;
            const auto quoted = quoteCompletionString(entry.insertText.value_or(name), spelling.front());
            if (!attachEdit(string->location, quoted))
                return std::nullopt;
            // An editor filters by the text from the replacement's start,
            // which is the opening quote, so a string value is filtered by
            // its quoted spelling.
            if (entry.kind == AutocompleteEntryKind::String)
                metadata["filterText"] = quoted;
        }
        else if (entry.kind == AutocompleteEntryKind::RequirePath)
            return std::nullopt; // raw/projected paths require a qualified source edit
    }
    return metadata;
}


// Documentation is source metadata, not a type inference rule. Follow
// upstream's actual function/type/property declaration provenance and only
// read captured adjacent authored documentation comments. Cache source line
// indices and declaration results for the duration of this request.
struct CompletionDocumentation
{
    struct Source
    {
        std::string text;
        const tua_domain_spike::ProjectedSource* mapping;
        IndexedEditorSource view;
        std::map<unsigned, Location> comments;

        Source(std::string text, const SourceModule& source,
            const tua_domain_spike::ProjectedSource* mapping)
            : text(std::move(text)), mapping(mapping), view(this->text, mapping)
        {
            for (const auto& comment : source.commentLocations)
                if (comment.type == Lexeme::Comment && comment.location.begin.line == comment.location.end.line)
                    comments.emplace(comment.location.begin.line, comment.location);
        }

        std::optional<std::string> preceding(Position position) const
        {
            std::vector<std::string> lines;
            size_t total = 0;
            for (unsigned line = position.line; line > 0; --line)
            {
                const auto comment = comments.find(line - 1);
                if (comment == comments.end())
                    break;
                const auto location = comment->second;
                if (!view.exact(location))
                    break;
                const auto prefix = view.spelling(Location(Position(location.begin.line, 0), location.begin));
                if (prefix.find_first_not_of(" \t") != std::string_view::npos)
                    break;
                auto text = view.spelling(location);
                if (text.substr(0, 3) != "---" || text.substr(0, 4) == "----")
                    break;
                text.remove_prefix(3);
                if (!text.empty() && text.front() == ' ')
                    text.remove_prefix(1);
                total += text.size() + 1;
                if (total > maxCompletionText || lines.size() >= 256)
                    return std::nullopt;
                lines.emplace_back(text);
            }
            if (lines.empty())
                return std::nullopt;
            std::string result;
            for (auto line = lines.rbegin(); line != lines.rend(); ++line)
            {
                if (line != lines.rbegin())
                    result += '\n';
                result += *line;
            }
            return completionTextAllowed(result) ? std::optional<std::string>(std::move(result)) : std::nullopt;
        }
    };

    Frontend& frontend;
    const Json& request;
    const tua_domain_spike::ProjectionMapping& projection;
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    std::map<ModuleName, std::unique_ptr<Source>> sources;
    std::map<std::tuple<ModuleName, Position, Position>, std::optional<std::string>> results;

    Source* source(const ModuleName& owner)
    {
        if (cancellation->requested() || !request.at("sources").contains(owner) ||
            (request.contains("sourceRoles") && request.at("sourceRoles").value(owner, "authored") != "authored"))
            return nullptr;
        if (auto found = sources.find(owner); found != sources.end())
            return found->second.get();
        const auto module = frontend.getSourceModule(owner);
        if (!module)
            return nullptr;
        const auto mapping = projection.modules.find(owner);
        auto doc = std::make_unique<Source>(request.at("sources").at(owner).get<std::string>(), *module,
            projection.applied && mapping != projection.modules.end() ? &mapping->second : nullptr);
        return sources.emplace(owner, std::move(doc)).first->second.get();
    }

    std::optional<std::string> at(const ModuleName& owner, Location location)
    {
        const auto key = std::make_tuple(owner, location.begin, location.end);
        if (auto found = results.find(key); found != results.end())
            return found->second;
        auto text = source(owner);
        // Exact source ownership is checked separately from documentation
        // selection; don't turn generated domain/glue positions into docs.
        auto comment = text && text->view.exact(location) ? text->preceding(location.begin) : std::nullopt;
        return results.emplace(key, std::move(comment)).first->second;
    }

    std::optional<std::string> forEntry(TypeId receiver, const std::string& name, const AutocompleteEntry& entry, Json& facts)
    {
        if (entry.prop)
        {
            // Use the actual checked receiver and unique property origin.
            // Avoid documentation from an unrelated field sharing a name.
            if (receiver)
            {
                const auto origins = propertyOrigins(receiver, name);
                if (!origins.unresolved && origins.locations.size() == 1)
                {
                    const auto& origin = origins.locations.front();
                    const auto roles = request.find("sourceRoles");
                    if (roles != request.end() && roles->value(origin.module, "authored") == "luacats-interface")
                    {
                        LocationCollector target{projection, request};
                        target.add(origin.module, origin.declaration);
                        if (target.locations.size() == 1)
                            facts["documentationOrigin"] = std::move(target.locations.front());
                    }
                    if (auto documentation = at(origin.module, origin.declaration))
                        return documentation;
                }
            }
        }
        if (entry.type)
        {
            const auto type = follow(*entry.type);
            if (const auto function = get<FunctionType>(type); function && function->definition &&
                function->definition->definitionModuleName)
                return at(*function->definition->definitionModuleName, function->definition->definitionLocation);
            if (const auto table = get<TableType>(type); table && !table->definitionModuleName.empty())
                return at(table->definitionModuleName, table->definitionLocation);
            if (const auto external = get<ExternType>(type); external && external->definitionLocation &&
                !external->definitionModuleName.empty())
                return at(external->definitionModuleName, *external->definitionLocation);
        }
        return std::nullopt;
    }
};

// Luau has no ordinary property completion for a function declaration
// target. The LÖVE host table supplies its checked callback contracts.
inline std::optional<Location> completeLoveCallbackDeclaration(Frontend& frontend, const Module& module,
    const SourceModule& source, AutocompleteResult& result, const IndexedEditorSource& view, Position cursor)
{
    if (!result.entryMap.empty() || isWithinComment(source, cursor))
        return std::nullopt;
    const auto recovered = result.ancestry.empty() ? findAncestryAtPositionForAutocomplete(source, cursor) : std::vector<AstNode*>{};
    const auto& ancestry = result.ancestry.empty() ? recovered : result.ancestry;
    const auto node = std::find_if(ancestry.rbegin(), ancestry.rend(), [](const AstNode* node) { return node->is<AstStatFunction>(); });
    if (node == ancestry.rend())
        return std::nullopt;
    const auto declaration = (*node)->as<AstStatFunction>();
    const auto field = declaration->name->as<AstExprIndexName>();
    const auto receiver = field && field->op == '.' ? field->expr->as<AstExprGlobal>() : nullptr;
    if (!receiver || receiver->name != "love")
        return std::nullopt;

    const Position dotEnd{field->opPosition.line, field->opPosition.column + 1};
    const auto dot = view.exact(Location(field->opPosition, dotEnd));
    if (!dot || view.spelling(Location(field->opPosition, dotEnd)) != ".")
        return std::nullopt;
    Location replacement;
    std::string_view prefix;
    if (const auto token = view.exact(field->indexLocation); token && field->indexLocation.containsClosed(cursor) &&
        field->indexLocation.begin.line == cursor.line && view.spelling(field->indexLocation) == field->index.value)
    {
        replacement = *token;
        prefix = view.spelling(field->indexLocation).substr(0, cursor.column - field->indexLocation.begin.column);
    }
    else if (field->indexLocation.begin == field->indexLocation.end && cursor == dotEnd)
        replacement = Location(dot->end, dot->end);
    else
        return std::nullopt;

    const auto host = tua_ecs_spike::lookupHostBinding(frontend.globals, "love");
    const auto scope = findScopeAtPosition(module, receiver->location.begin);
    const auto binding = scope ? scope->lookup(Symbol(receiver->name)) : std::nullopt;
    const auto callbacks = host && binding && follow(*binding) == follow(*host) ? get<TableType>(follow(*host)) : nullptr;
    if (!callbacks)
        return std::nullopt;

    const auto end = *view.authored.offset(replacement.end);
    const auto suffix = std::string_view(view.authored.text).substr(end);
    const auto trailing = suffix.substr(0, suffix.find('\n'));
    const bool insertBody = !declaration->func->argLocation && declaration->func->body->body.size == 0 &&
        trailing.find_first_not_of(" \t\r") == std::string_view::npos;
    for (const auto& [name, property] : callbacks->props)
    {
        if (name.compare(0, prefix.size(), prefix) != 0 || !property.writeTy)
            continue;
        const auto optional = get<UnionType>(follow(*property.writeTy));
        if (!optional)
            continue;
        for (const auto type : optional->options)
            if (const auto callback = get<FunctionType>(follow(type)); callback && callback->magic &&
                dynamic_cast<const tua_love::CallbackAssignment*>(callback->magic.get()))
            {
                AutocompleteEntry entry;
                entry.kind = insertBody ? AutocompleteEntryKind::GeneratedFunction : AutocompleteEntryKind::Property;
                entry.type = type;
                entry.insertText = name;
                entry.documentationSymbol = "@tua/love/love." + name;
                result.entryMap.emplace(name, std::move(entry));
                break;
            }
    }
    return replacement;
}

inline std::vector<const TableType*> constructorRecords(std::vector<TypeId> types)
{
    std::vector<const TableType*> records;
    std::set<TypeId> visited;
    for (size_t index = 0; index < types.size(); ++index)
    {
        if (types.size() > 32)
            return {};
        const auto type = follow(types[index]);
        if (!visited.insert(type).second)
            continue;
        if (const auto record = get<TableType>(type))
            records.push_back(record);
        if (const auto variant = get<UnionType>(type))
        {
            if (types.size() + variant->options.size() > 32)
                return {};
            types.insert(types.end(), variant->options.begin(), variant->options.end());
        }
    }
    return records;
}

// Upstream offers the common properties of a union. At a constructor key
// the author can still build any compatible variant, so offer its fields
// from the same checked expected type.
inline std::optional<Location> completeConstructorKeys(const Module& module, AutocompleteResult& result, const IndexedEditorSource& view,
    Position cursor, std::optional<TypeArena>& displayTypes, FrontendCancellationToken& cancellation)
{
    if ((result.context != AutocompleteContext::Property && result.context != AutocompleteContext::Expression) ||
        result.ancestry.empty() || cancellation.requested())
        return std::nullopt;

    const auto current = result.ancestry.back();
    size_t tableIndex = result.ancestry.size() - 1;
    const bool insideItem = !current->is<AstExprTable>();
    if (insideItem && tableIndex == 0)
        return std::nullopt;
    if (insideItem)
        --tableIndex;
    const auto table = result.ancestry[tableIndex]->as<AstExprTable>();
    if (!table || table->items.size > 64)
        return std::nullopt;

    const AstExpr* slot = nullptr;
    for (const auto& item : table->items)
    {
        const AstExpr* candidate = nullptr;
        if (item.kind == AstExprTable::Item::Record)
            candidate = item.key;
        else if (!item.key && item.value && (item.value->is<AstExprGlobal>() || item.value->is<AstExprLocal>()))
            candidate = item.value;
        if (candidate && (!insideItem || candidate == current) && candidate->location.containsClosed(cursor))
        {
            slot = candidate;
            break;
        }
    }
    if (insideItem && !slot)
        return std::nullopt;

    std::optional<Location> replacement;
    std::string_view prefix;
    if (slot)
    {
        const auto spelling = view.spelling(slot->location);
        if (!validRenameIdentifier(std::string(spelling)) || slot->location.begin.line != cursor.line)
            return std::nullopt;
        replacement = view.exact(slot->location);
        if (!replacement)
            return std::nullopt;
        prefix = spelling.substr(0, cursor.column - slot->location.begin.column);
    }
    const auto expected = module.astExpectedTypes.find(table);
    if (!expected || !get<UnionType>(follow(*expected)))
        return replacement;
    const auto records = constructorRecords({*expected});
    if (records.empty())
        return replacement;

    std::map<std::string, const AstExprConstantString*> authored;
    for (const auto& item : table->items)
        if (item.key && item.key != slot)
            if (const auto key = item.key->as<AstExprConstantString>())
                authored.emplace(std::string(key->value.data, key->value.size),
                    item.value ? tua_source::ungroup(item.value)->as<AstExprConstantString>() : nullptr);

    std::map<std::string, std::vector<const Property*>> candidates;
    size_t visitedProperties = 0;
    for (const auto record : records)
    {
        const auto conflicts = [&](const auto& field) {
            if (!field.second)
                return false;
            const auto expectedField = record->props.find(field.first);
            if (expectedField == record->props.end() || !expectedField->second.readTy)
                return false;
            const auto singleton = get<SingletonType>(follow(*expectedField->second.readTy));
            const auto tag = singleton ? get<StringSingleton>(singleton) : nullptr;
            return tag && tag->value != std::string_view(field.second->value.data, field.second->value.size);
        };
        if (std::any_of(authored.begin(), authored.end(), conflicts))
            continue;
        visitedProperties += record->props.size();
        if (visitedProperties > 512 || cancellation.requested())
            return replacement;
        for (const auto& [name, property] : record->props)
            if (property.readTy && name.compare(0, prefix.size(), prefix) == 0 && validRenameIdentifier(name) && !authored.count(name))
                candidates[name].push_back(&property);
    }
    for (const auto& [name, properties] : candidates)
    {
        if (result.entryMap.size() == maxCompletionItems && !result.entryMap.count(name))
            break;
        std::vector<TypeId> types;
        for (const auto property : properties)
            if (const auto type = follow(*property->readTy); std::find(types.begin(), types.end(), type) == types.end())
                types.push_back(type);
        AutocompleteEntry item;
        item.kind = AutocompleteEntryKind::Property;
        item.typeCorrect = TypeCorrectKind::Correct;
        item.type = types.front();
        if (types.size() > 1)
        {
            if (!displayTypes)
                displayTypes.emplace();
            item.type = displayTypes->addType(UnionType{std::move(types)});
        }
        if (properties.size() == 1)
        {
            const auto property = properties.front();
            item.prop = property;
            item.deprecated = property->deprecated;
            item.documentationSymbol = property->documentationSymbol;
        }
        result.entryMap.insert_or_assign(name, std::move(item));
    }
    return replacement;
}

// Present the upstream result and the bounded host declaration assistance
// using the same checked module and parsed source.
inline Json ownedCompletionMetadata(Frontend& frontend, const Module& module, const SourceModule& source, AutocompleteResult& result, const ModuleName& entry,
    Position cursor, const Json& request, const tua_domain_spike::ProjectionMapping& projection,
    const std::shared_ptr<FrontendCancellationToken>& cancellation,
    const tua_doc::Index& annotations, bool nativeLove, std::optional<TypeArena>& displayTypes,
    std::optional<std::string_view> luaDocTypePrefix, std::optional<Json>* memberContext = nullptr)
{
    Json metadata = Json::object();
    const auto text = request.at("sources").at(entry).get<std::string>();
    const auto mapped = projection.modules.find(entry);
    const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
    IndexedEditorSource view{text, mapping};
    const bool authored = request.value("sourceRoles", Json::object()).value(entry, "authored") == "authored";
    std::optional<Location> docTypeReplacement;
    if (result.entryMap.empty() && authored && !cancellation->requested())
    {
        if (luaDocTypePrefix)
        {
            if (auto docTypes = documentationTypeNames(source, module, view, cursor, *luaDocTypePrefix))
            {
                docTypeReplacement = docTypes->replacement;
                result.entryMap = std::move(docTypes->entries);
            }
        }
        else if (const auto doc = documentFunctionCompletion(source, module, view, cursor))
        {
            constexpr const char* label = "document function";
            const AutocompleteEntry completion{AutocompleteEntryKind::GeneratedFunction};
            result.entryMap.emplace(label, completion);
            auto facts = completionMetadata(label, completion, result, view, cursor, false, std::nullopt);
            if (!facts)
                throw std::runtime_error("Invalid documentation completion");
            (*facts)["kind"] = "documentation-snippet";
            (*facts)["insertText"] = doc->text;
            (*facts)["snippet"] = doc->snippet;
            (*facts)["filterText"] = "---";
            (*facts)["replacement"] = span(doc->replace);
            (*facts)["documentation"] = "Generate LuaDoc parameter and return annotations with description placeholders.";
            return {{label, std::move(*facts)}};
        }
    }
    if (result.entryMap.size() > maxCompletionItems)
        throw std::runtime_error("Native completion candidates exceed editor bound");
    const auto loveCallbackReplacement = nativeLove && !cancellation->requested()
        ? completeLoveCallbackDeclaration(frontend, module, source, result, view, cursor) : std::nullopt;
    const auto tableKey = completeConstructorKeys(module, result, view, cursor, displayTypes, *cancellation);
    if (memberContext && authored)
        *memberContext = memberUsageContext(result, view, cursor);
    std::map<std::string_view, size_t> localDistances;
    if (authored && (result.context == AutocompleteContext::Expression || result.context == AutocompleteContext::Statement))
        if (const auto cursorOffset = view.analysis.offset(cursor))
        {
            size_t remaining = maxCompletionItems;
            for (auto scope = findScopeAtPosition(module, cursor); scope && remaining && !cancellation->requested(); scope = scope->parent)
                for (const auto& [symbol, binding] : scope->bindings)
                {
                    if (!remaining || cancellation->requested())
                        break;
                    --remaining;
                    if (!symbol.local || symbol.local->location.end > cursor)
                        continue;
                    const auto candidate = result.entryMap.find(symbol.local->name.value);
                    if (candidate == result.entryMap.end() || candidate->second.kind != AutocompleteEntryKind::Binding ||
                        !candidate->second.type || follow(*candidate->second.type) != follow(binding.typeId))
                        continue;
                    const auto location = symbol.local->location;
                    if (const auto start = view.analysis.offset(location.begin); start && *start < *cursorOffset && view.exact(location))
                    {
                        const auto distance = *cursorOffset - *start;
                        const auto [found, inserted] = localDistances.try_emplace(candidate->first, distance);
                        if (!inserted)
                            found->second = std::min(found->second, distance);
                    }
                }
        }
    CompletionDocumentation documentation{frontend, request, projection, cancellation};
    const auto identifierToken = docTypeReplacement ? docTypeReplacement : identifierCompletionToken(result, view, cursor);
    auto last = result.ancestry.empty() ? nullptr : result.ancestry.back();
    std::optional<std::string_view> loveStringFilter;
    if (result.context == AutocompleteContext::String && result.ancestry.size() >= 2)
        if (const auto call = result.ancestry[result.ancestry.size() - 2]->as<AstExprCall>())
            if (const auto type = module.astTypes.find(call->func); type && tua_love::hoverDocumentationTarget(*type))
                if (const auto literal = last->as<AstExprConstantString>(); literal && cursor.line == literal->location.begin.line)
                {
                    const auto spelling = view.spelling(literal->location);
                    const auto width = cursor.column - literal->location.begin.column;
                    if (width > 1 && width < spelling.size() && completionTextAllowed(spelling))
                    {
                        const auto prefix = spelling.substr(1, width - 1);
                        if (std::none_of(result.entryMap.begin(), result.entryMap.end(), [&](const auto& choice) {
                            return choice.first.compare(0, prefix.size(), prefix) == 0;
                        }))
                            loveStringFilter = spelling;
                    }
                }
    TypeId receiver = nullptr;
    if (const auto index = last ? last->as<AstExprIndexName>() : nullptr)
        if (auto type = module.astTypes.find(index->expr))
            receiver = *type;
    if (const auto index = last ? last->as<AstExprIndexExpr>() : nullptr)
        if (auto type = module.astTypes.find(index->expr))
            receiver = *type;
    TypeId callbackTable = nullptr;
    if (!receiver && result.context != AutocompleteContext::String)
        for (auto node = result.ancestry.rbegin(); node != result.ancestry.rend(); ++node)
            if (const auto table = (*node)->as<AstExprTable>())
            {
                if (const auto expected = module.astExpectedTypes.find(table);
                    expected && hasTag(follow(*expected), tua_state_machine::kCallbacks) &&
                    std::none_of(table->items.begin(), table->items.end(), [&](const AstExprTable::Item& item) {
                        return item.key && item.key->location.begin <= cursor && cursor <= item.key->location.end;
                    }))
                    callbackTable = *expected;
                break;
            }
    for (const auto& [name, item] : result.entryMap)
    {
        if (cancellation->requested())
            break;
        const bool stateCallbackKey = callbackTable && item.kind == AutocompleteEntryKind::Property &&
            tua_pool::property(callbackTable, name.c_str()).has_value();
        if (auto facts = completionMetadata(name, item, result, view, cursor, stateCallbackKey, identifierToken))
        {
            if (const auto local = localDistances.find(name); local != localDistances.end())
                (*facts)["localBindingDistance"] = local->second;
            if (loveCallbackReplacement && loveCallbackReplacement->begin < loveCallbackReplacement->end)
                (*facts)["replacement"] = span(*loveCallbackReplacement);
            if (tableKey && item.kind == AutocompleteEntryKind::Property && !facts->contains("snippet"))
            {
                (*facts)["replacement"] = span(*tableKey);
                if (!facts->contains("insertText"))
                    (*facts)["insertText"] = name;
            }
            if (loveStringFilter && item.kind == AutocompleteEntryKind::String && facts->contains("replacement"))
                (*facts)["filterText"] = *loveStringFilter;
            if (item.type)
                if (const auto target = tua_love::hoverDocumentationTarget(*item.type))
                    (*facts)["documentationSymbol"] = "@tua/love/" + std::string(*target);
            if (auto docs = documentation.forEntry(receiver, name, item, *facts))
                (*facts)["documentation"] = std::move(*docs);
            const auto* tags = item.type ? annotations.forType(*item.type) : nullptr;
            if (!tags && item.prop && receiver)
                tags = annotations.forProperty(receiver, name);
            if (tags && tags->deprecated)
            {
                (*facts)["deprecated"] = true;
                auto docs = tua_doc::deprecationDocumentation(*tags->deprecated);
                if (auto found = facts->find("documentation"); found != facts->end())
                {
                    auto content = docs + "\n\n" + found->get<std::string>();
                    if (completionTextAllowed(content))
                        docs = std::move(content);
                }
                (*facts)["documentation"] = std::move(docs);
            }
            metadata[name] = std::move(*facts);
        }
    }
    return metadata;
}
} // namespace tua_editor
