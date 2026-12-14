// Isolated M3 source-operation extractor. Uses only the exact pinned Luau
// parser, lexer, CST and bytecode legality check. No filesystem resolver,
// project code execution, type inference or generated-text source matching.
#include "native_operations.hpp"
#include "luacats_type.hpp"
#include "../analyzer/source_text_gate.hpp"

#include <Luau/Allocator.h>
#include <Luau/Ast.h>
#include <Luau/BytecodeBuilder.h>
#include <Luau/Compiler.h>
#include <Luau/Cst.h>
#include <Luau/Lexer.h>
#include <Luau/Parser.h>

#include <nlohmann/json.hpp>

#include <algorithm>
#include <cmath>
#include <cctype>
#include <cstring>
#include <iomanip>
#include <iostream>
#include <limits>
#include <locale>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

using Json = nlohmann::json;
using namespace Luau;

namespace
{
constexpr size_t maxSourceBytes = 1024 * 1024;
// Used by the owned ABI; the standalone evidence executable emits a plan
// directly to stdout.
#ifdef TUA_LUAU_OPERATIONS_LIBRARY
constexpr size_t maxPlanBytes = 32 * 1024 * 1024;
#endif

struct Range
{
    size_t begin;
    size_t end;
};

bool contains(Range outer, Range inner)
{
    return outer.begin <= inner.begin && inner.end <= outer.end;
}

bool overlaps(Range a, Range b)
{
    return a.begin < b.end && b.begin < a.end;
}

Json rangeJson(Range range)
{
    return {range.begin, range.end};
}

struct Token
{
    Range range;
    Lexeme::Type type;
};

class Source
{
public:
    const std::string& text;
    std::vector<size_t> lines{0};
    std::vector<Token> tokens;
    std::set<std::string> names;

    Source(const std::string& text, AstNameTable& nameTable) : text(text)
    {
        for (size_t i = 0; i < text.size(); ++i)
            if (text[i] == '\n')
                lines.push_back(i + 1);
        Lexer lexer{text.data(), text.size(), nameTable};
        lexer.setSkipComments(false);
        for (auto lexeme = lexer.next(); lexeme.type != Lexeme::Eof; lexeme = lexer.next())
        {
            auto r = bytes(lexeme.location);
            tokens.push_back({r, lexeme.type});
            if (lexeme.type == Lexeme::Name)
                names.insert(std::string(slice(r)));
        }
        if (!std::is_sorted(tokens.begin(), tokens.end(), [](const Token& a, const Token& b) {
                return a.range.begin < b.range.begin;
            }))
            throw std::runtime_error("Pinned lexer token order is invalid");
    }

    size_t offset(Position p) const
    {
        if (p.line >= lines.size())
            throw std::runtime_error("AST position outside source");
        size_t value = lines[p.line] + p.column;
        size_t limit = p.line + 1 < lines.size() ? lines[p.line + 1] : text.size();
        if (value > limit || value > text.size())
            throw std::runtime_error("AST column outside source");
        if (value < text.size() && (static_cast<unsigned char>(text[value]) & 0xc0) == 0x80)
            throw std::runtime_error("AST position splits UTF-8");
        return value;
    }

    Position position(size_t offset) const
    {
        if (offset > text.size())
            throw std::runtime_error("Invalid source anchor");
        auto it = std::upper_bound(lines.begin(), lines.end(), offset);
        size_t line = static_cast<size_t>(it - lines.begin() - 1);
        return Position{static_cast<unsigned>(line), static_cast<unsigned>(offset - lines[line])};
    }

    Range bytes(Location location) const
    {
        Range r{offset(location.begin), offset(location.end)};
        if (r.begin > r.end)
            throw std::runtime_error("Reversed AST source range");
        return r;
    }

    Json span(Range range) const
    {
        auto start = position(range.begin);
        auto end = position(range.end);
        return {{"start", {start.line, start.column}}, {"end", {end.line, end.column}}};
    }

    std::string_view slice(Range range) const
    {
        if (range.begin > range.end || range.end > text.size())
            throw std::runtime_error("Invalid source slice");
        return std::string_view{text}.substr(range.begin, range.end - range.begin);
    }

    const Token& token(Position p, std::string_view expected = {}) const
    {
        size_t at = offset(p);
        auto it = std::lower_bound(tokens.begin(), tokens.end(), at, [](const Token& t, size_t value) {
            return t.range.begin < value;
        });
        if (it == tokens.end() || it->range.begin != at || (!expected.empty() && slice(it->range) != expected))
            throw std::runtime_error("Pinned CST token/span mismatch");
        return *it;
    }

    std::string fresh(const char* role)
    {
        for (;;)
        {
            auto name = std::string("__tua_") + role + "_" + std::to_string(++counter);
            if (names.insert(name).second)
                return name;
        }
    }

private:
    size_t counter = 0;
};

// A source segment preserves its actual authored byte interval. Generated
// text has a precise authored anchor (or null for generated module preludes).
// A recipe may recursively copy a subinterval containing another operation;
// the final emitted contract contains only composed, nonoverlapping edits.
struct Piece
{
    bool copy;
    Range range;
    std::string generated;
    std::string kind;
    bool anchored = true;
};

Piece copy(Range range)
{
    return {true, range, {}, {}, true};
}

Piece gen(std::string text, Range anchor, const char* kind, bool anchored = true)
{
    return {false, anchor, std::move(text), kind, anchored};
}

struct Operation
{
    Range range;
    std::string kind;
    std::vector<Piece> parts;
    std::vector<size_t> children;
};

class Planner : public AstVisitor
{
public:
    Source& source;
    const ParseResult& parse;
    Json diagnostics = Json::array();
    Json requirements = Json::array();
    std::vector<Operation> operations;
    std::vector<Piece> prelude;

