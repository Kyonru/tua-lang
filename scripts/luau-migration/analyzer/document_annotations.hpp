#pragma once

#include "editor_document.hpp"
#include "editor_property_references.hpp"
#include "authored_expression.hpp"

#include <Luau/Cancellation.h>
#include <Luau/Frontend.h>
#include <Luau/Type.h>

#include <map>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <vector>

namespace tua_doc
{
using namespace Luau;

struct Annotations
{
    bool mustUse = false;
    std::optional<std::string> deprecated;
    std::string prose;
    std::vector<std::string> parameterTags;

    bool hasGuidance() const { return mustUse || deprecated.has_value(); }
};

inline std::string deprecationDocumentation(const std::string& guidance)
{
    std::string text = "**Deprecated.**";
    if (!guidance.empty())
    {
        text += ' ';
        for (char character : guidance)
        {
            if (std::string_view("\\`*_{}[]()<>#!|").find(character) != std::string_view::npos)
                text += '\\';
            text += character;
        }
    }
    return text;
}

using Lines = std::map<unsigned, Annotations>;

// The upstream lexer distinguishes adjacent documentation from identical
// spelling in strings and block comments. The declaration position comes
// from Luau's checked type when the annotation is consumed.
inline Lines capture(const SourceModule& source, const std::string& text)
{
    if (text.find("---") == std::string::npos)
        return {};
    const tua_editor::IndexedEditorSource view(text, nullptr);
    Lines result;
    Annotations block;
    bool proseOverflow = false;
    size_t parameterBytes = 0;
    unsigned next = 0;
    const auto& lines = view.analysis.starts;
    const auto blankLines = [&](unsigned first, unsigned end) {
        return first == end || std::string_view(text).substr(lines[first], lines[end] - lines[first])
            .find_first_not_of(" \t\r\n") == std::string_view::npos;
    };
    const auto flush = [&] {
        constexpr std::string_view parameterLabel = "**@param** ";
        for (const auto& parameter : block.parameterTags)
        {
            std::string_view detail(parameter);
            const auto first = detail.find_first_not_of(" \t", std::string_view("---@param").size());
            if (first == std::string_view::npos)
                continue;
            detail.remove_prefix(first);
            if (std::any_of(detail.begin(), detail.end(), [](unsigned char character) {
                    return (character < 32 && character != '\t') || character == 127;
                }))
                continue;
            const std::string_view separator = block.prose.empty() ? "" : "\n\n";
            if (block.prose.size() + separator.size() + parameterLabel.size() + detail.size() > 4096)
                break;
            block.prose += separator;
            block.prose += parameterLabel;
            block.prose += detail;
        }
        if (block.hasGuidance() || !block.prose.empty() || !block.parameterTags.empty())
        {
            auto declaration = next;
            while (declaration + 1 < lines.size() && blankLines(declaration, declaration + 1))
                ++declaration;
            if (declaration < lines.size())
                result.emplace(declaration, std::move(block));
        }
        block = {};
        proseOverflow = false;
        parameterBytes = 0;
    };
    for (const auto& comment : source.commentLocations)
    {
        if (result.size() == 4096)
            break;
        if (comment.type != Lexeme::Comment || comment.location.begin.line != comment.location.end.line)
            continue;
        const unsigned line = comment.location.begin.line;
        auto spelling = view.spelling(comment.location);
        auto indent = view.spelling(Location(Position(line, 0), comment.location.begin));
        if (indent.find_first_not_of(" \t") != std::string_view::npos ||
            spelling.substr(0, 3) != "---" || spelling.substr(0, 4) == "----")
            continue;
        if (line < next || !blankLines(next, line))
            flush();
        next = line + 1;
        spelling.remove_prefix(3);
        if (!spelling.empty() && spelling.back() == '\r')
            spelling.remove_suffix(1);
        const auto tag = spelling.find_first_not_of(" \t");
        if (tag == std::string_view::npos)
            continue;
        spelling.remove_prefix(tag);
        const auto split = spelling.find_first_of(" \t\r");
        const auto key = spelling.substr(0, split);
        if (key == "@nodiscard")
            block.mustUse = true;
        else if (key == "@deprecated")
        {
            const auto message = split == std::string_view::npos ? split : spelling.find_first_not_of(" \t\r", split);
            auto guidance = message == std::string_view::npos ? std::string_view{} : spelling.substr(message);
            if (guidance.size() > 512 || std::any_of(guidance.begin(), guidance.end(), [](unsigned char character) {
                return character < 32 && character != '\t';
            }))
                guidance = {};
            block.deprecated = std::string(guidance);
        }
        else if (key == "@param" && parameterBytes <= 4096)
        {
            parameterBytes += spelling.size() + 4;
            if (parameterBytes <= 4096 && block.parameterTags.size() < 64)
                block.parameterTags.push_back("---" + std::string(spelling));
            else
            {
                block.parameterTags.clear();
                parameterBytes = 4097;
            }
        }
        else if (spelling.front() != '@' && spelling.front() != '|' && !proseOverflow)
        {
            if (spelling.size() + block.prose.size() + 1 > 4096 ||
                std::any_of(spelling.begin(), spelling.end(), [](unsigned char character) {
                    return character < 32 && character != '\t';
                }))
            {
                block.prose.clear();
                proseOverflow = true;
            }
            else
            {
                if (!block.prose.empty())
                    block.prose += '\n';
                block.prose += spelling;
            }
        }
    }
    flush();
    return result;
}

class Index
{
public:
    void update(const SourceModule& source, const std::string& text)
    {
        auto annotations = capture(source, text);
        if (std::any_of(annotations.begin(), annotations.end(), [](const auto& line) { return line.second.hasGuidance(); }))
            guided.insert(source.name);
        else
            guided.erase(source.name);
        if (annotations.empty())
            documents.erase(source.name);
        else
            documents.insert_or_assign(source.name, std::move(annotations));
    }

