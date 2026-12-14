#pragma once

#include <Luau/Ast.h>
#include <Luau/Cancellation.h>
#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace tua_optional_lints
{
// Track writes to exact upstream lexical bindings. Across branches and
// captures the visitor discards pending facts without joining flow states.
template<typename AddFinding>
struct LocalWrites : Luau::AstVisitor
{
    enum class Kind
    {
        Initial,
        Parameter,
        Assignment,
    };

    struct Write
    {
        Luau::Location location;
        Kind kind;
        size_t epoch;
    };

    struct Binding
    {
        std::optional<Write> pending;
        size_t region;
        bool captured = false;
        const Luau::AstStat* lastAssignment = nullptr;
    };

    Luau::FrontendCancellationToken& cancellation;
    AddFinding add;
    std::map<const Luau::AstLocal*, Binding> bindings;
    std::vector<std::vector<const Luau::AstLocal*>> scopes;
    std::vector<size_t> functionEpochs{0};
    size_t region = 0;

    LocalWrites(Luau::FrontendCancellationToken& cancellation, AddFinding add)
        : cancellation(cancellation), add(add)
    {
    }

    bool visit(Luau::AstNode*) override { return !cancellation.requested(); }
    bool visit(Luau::AstType*) override { return false; }
    bool visit(Luau::AstStatTypeFunction*) override { return false; }

    void bind(const Luau::AstLocal* local, std::optional<Kind> kind = std::nullopt)
    {
        if (local->name.value[0] == '_')
            return;
        std::optional<Write> pending;
        if (kind)
            pending = Write{local->location, *kind, functionEpochs.back()};
        scopes.back().push_back(local);
        bindings.emplace(local, Binding{pending, region});
    }

    void finishBlock()
    {
        for (const auto local : scopes.back())
        {
            const auto binding = bindings.find(local);
            const auto& previous = binding->second.pending;
            if (previous && previous->kind == Kind::Assignment && previous->epoch == functionEpochs.back())
                add(previous->location, "TuaUnusedAssignment",
                    "value assigned to local `" + std::string(local->name.value) + "` is never read");
            bindings.erase(binding);
        }
        scopes.pop_back();
    }

    void statements(Luau::AstStatBlock* block)
    {
        for (const auto statement : block->body)
        {
            if (cancellation.requested())
                break;
            statement->visit(this);
        }
    }

    bool visit(Luau::AstStatBlock* block) override
    {
        scopes.emplace_back();
        statements(block);
        finishBlock();
        return false;
    }

    bool visit(Luau::AstExprLocal* value) override
    {
        if (const auto binding = bindings.find(value->local); binding != bindings.end())
        {
            binding->second.captured |= value->upvalue;
            binding->second.pending.reset();
        }
        return !cancellation.requested();
    }

    void write(Luau::AstExprLocal* target, const Luau::AstStat* statement)
    {
        const auto found = bindings.find(target->local);
        if (found == bindings.end())
            return;

        auto& binding = found->second;
        auto previous = std::exchange(binding.pending, std::nullopt);
        binding.captured |= target->upvalue;
        // A repeated target in one assignment has no unique final source.
        const bool repeated = std::exchange(binding.lastAssignment, statement) == statement;
        if (binding.captured || binding.region != region || repeated)
            return;
        if (previous && previous->epoch == functionEpochs.back())
        {
            const std::string name = target->local->name.value;
            std::string message;
            switch (previous->kind)
            {
            case Kind::Initial:
                message = "initial value assigned to local `" + name + "` is overwritten before it is read";
                break;
            case Kind::Parameter:
                message = "parameter `" + name + "` is overwritten before its value is read";
                break;
            case Kind::Assignment:
                message = "value assigned to local `" + name + "` is overwritten before it is read";
                break;
            }
            add(previous->location, "TuaUnusedAssignment", std::move(message));
        }
        binding.pending = Write{target->location, Kind::Assignment, functionEpochs.back()};
    }

    bool visit(Luau::AstStatLocal* statement) override
    {
        for (const auto value : statement->values)
            value->visit(this);

        bool producesPack = false;
        bool require = false;
        if (statement->values.size)
        {
            const auto last = statement->values.data[statement->values.size - 1];
            const auto call = last->as<Luau::AstExprCall>();
            producesPack = call || last->is<Luau::AstExprVarargs>();
            if (call && statement->values.size == 1 && statement->vars.size == 1)
                if (const auto global = call->func->as<Luau::AstExprGlobal>())
                    require = global->name == "require";
        }
        for (size_t index = 0; index < statement->vars.size; ++index)
            bind(statement->vars.data[index],
                !require && (index < statement->values.size || producesPack) ? std::optional{Kind::Initial} : std::nullopt);
        return false;
    }

    bool visit(Luau::AstStatAssign* statement) override
    {
        for (const auto value : statement->values)
            value->visit(this);
        for (const auto target : statement->vars)
            if (!target->is<Luau::AstExprLocal>())
                target->visit(this);
        for (const auto target : statement->vars)
            if (const auto local = target->as<Luau::AstExprLocal>())
                write(local, statement);
        return false;
    }

    bool visit(Luau::AstStatCompoundAssign* statement) override
    {
        statement->var->visit(this);
        statement->value->visit(this);
        if (const auto local = statement->var->as<Luau::AstExprLocal>())
            write(local, statement);
        return false;
    }

    bool visit(Luau::AstStatLocalFunction* statement) override
    {
        bind(statement->name);
        return !cancellation.requested();
    }

    bool visit(Luau::AstStatFunction* statement) override
    {
        statement->func->visit(this);
        if (const auto local = statement->name->as<Luau::AstExprLocal>())
            write(local, statement);
        else
            statement->name->visit(this);
        return false;
    }

    bool visit(Luau::AstExprFunction* function) override
    {
        functionEpochs.push_back(0);
        scopes.emplace_back();
        if (function->self)
            bind(function->self);
        for (const auto arg : function->args)
            bind(arg, Kind::Parameter);
        statements(function->body);
        finishBlock();
        functionEpochs.pop_back();
        return false;
    }

    bool visit(Luau::AstStatIf* branch) override
    {
        branch->condition->visit(this);
        ++region;
        branch->thenbody->visit(this);
        if (branch->elsebody)
            branch->elsebody->visit(this);
        --region;
        return false;
    }

    bool visit(Luau::AstStatWhile* loop) override
    {
        ++region;
        loop->condition->visit(this);
        loop->body->visit(this);
        --region;
        return false;
    }

    bool visit(Luau::AstStatRepeat* loop) override
    {
        ++region;
        scopes.emplace_back();
        statements(loop->body);
        loop->condition->visit(this);
        finishBlock();
        --region;
        return false;
    }

    bool visit(Luau::AstStatFor* loop) override
    {
        loop->from->visit(this);
        loop->to->visit(this);
        if (loop->step)
            loop->step->visit(this);

        ++region;
        scopes.emplace_back();
        bind(loop->var);
        statements(loop->body);
        finishBlock();
        --region;
        return false;
    }

    bool visit(Luau::AstStatForIn* loop) override
    {
        for (const auto expression : loop->values)
            expression->visit(this);

        ++region;
        scopes.emplace_back();
        for (const auto local : loop->vars)
            bind(local);
        statements(loop->body);
        finishBlock();
        --region;
        return false;
    }

    bool visit(Luau::AstStatBreak*) override
    {
        ++functionEpochs.back();
        return false;
    }

    bool visit(Luau::AstStatContinue*) override
    {
        ++functionEpochs.back();
        return false;
    }
};
} // namespace tua_optional_lints