    Planner(Source& source, const ParseResult& parse) : source(source), parse(parse) {}

    Range bytes(const AstNode* node) const { return source.bytes(node->location); }

    template<typename T>
    const T& cst(AstNode* node) const
    {
        auto found = parse.cstNodeMap.find(node);
        auto result = found ? (*found)->as<T>() : nullptr;
        if (!result)
            throw std::runtime_error("Missing pinned CST metadata");
        return *result;
    }

    void reject(Range range, const std::string& message)
    {
        diagnostics.push_back({{"origin", "target"}, {"range", rangeJson(range)}, {"span", source.span(range)}, {"message", message}});
    }

    void require(Range range, const char* kind, const char* helper = nullptr)
    {
        Json requirement{{"kind", kind}, {"range", rangeJson(range)}, {"span", source.span(range)}};
        if (helper)
            requirement["helper"] = helper;
        requirements.push_back(std::move(requirement));
    }

    void add(Range range, const char* kind, std::vector<Piece> parts)
    {
        if (range.begin >= range.end)
            throw std::runtime_error("An authored operation must own a nonempty source interval");
        operations.push_back({range, kind, std::move(parts), {}});
    }

    // Erase only syntax within an AST-owned interval. Keep whitespace and
    // exact comment tokens, including comments embedded in type syntax.
    std::vector<Piece> trivia(Range range) const
    {
        std::vector<Piece> parts;
        size_t cursor = range.begin;
        auto it = std::lower_bound(source.tokens.begin(), source.tokens.end(), range.begin,
            [](const Token& token, size_t at) { return token.range.end <= at; });
        for (; it != source.tokens.end() && it->range.begin < range.end; ++it)
        {
            if (!contains(range, it->range))
                throw std::runtime_error("Erasure splits a pinned lexer token");
            if (it->type == Lexeme::Comment || it->type == Lexeme::BlockComment)
                continue;
            if (cursor < it->range.begin)
                parts.push_back(copy({cursor, it->range.begin}));
            cursor = it->range.end;
        }
        if (cursor < range.end)
            parts.push_back(copy({cursor, range.end}));
        return parts;
    }

    void appendTrivia(std::vector<Piece>& parts, Range range) const
    {
        auto kept = trivia(range);
        parts.insert(parts.end(), kept.begin(), kept.end());
    }

    void erase(Range range, const char* kind = "erase-type")
    {
        add(range, kind, trivia(range));
    }

    void annotation(AstLocal* local, Position colon)
    {
        if (local->annotation)
            erase({source.token(colon, ":").range.begin, bytes(local->annotation).end});
    }

    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }

    bool visit(AstStatTypeAlias* node) override
    {
        // Parser location includes a consumed trailing semicolon.
        erase(bytes(node));
        return false;
    }

    bool visit(AstStatTypeFunction* node) override
    {
        reject(bytes(node), "User-defined type functions are not allowed");
        return false;
    }

    bool visit(AstStatLocal* node) override
    {
        const bool hoisted = hoistedLocals.count(node->vars.data[0]) != 0;
        if (hoisted)
        {
            // All variables of the declaration are hoisted together, so
            // multiple-assignment and multi-return behavior is unchanged.
            if (!node->values.size)
            {
                erase(bytes(node), "continue-local");
                return false;
            }
            erase(source.token(node->location.begin, "local").range, "continue-local");
            for (auto local : node->vars)
                rename(local, source.bytes(local->location));
        }
        const auto& concrete = cst<CstStatLocal>(node);
        for (size_t i = 0; i < node->vars.size; ++i)
            if (node->vars.data[i]->annotation)
            {
                if (i >= concrete.varsAnnotationColonPositions.size)
                    throw std::runtime_error("Missing local annotation colon");
                annotation(node->vars.data[i], concrete.varsAnnotationColonPositions.data[i]);
            }
        for (auto value : node->values)
            value->visit(this);
        return false;
    }

    bool visit(AstStatLocalFunction* node) override
    {
        auto found = hoistedLocals.find(node->name);
        if (found != hoistedLocals.end())
        {
            const auto& concrete = cst<CstStatLocalFunction>(node);
            const auto local = source.token(concrete.localKeywordPosition, "local").range;
            const auto function = source.token(concrete.functionKeywordPosition, "function").range;
            const auto name = source.bytes(node->name->location);
            std::vector<Piece> parts{gen(found->second + " = function", name, "continue-local")};
            appendTrivia(parts, {local.end, function.begin});
            appendTrivia(parts, {function.end, name.begin});
            add({local.begin, name.end}, "continue-local", std::move(parts));
        }
        node->func->visit(this);
        return false;
    }

    bool visit(AstExprLocal* node) override
    {
        rename(node->local, bytes(node));
        return false;
    }

