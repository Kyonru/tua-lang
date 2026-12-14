#pragma once

// The stock BrineVector length lint uses actual checked nominal Vec2
// operand identity. Ordinary arrays, strings, user structural Vec2 aliases
// and erased expressions are never diagnosed by name or printed type.
#include "vector_fusion.hpp"
#include "editor_source_index.hpp"

namespace tua_vector_length
{
using namespace Luau;
using tua_assets::Json;
using tua_assets::span;

struct Site
{
    Location expression;
    Location operand;
    bool parenthesize;
};

inline std::vector<Site> capture(const SourceModule& source, const Module& module, TypeId nominal)
{
    if (std::none_of(module.astTypes.begin(), module.astTypes.end(), [&](const auto& entry) {
        return follow(entry.second) == follow(nominal);
    })) return {};
    struct Visitor final : AstVisitor
    {
        const Module& module;
        TypeId nominal;
        std::vector<Site> sites;
        size_t remaining = 131072;
        Visitor(const Module& module,TypeId nominal):module(module),nominal(nominal){}
        bool visit(AstNode*) override { if(!remaining)return false;--remaining;return true; }
        bool visit(AstType*) override { return false; }
        bool visit(AstTypePack*) override { return false; }
        bool visit(AstExprUnary* node) override
        {
            if(!visit(static_cast<AstNode*>(node)))return false;
            if(node->op==AstExprUnary::Len)
            {
                auto actual=module.astTypes.find(node->expr);
                if(!actual)actual=module.astTypes.find(tua_assets::staticExpression(node->expr));
                if(actual && follow(*actual)==follow(nominal))
                {
                    // Only prefix expressions may receive .length directly.
                    // Standard Luau if-expressions/unary/casts require grouping.
                    const auto operand=node->expr;
                    const bool prefix=operand->is<AstExprLocal>()||operand->is<AstExprGlobal>()
                        ||operand->is<AstExprIndexName>()||operand->is<AstExprIndexExpr>()
                        ||operand->is<AstExprCall>()||operand->is<AstExprGroup>();
                    sites.push_back({node->location,operand->location,!prefix});
                }
            }
            return true;
        }
    } visitor(module,nominal);
    source.root->visit(&visitor);
    return visitor.sites;
}

struct AuthoredFact
{
    Location projected;
    std::optional<Location> authored;
    std::string message;
    std::optional<std::string> replacement;
};

inline std::vector<AuthoredFact> describe(const SourceModule& source, const std::vector<Site>& sites,
    const tua_editor::IndexedEditorSource& view)
{
    std::vector<AuthoredFact> result;
    if(sites.empty())return result;
    std::vector<Location> comments;
    for(const auto& comment:source.commentLocations)comments.push_back(comment.location);
    std::sort(comments.begin(),comments.end(),[](Location a,Location b){return a.begin<b.begin;});
    for(const auto& site:sites)
    {
        const auto authored=view.exact(site.expression);
        const auto operand=view.exact(site.operand);
        const auto spelling=view.spelling(site.operand);
        const auto comment=std::lower_bound(comments.begin(),comments.end(),site.expression.begin,
            [](Location lhs,Position rhs){return lhs.end<=rhs;});
        const bool clean=comment==comments.end()||comment->begin>=site.expression.end;
        AuthoredFact fact{site.expression,authored,
            "`#` on a Vec2 is 0 when LuaJIT's JIT is off, because vectors are then plain tables; use `.length` instead",std::nullopt};
        if(authored && operand && clean && site.expression.begin.line==site.expression.end.line
            && !spelling.empty() && spelling.size()<=2048)
        {
            const auto text=std::string(spelling);
            auto replacement=site.parenthesize?"("+text+").length":text+".length";
            // Lua byte strings can be legal operands through a call; only
            // actual valid source text belongs in the owned JSON edit.
            try { (void)Json(replacement).dump(); }
            catch(const Json::type_error&){result.push_back(std::move(fact));continue;}
            fact.message="`#"+text+"` is 0 when LuaJIT's JIT is off, because vectors are then plain tables; use `"+replacement+"` instead";
            fact.replacement=std::move(replacement);
        }
        // Generated analysis-only syntax cannot publish a source warning.
        if(authored)result.push_back(std::move(fact));
    }
    return result;
}

inline Json action(const AuthoredFact& fact)
{
    if(!fact.authored || !fact.replacement)return nullptr;
    const auto location=span(*fact.authored);
    return {{"title","Use `"+*fact.replacement+"`"},{"category","vector-length"},
        {"diagnostic",{{"origin","lint"},{"code","TuaVectorLength"},{"span",location},{"message",fact.message}}},
        {"safeForFixAll",false},{"edits",Json::array({{{"span",location},{"newText",*fact.replacement}}})}};
}
} // namespace tua_vector_length