    template<typename Sources>
    void retain(const Sources& sources)
    {
        for (auto it = documents.begin(); it != documents.end();)
            if (!sources.count(it->first))
            {
                guided.erase(it->first);
                it = documents.erase(it);
            }
            else
                ++it;
    }

    bool hasGuidance() const { return !guided.empty(); }

    void erase(const ModuleName& owner)
    {
        documents.erase(owner);
        guided.erase(owner);
    }

    void clear()
    {
        documents.clear();
        guided.clear();
    }

    const Annotations* at(const ModuleName& owner, Position start) const
    {
        const auto module = documents.find(owner);
        if (module == documents.end())
            return nullptr;
        const auto line = module->second.find(start.line);
        return line == module->second.end() ? nullptr : &line->second;
    }

    const Annotations* forType(TypeId type) const
    {
        if (documents.empty())
            return nullptr;
        const auto* function = type ? get<FunctionType>(follow(type)) : nullptr;
        if (function && function->definition && function->definition->definitionModuleName)
            return at(*function->definition->definitionModuleName, function->definition->definitionLocation.begin);
        return nullptr;
    }

    const Annotations* forProperty(TypeId receiver, const Name& name) const
    {
        if (documents.empty() || !receiver)
            return nullptr;
        const auto origins = tua_editor::propertyOrigins(receiver, name);
        if (!origins.unresolved && origins.locations.size() == 1)
        {
            const auto& origin = origins.locations.front();
            return at(origin.module, origin.declaration.begin);
        }
        return nullptr;
    }

    const Annotations* forExpression(const Module& module, const AstExpr* expression, bool prose = false) const
    {
        if (!expression || documents.empty())
            return nullptr;
        const auto matches = [prose](const Annotations* annotations) {
            return annotations && (prose ? !annotations->prose.empty() : annotations->hasGuidance());
        };
        if (const auto* type = module.astTypes.find(expression))
            if (const auto* annotations = forType(*type); matches(annotations))
                return annotations;
        if (const auto* field = expression->as<AstExprIndexName>())
            if (const auto* receiver = module.astTypes.find(field->expr))
                if (const auto* annotations = forProperty(*receiver, field->index.value); matches(annotations))
                    return annotations;
        return nullptr;
    }

private:
    std::map<ModuleName, Lines> documents;
    std::set<ModuleName> guided;
};

inline const std::vector<std::string>* parameterTagsForType(const Index& index, TypeId type)
{
    const auto* annotations = index.forType(type);
    return annotations && !annotations->parameterTags.empty() ? &annotations->parameterTags : nullptr;
}

enum class Rule
{
    Deprecated,
    MustUse,
};

struct Finding
{
    Rule rule;
    Location location;
    std::string message;
};

class Guidance final : public AstVisitor
{
public:
    Guidance(const Module& module, const Index& index, FrontendCancellationToken& cancellation)
        : module(module)
        , index(index)
        , cancellation(cancellation)
    {
    }

    bool visit(AstNode*) override
    {
        return findings.size() < 4096 && !cancellation.requested();
    }

    bool visit(AstExprLocal* expression) override { return use(expression); }
    bool visit(AstExprGlobal* expression) override { return use(expression); }
    bool visit(AstExprIndexName* expression) override { return use(expression); }

    bool visit(AstStatExpr* statement) override
    {
        if (!visit(static_cast<AstNode*>(statement)))
            return false;
        if (const auto* call = tua_source::ungroup(statement->expr)->as<AstExprCall>())
        {
            const auto* callee = tua_source::ungroup(call->func);
            if (const auto* tags = index.forExpression(module, callee); tags && tags->mustUse)
                if (auto path = tua_source::fieldPath(callee))
                    findings.push_back({Rule::MustUse, selection(callee), "result of `" + *path + "` must be used"});
        }
        return true;
    }

    bool visit(AstStatFunction* statement) override
    {
        if (visit(static_cast<AstNode*>(statement)))
            statement->func->visit(this);
        return false;
    }

    bool visit(AstStatAssign* statement) override
    {
        if (!visit(static_cast<AstNode*>(statement)))
            return false;
        for (auto* target : statement->vars)
        {
            if (auto* member = target->as<AstExprIndexName>())
                member->expr->visit(this);
            else if (auto* member = target->as<AstExprIndexExpr>())
            {
                member->expr->visit(this);
                member->index->visit(this);
            }
        }
        for (auto* value : statement->values)
            value->visit(this);
        return false;
    }

    std::vector<Finding> findings;

private:
    const Module& module;
    const Index& index;
    FrontendCancellationToken& cancellation;

    static Location selection(const AstExpr* expression)
    {
        if (auto member = expression->as<AstExprIndexName>())
            return member->indexLocation;
        return expression->location;
    }

    bool use(AstExpr* expression)
    {
        if (!visit(static_cast<AstNode*>(expression)))
            return false;
        if (const auto* tags = index.forExpression(module, expression); tags && tags->deprecated)
            if (auto path = tua_source::fieldPath(expression))
            {
                auto message = "API `" + *path + "` is deprecated";
                if (!tags->deprecated->empty())
                    message += "; " + *tags->deprecated;
                findings.push_back({Rule::Deprecated, selection(expression), std::move(message)});
            }
        return true;
    }
};
} // namespace tua_doc