    bool visit(AstExprFunction* node) override
    {
        for (auto attribute : node->attributes)
            reject(bytes(attribute), "Function attributes need an explicit stock-Lua target qualification");
        const auto& concrete = cst<CstExprFunction>(node);
        if (node->generics.size || node->genericPacks.size)
            erase({source.token(concrete.openGenericsPosition, "<").range.begin,
                source.token(concrete.closeGenericsPosition, ">").range.end});
        for (size_t i = 0; i < node->args.size; ++i)
            if (node->args.data[i]->annotation)
            {
                if (i >= concrete.argsAnnotationColonPositions.size)
                    throw std::runtime_error("Missing parameter annotation colon");
                annotation(node->args.data[i], concrete.argsAnnotationColonPositions.data[i]);
            }
        if (node->varargAnnotation)
            erase({source.token(concrete.varargAnnotationColonPosition, ":").range.begin, bytes(node->varargAnnotation).end});
        if (node->returnAnnotation)
            erase({source.token(concrete.returnSpecifierPosition, ":").range.begin, bytes(node->returnAnnotation).end});
        auto outerLoops = std::move(loops);
        loops.clear();
        node->body->visit(this);
        loops = std::move(outerLoops);
        return false;
    }

    bool visit(AstExprTypeAssertion* node) override
    {
        const auto& concrete = cst<CstExprTypeAssertion>(node);
        const auto op = source.token(concrete.opPosition, "::").range;
        const auto expression = bytes(node->expr);
        std::vector<Piece> parts{gen("(", op, "cast"), copy(expression)};
        appendTrivia(parts, {expression.end, bytes(node).end});
        parts.push_back(gen(")", op, "cast"));
        add(bytes(node), "cast", std::move(parts));
        node->expr->visit(this);
        return false;
    }

    bool visit(AstExprInstantiate* node) override
    {
        const auto& concrete = cst<CstExprExplicitTypeInstantiation>(node).instantiation;
        erase({source.token(concrete.leftArrow1Position, "<").range.begin,
            source.token(concrete.rightArrow2Position, ">").range.end});
        node->expr->visit(this);
        return false;
    }

    bool visit(AstExprCall* node) override
    {
        if (node->typeArguments.size)
        {
            const auto concrete = cst<CstExprCall>(node).explicitTypes;
            if (!concrete)
                throw std::runtime_error("Missing explicit call type instantiation");
            erase({source.token(concrete->leftArrow1Position, "<").range.begin,
                source.token(concrete->rightArrow2Position, ">").range.end});
        }
        return true;
    }

    bool visit(AstStatCompoundAssign* node) override
    {
        if (node->op == AstExprBinary::FloorDiv)
        {
            reject(bytes(node), "Floor-division assignment needs checked numeric operand proof");
            return false;
        }
        std::string binary = toString(node->op);
        static const std::set<std::string> supported{"+", "-", "*", "/", "%", "^", ".."};
        if (!supported.count(binary))
        {
            reject(bytes(node), "Unsupported compound assignment operator");
            return false;
        }
        const auto& concrete = cst<CstStatCompoundAssign>(node);
        const auto op = source.token(concrete.opPosition, binary + "=").range;
        const auto lhs = bytes(node->var);
        const auto rhs = bytes(node->value);
        const auto statement = bytes(node);
        std::vector<Piece> parts;
        constexpr const char* kind = "compound-assignment";
        if (node->var->is<AstExprLocal>() || node->var->is<AstExprGlobal>())
        {
            parts.push_back(copy(lhs));
            appendTrivia(parts, {lhs.end, op.begin});
            parts.push_back(gen("= ", op, kind));
            parts.push_back(copy(lhs));
            parts.push_back(gen(" " + binary + " (", op, kind));
            parts.push_back(copy({op.end, rhs.end}));
            parts.push_back(gen(")", op, kind));
        }
        else
        {
            const auto receiverName = source.fresh("receiver");
            const auto keyName = source.fresh("key");
            const AstExpr* receiver = nullptr;
            Range key{};
            Range beforeKey{};
            Range afterKey{};
            std::optional<std::string> field;
            if (const auto index = node->var->as<AstExprIndexName>())
            {
                receiver = index->expr;
                const auto dot = source.token(index->opPosition, ".").range;
                key = source.bytes(index->indexLocation);
                beforeKey = {bytes(receiver).end, key.begin};
                afterKey = {key.end, op.begin};
                (void)dot;
                field = quote(index->index.value);
            }
            else if (const auto index = node->var->as<AstExprIndexExpr>())
            {
                receiver = index->expr;
                const auto& indexCst = cst<CstExprIndexExpr>(index);
                auto open = source.token(indexCst.openBracketPosition, "[").range;
                auto close = source.token(indexCst.closeBracketPosition, "]").range;
                key = {open.end, close.begin};
                beforeKey = {bytes(receiver).end, open.begin};
                afterKey = {close.end, op.begin};
            }
            else
            {
                reject(lhs, "Unsupported compound assignment target");
                return false;
            }
            parts.push_back(gen("do local " + receiverName + " = ", bytes(receiver), kind));
            parts.push_back(copy(bytes(receiver)));
            appendTrivia(parts, beforeKey);
            parts.push_back(gen("\nlocal " + keyName + " = ", key, kind));
            if (field)
                parts.push_back(gen(*field, key, kind));
            else
                parts.push_back(copy(key));
            appendTrivia(parts, afterKey);
            const auto target = receiverName + "[" + keyName + "]";
            parts.push_back(gen("\n" + target + " = " + target + " " + binary + " (", op, kind));
            parts.push_back(copy({op.end, rhs.end}));
            parts.push_back(gen(")\nend", op, kind));
        }
        if (rhs.end < statement.end)
            parts.push_back(copy({rhs.end, statement.end}));
        add(statement, kind, std::move(parts));
        node->var->visit(this);
        node->value->visit(this);
        return false;
    }

