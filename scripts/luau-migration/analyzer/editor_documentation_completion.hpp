#pragma once

#include "editor_source_index.hpp"

namespace tua_editor
{
struct DocumentationCompletion
{
    Location replace;
    std::string text;
    std::string snippet;
};

inline bool simpleAnnotationType(const AstType* type, size_t depth = 0)
{
    if (depth >= 8)
        return false;
    if (const auto name = type->as<AstTypeReference>())
        return !name->hasParameterList;
    if (type->is<AstTypeSingletonBool>() || type->is<AstTypeSingletonString>())
        return true;
    if (const auto choices = type->as<AstTypeUnion>())
        return std::all_of(choices->types.begin(), choices->types.end(),
            [depth](const AstType* choice) { return simpleAnnotationType(choice, depth + 1); });
    return false;
}

inline std::optional<DocumentationCompletion> documentFunctionCompletion(const SourceModule& source, const Module& module,
    const IndexedEditorSource& view, Position cursor)
{
    if (cursor.column < 3 || cursor.line + 1 >= view.analysis.starts.size())
        return std::nullopt;
    const Position first{cursor.line, cursor.column - 3};
    const Location marker(first, cursor);
    if (view.spelling(marker) != "---")
        return std::nullopt;
    const auto indent = view.spelling(Location(Position(cursor.line, 0), first));
    if (indent.find_first_not_of(" \t") != std::string_view::npos)
        return std::nullopt;
    const auto comment = std::lower_bound(source.commentLocations.begin(), source.commentLocations.end(), first,
        [](const Comment& comment, Position point) { return comment.location.begin < point; });
    if (comment == source.commentLocations.end() || comment->type != Lexeme::Comment ||
        comment->location.begin != first || !comment->location.containsClosed(cursor))
        return std::nullopt;
    const auto end = view.analysis.starts[cursor.line + 1];
    const auto offset = view.analysis.offset(cursor);
    const auto replace = view.exact(marker);
    if (!offset || !replace || std::string_view(view.analysis.text).substr(*offset, end - *offset)
        .find_first_not_of(" \t\r\n") != std::string_view::npos)
        return std::nullopt;
    const auto declarationColumn = std::string_view(view.analysis.text).substr(end).find_first_not_of(" \t");
    if (declarationColumn == std::string_view::npos || declarationColumn > 1024)
        return std::nullopt;
    const Position declaration(cursor.line + 1, unsigned(declarationColumn));
    const auto ancestry = findAstAncestryOfPosition(source, declaration, true);
    const AstExprFunction* function = nullptr;
    for (auto node = ancestry.rbegin(); node != ancestry.rend(); ++node)
    {
        if ((*node)->location.begin != declaration)
            continue;
        if (const auto local = (*node)->as<AstStatLocalFunction>())
            function = local->func;
        else if (const auto member = (*node)->as<AstStatFunction>())
            function = member->func;
        if (function)
            break;
    }
    if (!function || !function->argLocation || function->args.size > 32 ||
        function->generics.size || function->genericPacks.size)
        return std::nullopt;

    const auto annotation = [&](const AstType* type) -> std::optional<std::string> {
        if (!simpleAnnotationType(type) || !view.exact(type->location))
            return std::nullopt;
        const auto spelling = view.spelling(type->location);
        if (spelling.size() > 512 || spelling.find_first_of("\r\n") != std::string_view::npos)
            return std::nullopt;
        return std::string(spelling);
    };
    const auto appendType = [&](std::string& text, const AstType* type) {
        if (const auto spelling = annotation(type))
        {
            text += *spelling;
            return true;
        }
        return false;
    };
    DocumentationCompletion completed{*replace, {}, {}};
    const std::string newline = end >= 2 && view.analysis.text[end - 2] == '\r' ? "\r\n" : "\n";
    size_t placeholder = 0;
    const auto add = [&](const std::string& line) {
        if (placeholder)
        {
            completed.text += newline + std::string(indent);
            completed.snippet += newline + std::string(indent);
        }
        completed.text += line;
        for (const char byte : line)
        {
            if (byte == '\\' || byte == '$' || byte == '}')
                completed.snippet += '\\';
            completed.snippet += byte;
        }
        completed.snippet += " ${" + std::to_string(++placeholder) + ":description}";
    };
    const auto functionType = module.astTypes.find(function);
    const auto checked = functionType ? get<FunctionType>(follow(*functionType)) : nullptr;
    const auto args = checked ? flatten(checked->argTypes).first : std::vector<TypeId>{};
    size_t index = function->self ? 1 : 0;
    for (const auto* argument : function->args)
    {
        std::string line = "---@param " + std::string(argument->name.value) + " ";
        if (argument->annotation)
        {
            if (!appendType(line, argument->annotation))
                return std::nullopt;
        }
        else
        {
            const auto type = index < args.size() ? args[index] : nullptr;
            if (type && isNumber(type))
                line += "number";
            else if (type && isString(type))
                line += "string";
            else if (type && isBoolean(type))
                line += "boolean";
            else
                return std::nullopt;
        }
        add(line);
        ++index;
    }
    if (function->vararg)
    {
        const auto vararg = function->varargAnnotation ? function->varargAnnotation->as<AstTypePackVariadic>() : nullptr;
        std::string line = "---@vararg ";
        if (!vararg || !appendType(line, vararg->variadicType))
            return std::nullopt;
        add(line);
    }
    if (function->returnAnnotation)
    {
        const auto result = function->returnAnnotation->as<AstTypePackExplicit>();
        if (!result || result->typeList.tailType || result->typeList.types.size > 32)
            return std::nullopt;
        std::string line = "---@return ";
        bool firstType = true;
        for (const auto* type : result->typeList.types)
        {
            if (!firstType)
                line += ", ";
            if (!appendType(line, type))
                return std::nullopt;
            firstType = false;
        }
        if (!firstType)
            add(line);
    }
    return placeholder ? std::optional<DocumentationCompletion>(std::move(completed)) : std::nullopt;
}
} // namespace tua_editor
