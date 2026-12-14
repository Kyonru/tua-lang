#pragma once

#include "authored_expression.hpp"
#include "editor_references.hpp"

namespace tua_editor
{
// The require scan retains only names for candidate selection. The checked
// module's return type determines whether a name is actually importable.
struct ValueExportCandidates
{
    std::set<std::string> names;
    bool incomplete = false;

    void add(std::string name)
    {
        if (name.size() > 1024 || !validRenameIdentifier(name))
            return;
        names.insert(std::move(name));
        if (names.size() > 256)
        {
            names.erase(std::prev(names.end()));
            incomplete = true;
        }
    }

    void addFields(const AstExpr* expression)
    {
        if (const auto table = tua_source::ungroup(expression)->as<AstExprTable>())
            for (const auto& item : table->items)
                if (const auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr)
                    add({key->value.data, key->value.size});
    }
};

inline ValueExportCandidates valueExportCandidates(const AstStatBlock& root)
{
    ValueExportCandidates result;
    const auto returned = root.body.size ? root.body.data[root.body.size - 1]->as<AstStatReturn>() : nullptr;
    if (!returned || returned->list.size != 1)
        return result;
    const auto value = tua_source::ungroup(returned->list.data[0]);
    const auto local = value->as<AstExprLocal>();
    if (!local)
    {
        result.addFields(value);
        return result;
    }

    const auto isReturnedLocal = [&](const AstExpr* expression) {
        const auto receiver = tua_source::ungroup(expression)->as<AstExprLocal>();
        return receiver && receiver->local == local->local;
    };
    const auto addAssignment = [&](const AstExpr* target) {
        if (const auto field = target->as<AstExprIndexName>(); field && isReturnedLocal(field->expr))
            result.add(field->index.value);
        if (const auto field = target->as<AstExprIndexExpr>(); field && isReturnedLocal(field->expr))
            if (const auto key = field->index->as<AstExprConstantString>())
                result.add({key->value.data, key->value.size});
    };
    for (const auto statement : root.body)
    {
        if (const auto declaration = statement->as<AstStatLocal>())
        {
            for (size_t index = 0; index < std::min(declaration->vars.size, declaration->values.size); ++index)
                if (declaration->vars.data[index] == local->local)
                    result.addFields(declaration->values.data[index]);
        }
        else if (const auto function = statement->as<AstStatFunction>())
            addAssignment(function->name);
        else if (const auto assignment = statement->as<AstStatAssign>())
        {
            for (size_t index = 0; index < assignment->vars.size; ++index)
            {
                const auto target = assignment->vars.data[index];
                addAssignment(target);
                if (index < assignment->values.size && isReturnedLocal(target))
                    result.addFields(assignment->values.data[index]);
            }
        }
    }
    return result;
}
}