    bool visit(AstExprIfElse* node) override
    {
        constexpr const char* kind = "if-expression";
        std::vector<Piece> parts;
        AstExprIfElse* branch = node;
        size_t count = 0;
        for (;;)
        {
            const auto& concrete = cst<CstExprIfElse>(branch);
            const auto first = source.token(branch->location.begin, count ? "elseif" : "if").range;
            const auto then = source.token(concrete.thenPosition, "then").range;
            const auto otherwise = source.token(concrete.elsePosition, concrete.isElseIf ? "elseif" : "else").range;
            parts.push_back(gen(count ? ") } or ((" : "((", first, kind));
            parts.push_back(copy({first.end, then.begin}));
            parts.push_back(gen(") and { (", then, kind));
            parts.push_back(copy({then.end, otherwise.begin}));
            branch->condition->visit(this);
            branch->trueExpr->visit(this);
            ++count;
            if (concrete.isElseIf)
            {
                branch = branch->falseExpr->as<AstExprIfElse>();
                if (!branch)
                    throw std::runtime_error("Pinned elseif AST shape differs");
                continue;
            }
            parts.push_back(gen(") } or { (", otherwise, kind));
            parts.push_back(copy({otherwise.end, bytes(branch->falseExpr).end}));
            parts.push_back(gen(") }" + std::string(count, ')') + "[1]", otherwise, kind));
            branch->falseExpr->visit(this);
            break;
        }
        add(bytes(node), kind, std::move(parts));
        return false;
    }

    bool visit(AstStatWhile* node) override
    {
        node->condition->visit(this);
        loop(node->body, nullptr);
        return false;
    }

    bool visit(AstStatRepeat* node) override
    {
        loop(node->body, node->condition);
        node->condition->visit(this);
        return false;
    }

    bool visit(AstStatFor* node) override
    {
        if (node->var->annotation)
            annotation(node->var, cst<CstStatFor>(node).annotationColonPosition);
        node->from->visit(this);
        node->to->visit(this);
        if (node->step)
            node->step->visit(this);
        loop(node->body, nullptr);
        return false;
    }

    bool visit(AstStatForIn* node) override
    {
        const auto& concrete = cst<CstStatForIn>(node);
        for (size_t i = 0; i < node->vars.size; ++i)
            if (node->vars.data[i]->annotation)
                annotation(node->vars.data[i], concrete.varsAnnotationColonPositions.data[i]);
        if (node->values.size == 1)
        {
            auto value = node->values.data[0];
            if (value->is<AstExprTable>())
                reject(bytes(value), "Generalized table iteration requires an explicit Lua-compatible iterator");
            else
                require(bytes(value), "generic-for-iterator");
        }
        else
            require({bytes(node->values.data[0]).begin, bytes(node->values.data[node->values.size - 1]).end}, "generic-for-iterator");
        for (auto value : node->values)
            value->visit(this);
        loop(node->body, nullptr);
        return false;
    }

    bool visit(AstStatBreak* node) override
    {
        if (loops.empty())
            throw std::runtime_error("Break lacks a parsed loop");
        loops.back().breaks.push_back(node);
        return false;
    }

    bool visit(AstStatContinue* node) override
    {
        if (loops.empty())
            throw std::runtime_error("Continue lacks a parsed loop");
        loops.back().continues.push_back(node);
        return false;
    }

    bool visit(AstExprConstantNumber* node) override
    {
        const auto range = bytes(node);
        const auto text = source.slice(range);
        if (!std::isfinite(node->value) || node->parseResult == ConstantNumberParseResult::BinOverflow ||
            node->parseResult == ConstantNumberParseResult::HexOverflow)
        {
            reject(range, "Numeric literal exceeds the qualified finite Lua 5.1 number contract");
        }
        else if (text.find('_') != std::string_view::npos ||
            (text.size() >= 2 && text[0] == '0' && (text[1] == 'b' || text[1] == 'B' || text[1] == 'x' || text[1] == 'X')))
        {
            add(range, "number-literal", {gen(decimal(node->value), range, "number-literal")});
        }
        return false;
    }

    bool visit(AstExprConstantString* node) override
    {
        if (node->quoteStyle == AstExprConstantString::QuotedRaw)
        {
            const auto range = bytes(node);
            const auto text = source.slice(range);
            // Pinned Luau preserves lone CR bytes inside a long string,
            // whereas Lua 5.1 and LuaJIT normalize them as newlines
            // (including LFCR and the first line break). Reencode only
            // this nonportable spelling using the actual decoded value.
            for (size_t i = 0; i < text.size(); ++i)
                if (text[i] == '\r' && (i + 1 == text.size() || text[i + 1] != '\n'))
                {
                    add(range, "string-escape", {gen(quote({node->value.data, node->value.size}), range, "string-escape")});
                    break;
                }
            return false;
        }
        if (node->quoteStyle != AstExprConstantString::QuotedSimple && node->quoteStyle != AstExprConstantString::QuotedSingle)
            return false;
        const auto range = bytes(node);
        const auto text = source.slice(range);
        if (source.token(node->location.begin).type == Lexeme::InterpStringSimple)
            add(range, "interpolation", {gen(quote({node->value.data, node->value.size}), range, "interpolation")});
        else if (!portableQuotedEscapes(text))
            add(range, "string-escape", {gen(quote({node->value.data, node->value.size}), range, "string-escape")});
        return false;
    }

