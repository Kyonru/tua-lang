#pragma once

#include <Luau/Ast.h>
#include <Luau/Module.h>
#include <Luau/Type.h>

#include "stock_string_lints.hpp"

namespace tua_runtime_type
{
using namespace Luau;

inline bool mayInvoke(const AstExprCall& call)
{
    if (const auto global = call.func->as<AstExprGlobal>())
        return global->name == "type";
    if (const auto member = call.func->as<AstExprIndexName>())
        return call.self && (member->index == "type" || member->index == "typeOf");
    return false;
}

struct Finding
{
    Location location;
    std::string name;
    bool loveObject;
};

inline bool isLoveObject(TypeId type, const ExternType* object, unsigned depth = 0)
{
    if (!object || depth >= 64)
        return false;
    if (const auto external = get<ExternType>(follow(type)))
        return isSubclass(external, object);
    if (const auto options = get<UnionType>(follow(type)))
        return !options->options.empty() && std::all_of(options->options.begin(), options->options.end(),
            [&](TypeId option) { return isLoveObject(option, object, depth + 1); });
    return false;
}

inline std::vector<Finding> capture(const SourceModule& source, const Module& module, const ExternType* object)
{
    struct Visitor final : AstVisitor
    {
        const Module& module;
        const ExternType* object;
        std::vector<Finding> findings;

        Visitor(const Module& module, const ExternType* object) : module(module), object(object) {}

        bool visit(AstType*) override { return false; }
        bool visit(AstTypePack*) override { return false; }

        bool loveMethod(const AstExprCall& call, const char* name) const
        {
            if (!call.self || !object)
                return false;
            const auto member = call.func->as<AstExprIndexName>();
            if (!member || member->index != name)
                return false;
            const auto type = module.astTypes.find(member->expr);
            return type && isLoveObject(*type, object);
        }

        void comparison(const AstExpr* left, const AstExpr* right)
        {
            const auto call = tua_stock_string::unwrap(left)->as<AstExprCall>();
            if (!call)
                return;
            const auto global = call->func->as<AstExprGlobal>();
            const bool stock = global && global->name == "type";
            if (stock || loveMethod(*call, "type"))
                if (auto literal = tua_stock_string::literal(right))
                    findings.push_back({literal->location, std::move(literal->bytes), !stock});
        }

        bool visit(AstExprBinary* node) override
        {
            if (node->op == AstExprBinary::CompareEq || node->op == AstExprBinary::CompareNe)
            {
                comparison(node->left, node->right);
                comparison(node->right, node->left);
            }
            return true;
        }

        bool visit(AstExprCall* node) override
        {
            if (node->args.size && loveMethod(*node, "typeOf"))
                if (auto literal = tua_stock_string::literal(node->args.data[0]))
                    findings.push_back({literal->location, std::move(literal->bytes), true});
            return true;
        }
    } visitor(module, object);
    source.root->visit(&visitor);
    return std::move(visitor.findings);
}
} // namespace tua_runtime_type
