#pragma once

#include "document_annotations.hpp"
#include "editor_source_index.hpp"
#include <sstream>

namespace tua_editor
{
struct StructuralMethodStub
{
    TypeId type;
    bool conflicting = false;
};

inline bool collectRequiredMethods(TypeId type, std::map<Name, StructuralMethodStub>& methods, std::set<TypeId>& seen)
{
    type = follow(type);
    if (!seen.insert(type).second)
        return true;
    if (seen.size() > 64)
        return false;
    if (auto intersection = get<IntersectionType>(type))
        return std::all_of(intersection->parts.begin(), intersection->parts.end(),
            [&](TypeId part) { return collectRequiredMethods(part, methods, seen); });
    const auto table = get<TableType>(type);
    if (!table || table->indexer)
        return false;
    for (const auto& [field, property] : table->props)
    {
        auto selected = property.readTy ? property.readTy : property.writeTy;
        if (!selected)
            continue;
        TypeId required = follow(*selected);
        auto [slot, inserted] = methods.try_emplace(field, StructuralMethodStub{required});
        if (methods.size() > 64)
            return false;
        if (!inserted && !slot->second.conflicting && required != slot->second.type)
        {
            const auto previous = get<FunctionType>(slot->second.type);
            const auto current = get<FunctionType>(required);
            slot->second.conflicting = !previous || !current || !previous->generics.empty() || !current->generics.empty() ||
                !previous->genericPacks.empty() || !current->genericPacks.empty() || *required != *slot->second.type;
        }
        if (property.writeTy && property.readTy && follow(*property.writeTy) != follow(*property.readTy))
            slot->second.conflicting = true;
    }
    return true;
}

inline std::optional<std::string> renderMethodStub(const Name& field, const FunctionType& function,
    const std::string& label, const std::string& indent, const std::string& extraIndent, const std::string& newline,
    const tua_doc::Annotations* documentation)
{
    const auto arguments = flatten(function.argTypes);
    const auto returns = flatten(function.retTypes);
    if (arguments.first.size() > 32 || returns.first.size() > 32 ||
        (arguments.second && !get<VariadicTypePack>(follow(*arguments.second))) ||
        (returns.second && !get<VariadicTypePack>(follow(*returns.second))))
        return std::nullopt;
    std::string result;
    if (documentation && !documentation->prose.empty())
    {
        std::istringstream lines(documentation->prose);
        std::string line;
        while (std::getline(lines, line))
            result += indent + (line.empty() ? "---" : "--- " + line) + newline;
        for (const auto& tag : documentation->parameterTags)
            result += indent + tag + newline;
    }
    result += indent + field + " = function(";
    std::set<Name> argumentsUsed;
    for (size_t index = 0; index < arguments.first.size(); ++index)
    {
        if (index)
            result += ", ";
        Name parameter;
        if (index < function.argNames.size() && function.argNames[index])
            parameter = function.argNames[index]->name;
        if (!validRenameIdentifier(parameter) || argumentsUsed.count(parameter))
            parameter = "_arg" + std::to_string(index + 1);
        while (!argumentsUsed.insert(parameter).second)
            parameter += "_";
        result += parameter;
    }
    if (arguments.second)
        result += arguments.first.empty() ? "..." : ", ...";
    result += ")";
    const bool singleReturn = returns.first.size() == 1 && !returns.second;
    if (!singleReturn)
    {
        // This placeholder always throws. Declare its empty or bottom pack
        // explicitly so Luau does not infer an open pack for an error-only body.
        result += ": (";
        for (size_t index = 0; index < returns.first.size(); ++index)
            result += index == 0 ? "never" : ", never";
        if (returns.second)
            result += returns.first.empty() ? "...never" : ", ...never";
        result += ")";
    }
    result += newline + indent + extraIndent;
    if (singleReturn)
        result += "return ";
    result += "error(\"TODO: implement " + label + "\")" + newline;
    return result + indent + "end," + newline;
}

struct StructuralMethodEdit
{
    Location range;
    std::string text;
};

inline std::optional<StructuralMethodEdit> missingStructuralMethods(const SourceModule& source, const Module& module,
    const TypeError& error, const IndexedEditorSource& view, const tua_doc::Index& annotations)
{
    TypeId wanted = nullptr;
    if (auto missing = get<MissingProperties>(error); missing && missing->context == MissingProperties::Missing)
        wanted = missing->superType;
    else if (auto mismatch = get<TypeMismatch>(error); mismatch && mismatch->wantedType &&
        get<IntersectionType>(follow(mismatch->wantedType)))
        wanted = mismatch->wantedType;
    if (!wanted)
        return std::nullopt;
    const auto ancestry = findAstAncestryOfPosition(source, error.location.begin, true);
    const AstExprTable* table = nullptr;
    std::string binding;
    for (auto node : ancestry)
    {
        if (auto local = node->as<AstStatLocal>(); local && local->vars.size == 1 && local->values.size == 1)
            binding = local->vars.data[0]->name.value;
        if (auto candidate = node->as<AstExprTable>(); candidate && candidate->location == error.location)
            table = candidate;
    }
    if (!table || !module.astExpectedTypes.find(table))
        return std::nullopt;

    std::map<Name, StructuralMethodStub> candidates;
    std::set<TypeId> seen;
    if (!collectRequiredMethods(wanted, candidates, seen))
        return std::nullopt;
    for (const auto& item : table->items)
    {
        const auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr;
        if (!key)
            return std::nullopt;
        candidates.erase(Name(key->value.data, key->value.size));
    }

    const auto authored = view.exact(table->location);
    if (!authored)
        return std::nullopt;
    const auto start = view.authored.offset(authored->begin);
    const auto end = view.authored.offset(authored->end);
    if (!start || !end || *start + 1 >= *end || view.authored.text[*end - 1] != '}')
        return std::nullopt;
    const auto& text = view.authored.text;
    const std::string newline = text.find("\r\n") == std::string::npos ? "\n" : "\r\n";
    const auto whitespace = [](std::string_view bytes) { return bytes.find_first_not_of(" \t\r\n") == std::string_view::npos; };
    auto close = *end - 1;
    const auto closeLine = view.authored.starts[authored->end.line];
    const auto openingLine = view.authored.starts[authored->begin.line];
    const auto initialText = std::string_view(text).substr(openingLine, *start - openingLine);
    const std::string baseIndent(initialText.substr(0, initialText.find_first_not_of(" \t")));
    const bool multiline = authored->begin.line < authored->end.line && whitespace(std::string_view(text).substr(closeLine, close - closeLine));
    if (multiline)
        close = closeLine;
    size_t insertion = close;
    std::string prefix = multiline ? "" : newline;
    std::string step = "  ";
    if (table->items.size)
    {
        const auto first = view.exact(table->items.data[0].key->location);
        const auto last = view.exact(table->items.data[table->items.size - 1].value->location);
        if (!first || !last)
            return std::nullopt;
        const auto firstOffset = view.authored.offset(first->begin);
        const auto lastOffset = view.authored.offset(last->end);
        if (!firstOffset || !lastOffset || *lastOffset > close)
            return std::nullopt;
        const auto lead = std::string_view(text).substr(view.authored.starts[first->begin.line],
            *firstOffset - view.authored.starts[first->begin.line]);
        if (lead.size() > baseIndent.size() && whitespace(lead))
            step = std::string(lead.substr(baseIndent.size()));
        const auto after = std::string_view(text).substr(*lastOffset, close - *lastOffset);
        const auto separator = after.find_first_not_of(" \t\r\n");
        if (separator == std::string_view::npos)
        {
            insertion = *lastOffset;
            prefix = "," + std::string(multiline ? after : std::string_view(newline));
        }
        else if (after[separator] != ',' && after[separator] != ';')
            return std::nullopt;
    }
    const auto begin = view.authored.position(insertion);
    const auto finish = view.authored.position(close);
    if (!begin || !finish)
        return std::nullopt;

    std::string generated;
    for (const auto& [field, candidate] : candidates)
    {
        if (candidate.conflicting || !validRenameIdentifier(field))
            continue;
        if (const auto function = get<FunctionType>(candidate.type))
        {
            const auto label = binding.empty() ? field : binding + "." + field;
            if (auto stub = renderMethodStub(field, *function, label, baseIndent + step, step, newline,
                    annotations.forProperty(wanted, field)))
                generated += *stub;
        }
        if (generated.size() > maxLabelBytes)
            return std::nullopt;
    }
    if (generated.empty())
        return std::nullopt;
    return StructuralMethodEdit{Location(*begin, *finish), prefix + generated + (multiline ? "" : baseIndent)};
}
} // namespace tua_editor
