// Source edits for checked expressions and lexical locals.
#pragma once

#include "editor_references.hpp"
#include "editor_source_index.hpp"

namespace tua_editor
{
struct RefactorBindings
{
    std::map<const AstLocal*, std::vector<const AstExprLocal*>> uses;
    std::map<std::string_view, size_t> names;
    std::set<const AstLocal*> writes;

    void write(const AstExpr* target)
    {
        if (const auto local = target->as<AstExprLocal>())
            writes.insert(local->local);
    }
};

inline bool simpleScalar(TypeId type)
{
    if (!type)
        return false;
    if (get<SingletonType>(follow(type)))
        return true;
    const auto primitive = get<PrimitiveType>(follow(type));
    return primitive && (primitive->type == PrimitiveType::NilType || primitive->type == PrimitiveType::Boolean ||
        primitive->type == PrimitiveType::Number || primitive->type == PrimitiveType::String);
}

inline bool stableExpression(const Module& module, const AstExpr* value,
    std::vector<const AstLocal*>& inputs, size_t depth = 0)
{
    if (depth == 32)
        return false;
    if (const auto group = value->as<AstExprGroup>())
        return stableExpression(module, group->expr, inputs, depth + 1);
    if (value->is<AstExprConstantNumber>() || value->is<AstExprConstantString>() ||
        value->is<AstExprConstantBool>() || value->is<AstExprConstantNil>())
        return true;
    if (const auto name = value->as<AstExprLocal>())
    {
        if (std::find(inputs.begin(), inputs.end(), name->local) == inputs.end())
            inputs.push_back(name->local);
        return true;
    }
    if (const auto unary = value->as<AstExprUnary>())
    {
        const auto type = module.astTypes.find(unary->expr);
        const bool pure = unary->op == AstExprUnary::Not ||
            (type && (unary->op == AstExprUnary::Minus ? isNumber(*type) : isString(*type)));
        return pure && stableExpression(module, unary->expr, inputs, depth + 1);
    }
    const auto binary = value->as<AstExprBinary>();
    if (!binary)
        return false;
    const auto left = module.astTypes.find(binary->left);
    const auto right = module.astTypes.find(binary->right);
    const bool numbers = left && right && isNumber(*left) && isNumber(*right);
    const bool strings = left && right && isString(*left) && isString(*right);
    bool pure = false;
    switch (binary->op)
    {
    case AstExprBinary::Add:
    case AstExprBinary::Sub:
    case AstExprBinary::Mul:
    case AstExprBinary::Div:
    case AstExprBinary::FloorDiv:
    case AstExprBinary::Mod:
    case AstExprBinary::Pow:
        pure = numbers;
        break;
    case AstExprBinary::Concat:
        pure = strings;
        break;
    case AstExprBinary::CompareLt:
    case AstExprBinary::CompareLe:
    case AstExprBinary::CompareGt:
    case AstExprBinary::CompareGe:
        pure = numbers || strings;
        break;
    case AstExprBinary::CompareEq:
    case AstExprBinary::CompareNe:
        pure = left && right && simpleScalar(*left) && simpleScalar(*right);
        break;
    case AstExprBinary::And:
    case AstExprBinary::Or:
        pure = true;
        break;
    default:
        break;
    }
    return pure && stableExpression(module, binary->left, inputs, depth + 1) &&
        stableExpression(module, binary->right, inputs, depth + 1);
}

inline std::optional<std::string> statementIndent(const IndexedEditorSource& view, const Location& statement)
{
    const auto start = view.authored.offset(statement.begin);
    if (!start)
        return std::nullopt;
    const auto first = view.authored.starts[statement.begin.line];
    auto indent = view.authored.text.substr(first, *start - first);
    if (indent.find_first_not_of(" \t") != std::string::npos)
        return std::nullopt;
    return indent;
}

inline std::optional<std::string> uniqueRefactorName(const std::set<std::string>& names, const std::string& base)
{
    if (!names.count(base))
        return base;
    for (size_t suffix = 2; suffix < 100; ++suffix)
    {
        auto name = base + std::to_string(suffix);
        if (!names.count(name))
            return name;
    }
    return std::nullopt;
}

inline Json expressionTextEdit(const Location& location, std::string text)
{
    return {{"span", span(location)}, {"newText", std::move(text)}};
}

inline Json extractExpressionActions(const SourceModule& source, const Module& module, Position position,
    const Location& selection, const IndexedEditorSource& view, const RefactorBindings& bindings,
    const std::set<std::string>& names, const std::string& newline)
{
    Json result = Json::array();
    if (selection.begin == selection.end || selection.begin.line != selection.end.line)
        return result;
    const auto ancestry = findAstAncestryOfPosition(source, position, true);
    const AstExpr* expression = nullptr;
    const AstStatLocal* local = nullptr;
    for (auto node = ancestry.rbegin(); node != ancestry.rend(); ++node)
    {
        if ((*node)->asType() || (*node)->is<AstExprFunction>())
            return result;
        if (const auto value = (*node)->asExpr())
            if (view.exact(value->location) == selection)
                expression = value;
        if (const auto statement = (*node)->as<AstStatLocal>())
        {
            local = statement;
            break;
        }
        if ((*node)->asStat())
            return result;
    }
    if (!expression || !local || local->vars.size != 1 || local->values.size != 1 || local->vars.data[0]->annotation)
        return result;
    const auto statement = view.exact(local->location);
    const auto indent = statement ? statementIndent(view, *statement) : std::nullopt;
    if (!indent)
        return result;
    std::vector<const AstLocal*> inputs;
    const bool stable = stableExpression(module, expression, inputs) &&
        std::none_of(inputs.begin(), inputs.end(), [&](const AstLocal* input) { return bindings.writes.count(input); });
    if (local->values.data[0] != expression && !stable)
        return result;
    const auto excerpt = std::string(view.spelling(expression->location));
    if (excerpt.empty() || excerpt.size() > maxLabelBytes / 2)
        return result;
    const auto first = Position(statement->begin.line, 0);
    const Location insertion(first, first);
    if (const auto name = uniqueRefactorName(names, "extracted"))
    {
        auto declaration = *indent + "local " + *name + " = " + excerpt + newline;
        result.push_back({{"kind", "extract-local"}, {"name", *name}, {"edits", Json::array({
            expressionTextEdit(insertion, std::move(declaration)), expressionTextEdit(selection, *name)})}});
    }
    if (stable)
        if (const auto name = uniqueRefactorName(names, "extractedFunction"))
        {
            std::string parameters;
            for (const auto* parameter : inputs)
            {
                if (!parameters.empty())
                    parameters += ", ";
                parameters += parameter->name.value;
            }
            auto declaration = *indent + "local function " + *name + "(" + parameters + ")" + newline +
                *indent + "  return " + excerpt + newline + *indent + "end" + newline + newline;
            result.push_back({{"kind", "extract-function"}, {"name", *name}, {"edits", Json::array({
                expressionTextEdit(insertion, std::move(declaration)),
                expressionTextEdit(selection, *name + "(" + parameters + ")")})}});
        }
    return result;
}

inline Json inlineLocalActions(const Module& module, const std::vector<const AstStatLocal*>& locals,
    const IndexedEditorSource& view, const Location& selection, const RefactorBindings& bindings,
    FrontendCancellationToken& cancellation)
{
    Json result = Json::array();
    for (const auto* statement : locals)
    {
        if (cancellation.requested() || result.size() >= 512)
            break;
        if (statement->vars.size != 1 || statement->values.size != 1)
            continue;
        const auto local = statement->vars.data[0];
        const auto binding = view.exact(local->location);
        if (!binding || selection.end < binding->begin || binding->end < selection.begin ||
            local->annotation || bindings.writes.count(local))
            continue;
        const auto owned = view.exact(statement->location);
        if (!owned || owned->begin.line != owned->end.line || !statementIndent(view, *owned))
            continue;
        const auto line = owned->begin.line;
        const auto end = view.authored.offset(owned->end);
        const auto nextLine = line + 1 < view.authored.starts.size() ? view.authored.starts[line + 1] : view.authored.text.size();
        if (!end || std::string_view(view.authored.text).substr(*end, nextLine - *end).find_first_not_of(" \t\r\n;") != std::string_view::npos)
            continue;
        const auto next = view.authored.position(nextLine);
        const auto references = bindings.uses.find(local);
        if (!next || references == bindings.uses.end() || references->second.empty() || references->second.size() >= 512)
            continue;
        const auto value = statement->values.data[0];
        std::vector<const AstLocal*> inputs;
        if (!stableExpression(module, value, inputs) || std::any_of(inputs.begin(), inputs.end(), [&](const AstLocal* input) {
                const auto declarations = bindings.names.find(input->name.value);
                return bindings.writes.count(input) || declarations == bindings.names.end() || declarations->second != 1;
            }))
            continue;
        const auto excerpt = std::string(view.spelling(value->location));
        if (excerpt.empty() || excerpt.size() > maxLabelBytes / 2)
            continue;
        const auto replacement = "(" + excerpt + ")";
        Json edits = Json::array({expressionTextEdit(Location(Position(line, 0), *next), "")});
        for (const auto* use : references->second)
        {
            const auto location = view.exact(use->location);
            if (!location || location->begin < *next || use->upvalue)
                break;
            edits.push_back(expressionTextEdit(*location, replacement));
        }
        if (edits.size() == references->second.size() + 1)
            result.push_back({{"kind", "inline-local"}, {"name", local->name.value}, {"edits", std::move(edits)}});
    }
    return result;
}
} // namespace tua_editor
