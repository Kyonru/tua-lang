#pragma once

#include <Luau/Ast.h>
#include <Luau/Cancellation.h>
#include <Luau/DataFlowGraph.h>
#include <algorithm>
#include <set>
#include <string>
#include <vector>

namespace tua_local_reads
{
using namespace Luau;

struct Finding
{
    Location use;
    Location declaration;
    std::string name;
};

struct Findings
{
    std::vector<Finding> reads;
    bool limited = false;
};

struct UninitializedReads : AstVisitor
{
    static constexpr size_t maxFindings = 256;
    const DataFlowGraph& graph;
    FrontendCancellationToken& cancellation;
    std::set<const AstLocal*> pending;
    Findings findings;

    UninitializedReads(const DataFlowGraph& graph, FrontendCancellationToken& cancellation)
        : graph(graph), cancellation(cancellation)
    {
    }

    bool visit(AstNode*) override { return !findings.limited && !cancellation.requested(); }
    bool visit(AstType*) override { return false; }
    bool visit(AstStatTypeFunction*) override { return false; }

    bool visit(AstStatLocal* declaration) override
    {
        if (!visit(static_cast<AstNode*>(declaration)))
            return false;
        const size_t count = declaration->values.size;
        if (count)
        {
            const auto last = declaration->values.data[count - 1];
            if (last->is<AstExprCall>() || last->is<AstExprVarargs>())
                return true;
        }
        for (size_t i = count; i < declaration->vars.size; ++i)
        {
            const auto local = declaration->vars.data[i];
            if (local->name != "_")
                pending.insert(local);
        }
        return true;
    }

    bool visit(AstExprLocal* use) override
    {
        if (findings.limited || cancellation.requested() || use->upvalue || !pending.count(use->local))
            return false;
        const auto def = graph.getDefOptional(use);
        if (!def)
            return false;
        const DefId initial = graph.getDef(use->local);
        const auto phi = get<Phi>(*def);
        if (*def != initial && (!phi || std::find(phi->operands.begin(), phi->operands.end(), initial) == phi->operands.end()))
            return false;

        pending.erase(use->local);
        if (findings.reads.size() == maxFindings)
        {
            findings.limited = true;
            return false;
        }
        findings.reads.push_back({use->location, use->local->location, use->local->name.value});
        return false;
    }
};
} // namespace tua_local_reads