    bool visit(AstExprInterpString* node) override
    {
        constexpr const char* kind = "interpolation";
        const auto& concrete = cst<CstExprInterpString>(node);
        const auto range = bytes(node);
        if (node->strings.size != node->expressions.size + 1 || concrete.stringPositions.size != node->strings.size)
            throw std::runtime_error("Pinned interpolation AST/CST mismatch");
        if (node->expressions.size > 64)
        {
            reject(range, "Interpolation exceeds the qualified captured-expression bound");
            return false;
        }
        std::vector<Range> chunks;
        for (auto pos : concrete.stringPositions)
            chunks.push_back(source.token(pos).range);
        if (node->expressions.size == 0)
        {
            const auto text = node->strings.data[0];
            add(range, kind, {gen(quote({text.data, text.size}), chunks[0], kind)});
            return false;
        }
        const auto& tostring = helper("tostring", "tostring", range);
        std::vector<std::string> values, converted;
        std::vector<Piece> parts;
        std::string header = "(function(";
        for (size_t i = 0; i < node->expressions.size; ++i)
        {
            values.push_back(source.fresh("interpolation_value"));
            converted.push_back(source.fresh("interpolation_string"));
            if (i)
                header += ", ";
            header += values.back();
        }
        header += ")\n";
        parts.push_back(gen(std::move(header), chunks.front(), kind));
        for (size_t i = 0; i < values.size(); ++i)
            parts.push_back(gen("local " + converted[i] + " = " + tostring + "(" + values[i] + ")\n", bytes(node->expressions.data[i]), kind));
        parts.push_back(gen("return ", chunks.front(), kind));
        for (size_t i = 0; i < chunks.size(); ++i)
        {
            const auto text = node->strings.data[i];
            parts.push_back(gen(quote({text.data, text.size}), chunks[i], kind));
            if (i < values.size())
                parts.push_back(gen(" .. " + converted[i] + " .. ", bytes(node->expressions.data[i]), kind));
        }
        parts.push_back(gen("\nend)(", chunks.back(), kind));
        for (size_t i = 0; i < node->expressions.size; ++i)
        {
            if (i)
                parts.push_back(gen(", ", chunks[i], kind));
            parts.push_back(gen("(", chunks[i], kind));
            parts.push_back(copy({chunks[i].end, chunks[i + 1].begin}));
            parts.push_back(gen(")", chunks[i + 1], kind));
            node->expressions.data[i]->visit(this);
        }
        parts.push_back(gen(")", chunks.back(), kind));
        add(range, kind, std::move(parts));
        return false;
    }

    bool visit(AstExprBinary* node) override
    {
        if (node->op != AstExprBinary::FloorDiv)
            return true;
        auto lhs = literalNumber(node->left);
        auto rhs = literalNumber(node->right);
        const auto range = bytes(node);
        if (!lhs || !rhs || !std::isfinite(*lhs) || !std::isfinite(*rhs) || *rhs == 0 || !std::isfinite(*lhs / *rhs))
        {
            reject(range, "Floor division requires finite nonzero numeric operand proof before Lua lowering");
            return false;
        }
        const auto op = source.token(cst<CstExprOp>(node).opPosition, "//").range;
        const auto& floor = helper("floor", "math.floor", range);
        add(range, "floor-division", {gen(floor + "((", op, "floor-division"), copy({range.begin, op.begin}),
            gen(") / (", op, "floor-division"), copy({op.end, range.end}), gen("))", op, "floor-division")});
        node->left->visit(this);
        node->right->visit(this);
        return false;
    }

private:
    struct Loop
    {
        std::vector<AstStat*> breaks;
        std::vector<AstStat*> continues;
    };
    std::vector<Loop> loops;
    std::map<std::string, std::string> helpers;
    std::map<AstLocal*, std::string> hoistedLocals;

    void rename(AstLocal* local, Range occurrence)
    {
        auto found = hoistedLocals.find(local);
        if (found != hoistedLocals.end())
            add(occurrence, "continue-local", {gen(found->second, occurrence, "continue-local")});
    }

    const std::string& helper(const char* role, const char* value, Range anchor)
    {
        auto found = helpers.find(role);
        if (found != helpers.end())
            return found->second;
        auto name = source.fresh(role);
        auto it = helpers.emplace(role, std::move(name)).first;
        // Capturing before authored lexical bindings avoids shadowing.
        // The generated module prelude itself has no authored origin.
        prelude.push_back(gen("local " + it->second + " = " + value + "\n", anchor, "runtime-prelude", false));
        require(anchor, "standard-runtime-helper", value);
        return it->second;
    }

    static std::string quote(std::string_view value)
    {
        std::string result = "\"";
        for (unsigned char ch : value)
        {
            if (ch == '"' || ch == '\\')
            {
                result += '\\';
                result += static_cast<char>(ch);
            }
            else if (ch == '\n')
                result += "\\n";
            else if (ch == '\r')
                result += "\\r";
            else if (ch == '\t')
                result += "\\t";
            else if (ch >= 32 && ch <= 126)
                result += static_cast<char>(ch);
            else
            {
                result += '\\';
                result += static_cast<char>('0' + ch / 100);
                result += static_cast<char>('0' + (ch / 10) % 10);
                result += static_cast<char>('0' + ch % 10);
            }
        }
        result += '"';
        return result;
    }

