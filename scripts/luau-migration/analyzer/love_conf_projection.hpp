#pragma once

// LÖVE calls love.conf with real default window/audio/modules tables.
// The ordinary write contract permits disabling the window with nil/false.
// This bounded source-aware projection supplies only host entry facts,
// letting the actual upstream checker validate all reads, writes and fields.
#include "../domains/projection.hpp"

namespace tua_love_conf
{
using namespace Luau;
using Json = nlohmann::json;
using Edits = std::map<size_t, std::string>;

struct Facts
{
    enum State { Initial, Nil, False, Unknown };
    State window = Initial;
    State audio = Initial;
    State modules = Initial;
    bool width = true;
    bool height = true;

    void invalidate()
    {
        window = audio = modules = Unknown;
        width = height = false;
    }

    void merge(const Facts& other)
    {
        if (window != other.window) window = Unknown;
        if (audio != other.audio) audio = Unknown;
        if (modules != other.modules) modules = Unknown;
        width &= other.width;
        height &= other.height;
    }
};

inline std::optional<std::string> key(AstExpr* expr, AstExpr*& receiver)
{
    if (auto name = expr->as<AstExprIndexName>())
    {
        receiver = name->expr;
        return name->index.value;
    }
    if (auto indexed = expr->as<AstExprIndexExpr>())
    {
        receiver = indexed->expr;
        if (auto literal = indexed->index->as<AstExprConstantString>())
            return std::string(literal->value.data, literal->value.size);
    }
    return std::nullopt;
}

inline bool hostConf(AstExpr* expr)
{
    AstExpr* base = nullptr;
    auto member = key(expr, base);
    if (member != "conf")
        return false;
    if (auto global = base->as<AstExprGlobal>())
        return global->name == "love";
    return false;
}

class Body final: public AstVisitor
{
public:
    Body(const std::string& source, AstLocal* parameter, Edits& edits):
        source(source), parameter(parameter), edits(edits) {}

    Facts facts;

    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }

    bool visit(AstStatBlock* block) override
    {
        AstStat* previous = nullptr;
        for (AstStat* statement : block->body)
        {
            statement->visit(this);
            // An analysis-only cast introduced at the start of an
            // assignment must not become an argument list continuing the
            // previous authored RHS. Luau accepts a separator after an
            // existing statement, not a standalone leading semicolon.
            const auto begin = tua_domain_spike::offset(source, statement->location.begin);
            if (previous && !previous->hasSemicolon)
                if (auto edit = edits.find(begin); edit != edits.end() && !edit->second.empty() && edit->second.front() == '(')
                    edits[tua_domain_spike::offset(source, previous->location.end)] += ';';
            previous = statement;
        }
        return false;
    }

    bool visit(AstExprIndexName* node) override
    {
        read(node);
        return true;
    }

    bool visit(AstExprIndexExpr* node) override
    {
        read(node);
        return true;
    }

    bool visit(AstStatAssign* node) override
    {
        for (auto value : node->values)
            value->visit(this);
        for (size_t i = 0; i < node->vars.size; ++i)
        {
            auto variable = node->vars.data[i];
            // The assignment target itself is not cast. Its receivers are
            // normal reads with the pre-assignment entry facts.
            visitLvalue(variable);
        }
        for (size_t i = 0; i < node->vars.size; ++i)
            write(node->vars.data[i], i < node->values.size ? node->values.data[i] : nullptr);
        return false;
    }

    bool visit(AstStatCompoundAssign* node) override
    {
        visitLvalue(node->var);
        node->value->visit(this);
        write(node->var, nullptr);
        return false;
    }

    bool visit(AstExprCall* node) override
    {
        node->func->visit(this);
        for (auto arg : node->args)
            arg->visit(this);
        // Match the legacy source-space invalidation contract. An arbitrary
        // call may change the config table or a nested alias.
        facts.invalidate();
        return false;
    }

    bool visit(AstExprFunction* node) override
    {
        const auto before = facts;
        facts.invalidate(); // captures run later, not at callback entry
        node->body->visit(this);
        facts = before;
        return false;
    }

    bool visit(AstStatIf* node) override
    {
        node->condition->visit(this);
        const auto before = facts;
        node->thenbody->visit(this);
        const auto thenFacts = facts;
        facts = before;
        if (node->elsebody)
            node->elsebody->visit(this);
        facts.merge(thenFacts);
        return false;
    }

    bool visit(AstStatWhile* node) override
    {
        // Loop-carried writes or calls can invalidate an entry assumption
        // before a later iteration, so leave the normal upstream union.
        facts.invalidate();
        node->condition->visit(this);
        node->body->visit(this);
        facts.invalidate();
        return false;
    }

    bool visit(AstStatRepeat* node) override
    {
        facts.invalidate();
        node->body->visit(this);
        node->condition->visit(this);
        facts.invalidate();
        return false;
    }

    bool visit(AstStatFor* node) override
    {
        node->from->visit(this);
        node->to->visit(this);
        if (node->step)
            node->step->visit(this);
        facts.invalidate();
        node->body->visit(this);
        facts.invalidate();
        return false;
    }

    bool visit(AstStatForIn* node) override
    {
        for (auto value : node->values)
            value->visit(this);
        facts.invalidate();
        node->body->visit(this);
        facts.invalidate();
        return false;
    }

private:
    const std::string& source;
    AstLocal* parameter;
    Edits& edits;


