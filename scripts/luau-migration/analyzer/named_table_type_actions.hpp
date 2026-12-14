// Named record aliases derived from the retained checked initializer types.
#pragma once

#include "authored_expression.hpp"
#include "editor_references.hpp"
#include "editor_source_index.hpp"

namespace tua_editor
{
inline std::string recordAliasBase(std::string_view local)
{
    std::string name;
    bool capitalize = true;
    for (char character : local)
    {
        if (character == '_')
        {
            capitalize = true;
            continue;
        }
        if (capitalize && character >= 'a' && character <= 'z')
            character = char(character - 'a' + 'A');
        name.push_back(character);
        capitalize = false;
    }
    if (!name.empty() && name.front() >= '0' && name.front() <= '9')
        name.insert(0, "Type");
    return name;
}

inline bool renderCheckedLiteralRecord(std::string& text, const AstExprTable& initializer, TypeId binding,
    const std::string& indent, std::string_view newline, size_t depth, size_t& remaining,
    FrontendCancellationToken& cancellation)
{
    if (depth == 16 || initializer.items.size == 0 || initializer.items.size > remaining ||
        cancellation.requested())
        return false;
    const auto record = get<TableType>(follow(binding));
    if (!record || record->indexer || record->props.size() != initializer.items.size)
        return false;
    remaining -= initializer.items.size;
    const auto fieldIndent = indent + "  ";
    std::set<Name> seen;
    text += "{";
    text += newline;
    for (const auto& item : initializer.items)
    {
        const auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr;
        if (cancellation.requested() || item.kind != AstExprTable::Item::Record || !key)
            return false;
        const Name name(key->value.data, key->value.size);
        if (!validRenameIdentifier(name) || !seen.insert(name).second)
            return false;
        const auto property = record->props.find(name);
        if (property == record->props.end() || !property->second.readTy)
            return false;
        const auto valueType = follow(*property->second.readTy);
        text += fieldIndent + name + ": ";
        const auto value = tua_source::ungroup(item.value);
        if (const auto nested = value->as<AstExprTable>())
        {
            if (!renderCheckedLiteralRecord(text, *nested, valueType, fieldIndent, newline,
                    depth + 1, remaining, cancellation))
                return false;
        }
        else
        {
            const auto primitive = get<PrimitiveType>(valueType);
            if (!primitive)
                return false;
            if (primitive->type == PrimitiveType::Number && value->is<AstExprConstantNumber>())
                text += "number";
            else if (primitive->type == PrimitiveType::String && value->is<AstExprConstantString>())
                text += "string";
            else if (primitive->type == PrimitiveType::Boolean && value->is<AstExprConstantBool>())
                text += "boolean";
            else
                return false;
        }
        text += ",";
        text += newline;
        if (text.size() > maxLabelBytes)
            return false;
    }
    text += indent + "}";
    return true;
}

inline Json namedTableTypeActions(const std::vector<const AstStatLocal*>& locals, const Module& module,
    const IndexedEditorSource& view, const Json& query, FrontendCancellationToken& cancellation, size_t limit)
{
    Json result = Json::array();
    std::optional<Location> selection;
    if (const auto range = query.find("range"); range != query.end())
        selection = readEditorSpan(*range);
    const std::string_view newline = view.authored.text.find("\r\n") == std::string::npos ? "\n" : "\r\n";
    for (const auto declaration : locals)
    {
        if (cancellation.requested() || result.size() == limit)
            break;
        if (declaration->vars.size != 1 || declaration->values.size != 1)
            continue;
        const auto local = declaration->vars.data[0];
        const auto initializer = tua_source::ungroup(declaration->values.data[0])->as<AstExprTable>();
        if (!initializer || local->annotation)
            continue;
        const auto statement = view.exact(declaration->location);
        const auto binding = view.exact(local->location);
        if (!statement || !binding ||
            (selection && (statement->end < selection->begin || selection->end < statement->begin)))
            continue;
        const auto start = view.authored.offset(statement->begin);
        if (!start)
            continue;
        const auto line = statement->begin.line;
        const auto lineStart = view.authored.starts[line];
        const auto indent = view.authored.text.substr(lineStart, *start - lineStart);
        if (indent.find_first_not_of(" \t") != std::string::npos)
            continue;
        const auto scope = findScopeAtPosition(module, declaration->location.begin);
        const auto type = scope ? scope->lookup(local) : std::nullopt;
        if (!type)
            continue;
        const auto base = recordAliasBase(local->name.value);
        if (!validRenameIdentifier(base))
            continue;
        auto name = base;
        for (size_t suffix = 2; scope->lookupType(name) && suffix < 100; ++suffix)
            name = base + std::to_string(suffix);
        if (scope->lookupType(name))
            continue;
        std::string definition = indent + "type " + name + " = ";
        size_t remaining = 256;
        if (!renderCheckedLiteralRecord(definition, *initializer, *type, indent, newline, 0, remaining, cancellation))
            continue;
        definition += newline;
        definition += newline;
        result.push_back({{"name", name}, {"binding", span(*binding)}, {"before", {line, 0}},
            {"definition", std::move(definition)}});
    }
    return result;
}
} // namespace tua_editor