    // The pinned Luau lexer accepts unknown escaped bytes (e.g. \q and
    // escaped braces), which stock LuaJIT rejects. Classify the spelling
    // only; the actual replacement value comes from the upstream AST's
    // already-decoded bytes. Preserve ordinary portable escape spelling
    // and don't misclassify a literal backslash followed by u/x/z/etc.
    static bool portableQuotedEscapes(std::string_view text)
    {
        for (size_t i = 1; i + 1 < text.size(); ++i)
        {
            if (text[i] != '\\')
                continue;
            const char escape = text[++i];
            if (escape >= '0' && escape <= '9')
                continue;
            switch (escape)
            {
            case 'a':
            case 'b':
            case 'f':
            case 'n':
            case 'r':
            case 't':
            case 'v':
            case '\\':
            case '"':
            case '\'':
            case '\n':
            case '\r':
                break;
            default:
                return false;
            }
        }
        return true;
    }

    static std::string decimal(double value)
    {
        std::ostringstream stream;
        stream.imbue(std::locale::classic());
        stream << std::setprecision(std::numeric_limits<double>::max_digits10) << value;
        return stream.str();
    }

    static std::optional<double> literalNumber(const AstExpr* expr)
    {
        if (const auto number = expr->as<AstExprConstantNumber>())
            return number->value;
        if (const auto group = expr->as<AstExprGroup>())
            return literalNumber(group->expr);
        if (const auto unary = expr->as<AstExprUnary>(); unary && unary->op == AstExprUnary::Minus)
            if (auto value = literalNumber(unary->expr))
                return -*value;
        return std::nullopt;
    }

    // A synthetic inner repeat permits continue on all stock Lua 5.1
    // targets. In a repeat/until, the original condition can see declarations
    // in its body, so hoist only the direct declarations used by that
    // condition. Unique names are selected by AST-local identity, not text.
    std::vector<Piece> prepareRepeat(AstStatBlock* body, AstExpr* condition)
    {
        struct Controls : AstVisitor
        {
            bool found = false;
            bool visit(AstStatContinue*) override { found = true; return false; }
            bool visit(AstStatWhile*) override { return false; }
            bool visit(AstStatRepeat*) override { return false; }
            bool visit(AstStatFor*) override { return false; }
            bool visit(AstStatForIn*) override { return false; }
            bool visit(AstExprFunction*) override { return false; }
            bool visit(AstType*) override { return false; }
        } controls;
        body->visit(&controls);
        if (!controls.found)
            return {};

        const auto bodyRange = bytes(body);
        struct LocalUse : AstVisitor
        {
            Source& source;
            Range body;
            std::set<AstLocal*> captured;
            LocalUse(Source& source, Range body) : source(source), body(body) {}
            bool visit(AstExprLocal* node) override
            {
                if (contains(body, source.bytes(node->local->location)))
                    captured.insert(node->local);
                return false;
            }
            bool visit(AstType*) override { return false; }
            bool visit(AstTypePack*) override { return false; }
        } uses{source, bodyRange};
        condition->visit(&uses);

        std::vector<Piece> declarations;
        auto hoist = [&](AstLocal* local) {
            auto range = source.bytes(local->location);
            auto name = source.fresh("repeat_local");
            hoistedLocals.emplace(local, name);
            declarations.push_back(gen("local " + name + "\n", range, "continue-hoist"));
            uses.captured.erase(local);
        };
        for (auto stat : body->body)
        {
            if (const auto local = stat->as<AstStatLocal>())
            {
                bool needed = false;
                for (auto var : local->vars)
                    needed |= uses.captured.count(var) != 0;
                if (needed)
                    for (auto var : local->vars)
                        hoist(var);
            }
            else if (const auto func = stat->as<AstStatLocalFunction>(); func && uses.captured.count(func->name))
                hoist(func->name);
        }
        if (!uses.captured.empty())
            reject(bytes(condition), "Repeat-continue until condition has an unsupported non-top-level local binding");
        return declarations;
    }

    void loop(AstStatBlock* body, AstExpr* repeatCondition)
    {
        // Prepare before traversing declarations/usages, including captures
        // from nested functions. The compiler independently verifies that
        // each until-visible declaration is initialized on continue paths.
        auto declarations = repeatCondition ? prepareRepeat(body, repeatCondition) : std::vector<Piece>{};
        loops.emplace_back();
        body->visit(this);
        auto controls = std::move(loops.back());
        loops.pop_back();
        if (controls.continues.empty())
            return;

        constexpr const char* kind = "continue";
        std::string flag;
        std::string prefix = "\n";
        if (!controls.breaks.empty())
        {
            flag = source.fresh("loop_break");
            prefix += "local " + flag + " = false\n";
        }
        std::string suffix = "\nuntil true\n";
        if (!flag.empty())
            suffix += "if " + flag + " then break end\n";

        for (auto control : controls.continues)
        {
            auto range = bytes(control);
            auto keyword = source.token(control->location.begin, "continue").range;
            std::vector<Piece> parts{gen("do break end", keyword, kind)};
            if (keyword.end < range.end)
                parts.push_back(copy({keyword.end, range.end}));
            add(range, kind, std::move(parts));
        }
        for (auto control : controls.breaks)
        {
            auto range = bytes(control);
            auto keyword = source.token(control->location.begin, "break").range;
            std::vector<Piece> parts{gen("do " + flag + " = true; break end", keyword, kind)};
            if (keyword.end < range.end)
                parts.push_back(copy({keyword.end, range.end}));
            add(range, kind, std::move(parts));
        }
        const auto anchor = bytes(controls.continues.front());
        auto bodyRange = bytes(body);
        std::vector<Piece> parts{gen(std::move(prefix), anchor, kind)};
        parts.insert(parts.end(), declarations.begin(), declarations.end());
        parts.push_back(gen("repeat\n", anchor, kind));
        parts.push_back(copy(bodyRange));
        parts.push_back(gen(std::move(suffix), anchor, kind));
        add(bodyRange, kind, std::move(parts));
    }
};