    bool root(AstExpr* expr) const
    {
        if (auto local = expr->as<AstExprLocal>())
            return local->local == parameter;
        return false;
    }

    std::optional<std::string> member(AstExpr* expr) const
    {
        AstExpr* base = nullptr;
        auto name = key(expr, base);
        if (name && root(base))
            return name;
        return std::nullopt;
    }

    void cast(AstExpr* expr, const char* type)
    {
        const auto begin = tua_domain_spike::offset(source, expr->location.begin);
        const auto end = tua_domain_spike::offset(source, expr->location.end);
        // Real authored receiver bytes are retained. Only the trusted type
        // boundary punctuation is generated analysis-only text.
        edits[begin] += "(";
        edits[end] += std::string(" :: ") + type + ")";
    }

    void read(AstExpr* expr)
    {
        if (auto name = member(expr))
        {
            Facts::State state = Facts::Unknown;
            const char* type = nullptr;
            if (*name == "window") { state = facts.window; type = "__TuaM1DomainLoveConfigWindow"; }
            if (*name == "audio") { state = facts.audio; type = "__TuaM1DomainLoveConfigAudio"; }
            if (*name == "modules") { state = facts.modules; type = "__TuaM1DomainLoveConfigModules"; }
            if (state == Facts::Initial) cast(expr, type);
            else if (state == Facts::Nil) cast(expr, "nil");
            else if (state == Facts::False) cast(expr, "false");
            return;
        }
        AstExpr* base = nullptr;
        auto name = key(expr, base);
        if (name && member(base) == "window" && facts.window == Facts::Initial &&
            ((*name == "width" && facts.width) || (*name == "height" && facts.height)))
            cast(expr, "number");
    }

    void visitLvalue(AstExpr* expr)
    {
        if (auto indexed = expr->as<AstExprIndexName>())
            indexed->expr->visit(this);
        else if (auto indexed = expr->as<AstExprIndexExpr>())
        {
            indexed->expr->visit(this);
            indexed->index->visit(this);
        }
    }

    static Facts::State assigned(AstExpr* value)
    {
        if (!value) return Facts::Unknown;
        if (value->is<AstExprConstantNil>())
            return Facts::Nil;
        if (auto flag = value->as<AstExprConstantBool>(); flag && !flag->value)
            return Facts::False;
        return Facts::Unknown;
    }

    void write(AstExpr* target, AstExpr* value)
    {
        if (root(target))
        {
            facts.invalidate();
            return;
        }
        if (auto name = member(target))
        {
            if (*name == "window") { facts.window = assigned(value); facts.width = facts.height = false; }
            if (*name == "audio") facts.audio = assigned(value);
            if (*name == "modules") facts.modules = assigned(value);
            return;
        }
        AstExpr* base = nullptr;
        auto name = key(target, base);
        if (name && member(base) == "window")
        {
            if (*name == "width") facts.width = value && value->is<AstExprConstantNumber>();
            if (*name == "height") facts.height = value && value->is<AstExprConstantNumber>();
        }
        // A computed key can change any config field.
        else if (base && root(base))
            facts.invalidate();
        else if (base && member(base) == "window" && !name)
            facts.width = facts.height = false;
    }
};

class Collector final: public AstVisitor
{
public:
    Collector(const std::string& source, Edits& edits): source(source), edits(edits) {}

    bool visit(AstStatFunction* node) override
    {
        if (hostConf(node->name))
        {
            callback(node->func);
            return false;
        }
        return true;
    }

    bool visit(AstStatAssign* node) override
    {
        for (size_t i = 0; i < node->vars.size && i < node->values.size; ++i)
            if (hostConf(node->vars.data[i]))
                if (auto function = node->values.data[i]->as<AstExprFunction>())
                    callback(function);
        return true;
    }

    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }

private:
    const std::string& source;
    Edits& edits;

    void callback(AstExprFunction* function)
    {
        if (function->args.size == 0 || function->self)
            return;
        auto parameter = function->args.data[0];
        if (parameter->annotation)
            return; // authored annotation remains authoritative
        const auto at = tua_domain_spike::offset(source, parameter->location.end);
        edits[at] += ": __TuaM1DomainLoveConfig";
        Body body{source, parameter, edits};
        function->body->visit(&body);
    }
};

// A direct authored replacement of the host global is not a lifecycle
// callback binding. Lexical local shadows were already excluded by AstLocal.
struct ReassignedLove final : AstVisitor
{
    bool found = false;
    void target(AstExpr* expr)
    {
        if (auto global = expr->as<AstExprGlobal>())
            found |= global->name == "love";
    }
    bool visit(AstStatAssign* node) override
    {
        for (auto var : node->vars) target(var);
        return true;
    }
    bool visit(AstStatCompoundAssign* node) override
    {
        target(node->var);
        return true;
    }
    bool visit(AstStatFunction* node) override
    {
        target(node->name);
        return true;
    }
    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }
};

inline Json collect(const std::string& source, AstStatBlock* root)
{
    ReassignedLove reassigned;
    root->visit(&reassigned);
    if (reassigned.found) return Json::array();
    Edits edits;
    Collector collector{source, edits};
    root->visit(&collector);
    Json result = Json::array();
    for (auto& [at, text] : edits)
    {
        if (at > source.size() || !tua_domain_spike::boundary(source, at))
            throw std::runtime_error("Invalid LÖVE config source anchor");
        result.push_back({{"at", at}, {"text", std::move(text)}});
    }
    return result;
}
} // namespace tua_love_conf