// Compose recipes using their original AST intervals; all output source
// fragments refer directly to original bytes. Mixed/nested lowering never
// guesses a mapping by matching strings in generated Lua.
class Composer
{
public:
    Composer(Source& source, std::vector<Operation>& operations) : source(source), operations(operations)
    {
        std::vector<size_t> order;
        order.reserve(operations.size());
        for (size_t i = 0; i < operations.size(); ++i)
            order.push_back(i);
        std::sort(order.begin(), order.end(), [&](size_t a, size_t b) {
            auto lhs = operations[a].range, rhs = operations[b].range;
            return lhs.begin != rhs.begin ? lhs.begin < rhs.begin : lhs.end > rhs.end;
        });
        std::vector<size_t> stack;
        for (size_t i : order)
        {
            auto range = operations[i].range;
            while (!stack.empty() && operations[stack.back()].range.end <= range.begin)
                stack.pop_back();
            if (!stack.empty())
            {
                auto parent = operations[stack.back()].range;
                if (!contains(parent, range) || (parent.begin == range.begin && parent.end == range.end))
                    throw std::runtime_error("Overlapping or identical authored lowering operations");
                operations[stack.back()].children.push_back(i);
            }
            else
                roots.push_back(i);
            stack.push_back(i);
        }
    }

    Json run(const std::vector<Piece>& prelude)
    {
        Json result = Json::array();
        if (!prelude.empty())
            result.push_back({{"kind", "runtime-prelude"}, {"range", {0, 0}}, {"span", source.span({0, 0})}, {"segments", pieces(prelude)}});
        for (auto root : roots)
        {
            const auto& op = operations[root];
            std::vector<Piece> segments;
            render(root, segments);
            result.push_back({{"kind", op.kind}, {"range", rangeJson(op.range)}, {"span", source.span(op.range)}, {"segments", pieces(segments)}});
        }
        return result;
    }

private:
    Source& source;
    std::vector<Operation>& operations;
    std::vector<size_t> roots;

    Json pieces(const std::vector<Piece>& values) const
    {
        Json result = Json::array();
        for (const auto& part : values)
        {
            if (part.copy)
            {
                if (part.range.begin < part.range.end)
                    result.push_back({{"copy", rangeJson(part.range)}, {"span", source.span(part.range)}});
            }
            else if (!part.generated.empty())
                result.push_back({{"text", part.generated}, {"kind", part.kind},
                    {"anchor", part.anchored ? rangeJson(part.range) : Json(nullptr)},
                    {"span", part.anchored ? source.span(part.range) : Json(nullptr)}});
        }
        return result;
    }

    void render(size_t index, std::vector<Piece>& output)
    {
        const auto& op = operations[index];
        std::set<size_t> consumed;
        for (const auto& piece : op.parts)
        {
            if (!piece.copy)
            {
                output.push_back(piece);
                continue;
            }
            if (!contains(op.range, piece.range))
                throw std::runtime_error("Recipe copies outside its authored interval");
            size_t cursor = piece.range.begin;
            for (auto child : op.children)
            {
                auto childRange = operations[child].range;
                if (!overlaps(piece.range, childRange))
                    continue;
                // Compound assignment duplicates a simple identifier. A
                // renamed hoisted identifier may appear in both copies;
                // other nested recipes are never duplicated.
                const bool repeated = !consumed.insert(child).second;
                const auto& nested = operations[child];
                const bool identifierRename = nested.kind == "continue-local" && nested.parts.size() == 1 && !nested.parts.front().copy;
                const bool repeatedFusionLiteral = op.kind == "vector-fusion" &&
                    (nested.kind == "number-literal" || nested.kind == "string-escape") && nested.parts.size() == 1 && !nested.parts.front().copy;
                if (!contains(piece.range, childRange) || (repeated && !identifierRename && !repeatedFusionLiteral))
                    throw std::runtime_error("Recipe splits or duplicates nested lowering");
                if (cursor < childRange.begin)
                    output.push_back(copy({cursor, childRange.begin}));
                render(child, output);
                cursor = childRange.end;
            }
            if (cursor < piece.range.end)
                output.push_back(copy({cursor, piece.range.end}));
        }
        if (consumed.size() != op.children.size())
            throw std::runtime_error("Nested authored lowering was lost by its parent recipe");
    }
};

#include "luacats_annotations.hpp"
#include "vector_fusion_operations.hpp"

Json extract(const std::string& text, bool annotations = false, const Json& fusionFacts = nullptr)
{
    if (text.size() > maxSourceBytes)
        throw std::runtime_error("Source exceeds the bounded extraction size");
    if (auto where = tua_source_text::rawZero(text))
        return {{"version", 1}, {"status", "syntax-rejected"},
            {"diagnostics", Json::array({{{"origin", "syntax"}, {"message", tua_source_text::rawZeroMessage},
                {"span", {{"start", {where->begin.line, where->begin.column}},
                    {"end", {where->end.line, where->end.column}}}}}})},
            {"requirements", Json::array()}, {"operations", Json::array()}};
    Allocator allocator;
    AstNameTable names(allocator);
    ParseOptions options;
    options.captureComments = true;
    options.storeCstData = true;
    auto parsed = Parser::parse(text.data(), text.size(), names, allocator, options);
    Json response{{"version", 1}, {"status", "checked"}, {"diagnostics", Json::array()},
        {"requirements", Json::array()}, {"operations", Json::array()}};
    if (!parsed.errors.empty())
    {
        response["status"] = "syntax-rejected";
        for (const auto& error : parsed.errors)
        {
            auto loc = error.getLocation();
            response["diagnostics"].push_back({{"origin", "syntax"}, {"message", error.getMessage()},
                {"span", {{"start", {loc.begin.line, loc.begin.column}}, {"end", {loc.end.line, loc.end.column}}}}});
        }
        return response;
    }
    Source authored{text, names};
    try
    {
        // Syntax alone does not establish continue/break/vararg legality.
        // The pinned upstream compiler produces bytecode, never executes it.
        BytecodeBuilder bytecode;
        compileOrThrow(bytecode, parsed, names);
    }
    catch (const CompileError& error)
    {
        auto loc = error.getLocation();
        response["status"] = "compiler-rejected";
        response["diagnostics"].push_back({{"origin", "compiler"}, {"message", error.what()},
            {"range", rangeJson(authored.bytes(loc))}, {"span", authored.span(authored.bytes(loc))}});
        return response;
    }
    Planner planner{authored, parsed};
    parsed.root->visit(&planner);
    if (!planner.diagnostics.empty())
    {
        response["status"] = "target-rejected";
        response["diagnostics"] = std::move(planner.diagnostics);
        return response;
    }
    tua_vector_operations::adopt(authored, planner.operations, planner.prelude, fusionFacts);
    Composer compose{authored, planner.operations};
    response["operations"] = compose.run(planner.prelude);
    response["requirements"] = std::move(planner.requirements);
    if (annotations)
    {
        LuaCatsAnnotations collector{authored};
        parsed.root->visit(&collector);
        response["annotations"] = std::move(collector.operations);
    }
    return response;
}
} // namespace

nlohmann::json tua_luau_lowering::planOperations(const std::string& source)
{
    try
    {
        return extract(source);
    }
    catch (const std::exception& error)
    {
        return Json{{"version", 1}, {"status", "extractor-error"}, {"diagnostics", Json::array()},
            {"message", error.what()}, {"requirements", Json::array()}, {"operations", Json::array()}};
    }
}

#ifdef TUA_LUAU_OPERATIONS_LIBRARY
// Matches the adapter's owned-string ABI. The caller uses
// tua_luau_spike_free (delete[]) and never sees a C++ object or AST pointer.
extern "C" char* tua_luau_lowering_plan_with_fusions(const char* input, size_t length,
    const char* facts, size_t factsLength, bool annotations)
{
    try
    {
        if (!input || !facts || length > maxSourceBytes || factsLength > maxPlanBytes)
            return nullptr;
        const auto parsed = Json::parse(facts, facts+factsLength);
        Json response;
        try { response = extract(std::string(input,length), annotations, parsed); }
        catch (const std::exception& error)
        {
            response = {{"version",1},{"status","extractor-error"},{"diagnostics",Json::array()},
                {"message",error.what()},{"requirements",Json::array()},{"operations",Json::array()}};
        }
        const auto bytes = response.dump();
        if (bytes.size() > maxPlanBytes) return nullptr;
        auto output = std::make_unique<char[]>(bytes.size()+1);
        std::memcpy(output.get(),bytes.c_str(),bytes.size()+1);
        return output.release();
    }
    catch (...) { return nullptr; }
}
extern "C" char* tua_luau_lowering_plan(const char* input, size_t length)
{
    try
    {
        if (!input || length > maxSourceBytes)
            return nullptr;
        const auto bytes = tua_luau_lowering::planOperations(std::string(input, length)).dump();
        if (bytes.size() > maxPlanBytes)
            return nullptr;
        auto output = std::make_unique<char[]>(bytes.size() + 1);
        std::memcpy(output.get(), bytes.c_str(), bytes.size() + 1);
        return output.release();
    }
    catch (...)
    {
        return nullptr;
    }
}
extern "C" char* tua_luau_lowering_plan_luacats(const char* input, size_t length)
{
    try
    {
        if (!input || length > maxSourceBytes)
            return nullptr;
        const auto bytes = extract(std::string(input, length), true).dump();
        if (bytes.size() > maxPlanBytes)
            return nullptr;
        auto output = std::make_unique<char[]>(bytes.size() + 1);
        std::memcpy(output.get(), bytes.c_str(), bytes.size() + 1);
        return output.release();
    }
    catch (...)
    {
        return nullptr;
    }
}

#else
int main()
{
    std::ostringstream input;
    input << std::cin.rdbuf();
    std::cout << tua_luau_lowering::planOperations(input.str()).dump() << '\n';
}
#endif
