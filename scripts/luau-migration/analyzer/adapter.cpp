// Shared native Luau boundary. Accepts only host-owned source snapshots and
// explicit resolver edges; it never discovers files or executes project code.
// M1 fixture mode remains available alongside the M2 revisioned boundary.
#include <Luau/Allocator.h>
#include <Luau/Ast.h>
#include <Luau/AstQuery.h>
#include <Luau/Autocomplete.h>
#include <Luau/BuiltinDefinitions.h>
#include <Luau/BytecodeBuilder.h>
#include <Luau/Cancellation.h>
#include <Luau/Compiler.h>
#include <Luau/Config.h>
#include <Luau/ConfigResolver.h>
#include <Luau/Frontend.h>
#include <Luau/ParseResult.h>
#include <Luau/Parser.h>
#include <Luau/ToString.h>
#include <Luau/TypeArena.h>
#ifdef TUA_LUAU_CHECKED_IMPORT_INTERFACE
#include <Luau/VisitType.h>
#endif

#include <nlohmann/json.hpp>

#include "ecs_magic.hpp"
#include "store_magic.hpp"
#include "love_magic.hpp"
#include "love_callback_order.hpp"
#include "host_environment.hpp"
#include "authored_expression.hpp"
#include "stock_require.hpp"
#include "runtime_globals.hpp"
#include "stock_numeric_strings.hpp"
#include "layout_options.hpp"
#include "stock_string_lints.hpp"
#include "table_operations_lints.hpp"
#include "optional_source_lints.hpp"
#include "uninitialized_locals.hpp"
#include "runtime_type_lint.hpp"
#include "game_magic.hpp"
#include "pool_magic.hpp"
#include "save_magic.hpp"
#include "state_machine_magic.hpp"
#include "behavior_magic.hpp"
#include "input_magic.hpp"
#include "audio_magic.hpp"
#include "sprite_magic.hpp"
#include "sprite_editor.hpp"
#include "game_inspectors.hpp"
#include "game_math.hpp"
#include "vector_fusion.hpp"
#include "vector_length.hpp"
#include "jit_guidance.hpp"
#include "document_annotations.hpp"
#include "pool_graph.hpp"
#include "pool_editor.hpp"
#include "ecs_graph.hpp"
#include "game_graph_index.hpp"
#include "asset_magic.hpp"
#include "asset_project.hpp"
#include "editor_intelligence.hpp"
#include "editor_value_imports.hpp"
#include "value_export_candidates.hpp"
#include "editor_type_usage.hpp"
#include "editor_references.hpp"
#include "editor_property_references.hpp"
#include "editor_document.hpp"
#include "audio_graph_index.hpp"
#include "editor_model_facts.hpp"
#include "luacats_emission.hpp"
#include "editor_semantic.hpp"
#include "editor_highlights.hpp"
#include "editor_call_hierarchy.hpp"
#include "editor_function_references.hpp"
#include "editor_implementation.hpp"
#include "structural_diagnostic_origins.hpp"
#include "editor_completion.hpp"
#include "editor_require_completion.hpp"
#include "editor_code_actions.hpp"
#include "love_conf_projection.hpp"
#include "test_discovery.hpp"
#include "session_delta.hpp"
#include "../domains/signal_index.hpp"
#include "../domains/signal_signature.hpp"
#include "../domains/signal_diagnostic.hpp"
#include "../domains/shader/shader_contract.hpp"
#include "i18n_magic.hpp"
#include "dialogue_editor.hpp"
#include "dialogue_playtest.hpp"
#include "readonly_library.hpp"
#include "source_text_gate.hpp"

#include <cstring>
#include <iostream>
#include <iterator>
#include <map>
#include <memory>
#include <set>
#include <mutex>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

LUAU_FASTFLAG(LuauSolverV2)
LUAU_FASTFLAG(LuauSubtypingMissingPropertiesAsNil)
LUAU_FASTFLAG(LuauUnifier2HandleMismatchedPacks)

using Json = nlohmann::json;
using namespace Luau;

namespace
{
constexpr size_t maxRequestBytes = 1024 * 1024;
constexpr size_t maxSources = 128;

void initializeSolver()
{
    static std::once_flag flags;
    std::call_once(flags, [] {
        FFlag::LuauSolverV2.value = true;
        // Standard optional read properties accept absent table members
        // as nil without permitting an unsafe write through that view.
        FFlag::LuauSubtypingMissingPropertiesAsNil.value = true;
        // Match the pinned upstream command's handling of fixed arguments
        // followed by a generic type pack.
        FFlag::LuauUnifier2HandleMismatchedPacks.value = true;
    });
}

bool productionRequest(const Json& request)
{
    return request.value("production", false);
}

Mode parseMode(const std::string& strictness)
{
    if (strictness == "strict")
        return Mode::Strict;
    if (strictness == "nonstrict")
        return Mode::Nonstrict;
    if (strictness == "nocheck")
        return Mode::NoCheck;
    throw std::runtime_error("Unknown Luau strictness");
}

Json span(const Location& location)
{
    return {{"start", {location.begin.line, location.begin.column}}, {"end", {location.end.line, location.end.column}}};
}

Json diagnostic(const std::string& module, const std::string& origin, const Location& location, const std::string& message)
{
    return {{"module", module}, {"origin", origin}, {"span", span(location)}, {"message", message}};
}

bool recoveredPropertyDiagnostic(Frontend& frontend, const TypeError& error)
{
    const auto property = get<UnknownProperty>(error);
    if (!property || property->key != kParseNameError)
        return false;
    const auto source = frontend.getSourceModule(error.moduleName);
    if (!source)
        return false;
    const auto ancestry = findAstAncestryOfPosition(*source, error.location.begin, true);
    return std::any_of(ancestry.begin(), ancestry.end(), [&](AstNode* node) {
        const auto index = node->as<AstExprIndexName>();
        // The parser already reports the incomplete member. Use its AST
        // recovery node so a real bracketed key still gets checked.
        return index && index->index == kParseNameError && index->location == error.location;
    });
}

bool recoveredSyntaxLint(const SourceModule& source, const LintWarning& lint)
{
    if (lint.code == LintWarning::Code_MultiLineStatement && lint.location.begin == lint.location.end)
        return std::any_of(source.parseErrors.begin(), source.parseErrors.end(), [&](const ParseError& error) {
            return error.getLocation() == lint.location;
        });

    if (lint.code != LintWarning::Code_FunctionUnused || lint.location.begin != lint.location.end)
        return false;

    const auto recovery = std::any_of(source.parseErrors.begin(), source.parseErrors.end(), [&](const ParseError& error) {
        return error.getLocation().begin == lint.location.begin;
    });
    if (!recovery)
        return false;

    const auto ancestry = findAstAncestryOfPosition(source, lint.location.begin, true);
    return std::any_of(ancestry.begin(), ancestry.end(), [&](AstNode* node) {
        if (auto local = node->as<AstStatLocalFunction>())
            return local->name->name == kParseNameError && local->name->location == lint.location;
        if (auto function = node->as<AstStatFunction>())
            if (auto name = function->name->as<AstExprGlobal>())
                return name->name == kParseNameError && name->location == lint.location;
        return false;
    });
}

Json parseConfigMetadata(const char* input, size_t length)
{
    if (!input || length > tua_luau_boundary::maxSourceBytes)
        throw std::runtime_error("Luau config input exceeds bound");
    Config config;
    // Parse with opposing defaults to identify exactly the settings this
    // layer changed, including an explicit false/default-valued rule.
    config.enabledLint.warningMask = 0;
    config.fatalLint.warningMask = 0;
    config.lintErrors = config.typeErrors = false;
    // A sentinel distinguishes absence of languageMode from an explicit
    // nonstrict setting without reimplementing upstream's JSON parser.
    config.mode = Mode::Definition;
    ConfigOptions options;
    options.aliasOptions = ConfigOptions::AliasOptions{"@owned-config", true};
    const auto error = Luau::parseConfig(std::string(input, length), config, options);
    Json aliases = Json::object();
    Json originalCases = Json::object();
    Json errors = Json::array();
    Json unsupported = Json::array();
    Json policy = Json::object();
    Json mode = nullptr;
    if (error)
        errors.push_back(*error);
    else
    {
        for (const auto& [key, alias] : config.aliases)
        {
            aliases[key] = alias.value;
            originalCases[key] = alias.originalCase;
        }
        switch (config.mode)
        {
        case Mode::Strict: mode = "strict"; break;
        case Mode::Nonstrict: mode = "nonstrict"; break;
        case Mode::NoCheck: mode = "nocheck"; break;
        case Mode::Definition: break;
        }
        Config opposite;
        opposite.enabledLint.warningMask = ~uint64_t(0);
        opposite.fatalLint.warningMask = ~uint64_t(0);
        opposite.lintErrors = opposite.typeErrors = true;
        if (auto secondError = Luau::parseConfig(std::string(input, length), opposite, options))
            throw std::runtime_error(*secondError);
        policy = {{"enabledSet", config.enabledLint.warningMask},
            {"enabledClear", ~opposite.enabledLint.warningMask},
            {"fatalSet", config.fatalLint.warningMask},
            {"fatalClear", ~opposite.fatalLint.warningMask},
            {"lintErrors", config.lintErrors == opposite.lintErrors ? Json(config.lintErrors) : Json(nullptr)},
            {"typeErrors", config.typeErrors == opposite.typeErrors ? Json(config.typeErrors) : Json(nullptr)},
            {"globals", config.globals}};

    }
    return {{"version", 2}, {"status", error ? "config-rejected" : "checked"},
        {"aliases", std::move(aliases)}, {"aliasOriginalCase", std::move(originalCases)}, {"mode", std::move(mode)},
        {"errors", std::move(errors)}, {"unsupportedSettings", std::move(unsupported)}, {"policy", std::move(policy)}};
}

struct LiteralRequire
{
    AstExprCall* call;
    AstExprConstantString* literal;
};

std::optional<LiteralRequire> literalRequire(AstExpr* expr)
{
    auto call = expr->as<AstExprCall>();
    auto global = call ? call->func->as<AstExprGlobal>() : nullptr;
    if (!global || call->self || global->name != "require" || call->args.size == 0)
        return std::nullopt;
    auto literal = call->args.data[0]->as<AstExprConstantString>();
    if (!literal)
        return std::nullopt;
    return LiteralRequire{call, literal};
}

std::string literalValue(const LiteralRequire& require)
{
    return {require.literal->value.data, require.literal->value.size};
}

bool validRequireLiteral(const std::string& value)
{
    if (value.empty() || value.size() > tua_luau_boundary::maxIdentifierBytes ||
        value.find('\0') != std::string::npos)
        return false;
    // The Rust resolver owns Unicode module IDs; decoded invalid byte paths
    // cannot be changed by JSON replacement or mapped to a different file.
    try
    {
        const auto encoded = Json(value).dump();
        (void)encoded;
        return true;
    }
    catch (const Json::type_error&)
    {
        return false;
    }
}

Json invalidRequireDiagnostic(const std::string& module, const LiteralRequire& require)
{
    const auto value = literalValue(require);
    auto result = diagnostic(module, "target", require.literal->location,
        value.empty() ? "Empty require literal" : "Invalid UTF-8 or oversized require literal");
    if (value.empty())
        result["code"] = "EmptyRequireLiteral";
    return result;
}

bool writesStaticRequire(AstExpr* variable)
{
    if (!variable)
        return false;
    if (const auto global = variable->as<AstExprGlobal>())
        return global->name == "require" || global->name == "_G";
    if (const auto member = variable->as<AstExprIndexName>())
        if (const auto root = member->expr->as<AstExprGlobal>())
            return root->name == "_G" && member->index == "require";
    if (const auto member = variable->as<AstExprIndexExpr>())
        if (const auto root = member->expr->as<AstExprGlobal>(); root && root->name == "_G")
        {
            const auto key = member->index->as<AstExprConstantString>();
            return !key || std::string_view(key->value.data, key->value.size) == "require";
        }
    return false;
}

struct RequireScanner : AstVisitor
{
    Json requires = Json::array();
    Json rawStringLiterals = Json::array();
    Json diagnostics = Json::array();
    size_t typeExpressionDepth = 0;
    bool requireWrite = false;
    bool assignmentValue = false;
    tua_editor::MemberUsageScan memberUsage;

    explicit RequireScanner(const std::string& source) : memberUsage(source) {}

    bool visit(AstExprIndexName* node) override
    {
        if (!typeExpressionDepth)
            memberUsage.noteMember(node, assignmentValue);
        return true;
    }

    void visitAssignmentValue(AstExpr* expression)
    {
        const bool previous = assignmentValue;
        assignmentValue = true;
        expression->visit(this);
        assignmentValue = previous;
    }

    bool visit(AstStatLocal* node) override
    {
        for (auto variable : node->vars)
            if (variable->annotation)
                variable->annotation->visit(this);
        for (auto value : node->values)
            visitAssignmentValue(value);
        return false;
    }

    bool visit(AstStatAssign* node) override
    {
        for (auto variable : node->vars)
        {
            if (!typeExpressionDepth)
                requireWrite |= writesStaticRequire(variable);
            variable->visit(this);
        }
        for (auto value : node->values)
            visitAssignmentValue(value);
        return false;
    }
    bool visit(AstStatFunction* node) override
    {
        if (!typeExpressionDepth)
            requireWrite |= writesStaticRequire(node->name);
        return true;
    }
    bool visit(AstStatCompoundAssign* node) override
    {
        if (!typeExpressionDepth)
            requireWrite |= writesStaticRequire(node->var);
        node->var->visit(this);
        visitAssignmentValue(node->value);
        return false;
    }

    bool visit(AstType*) override { return true; }

    bool visit(AstTypeTypeof* node) override
    {
        ++typeExpressionDepth;
        node->expr->visit(this);
        --typeExpressionDepth;
        return false;
    }

    bool visit(AstExprCall* node) override
    {
        if (!typeExpressionDepth)
            memberUsage.noteCall(node);
        if (!typeExpressionDepth)
            for (auto arg : node->args)
                if (auto literal = tua_assets::staticExpression(arg)->as<AstExprConstantString>(); literal && literal->quoteStyle == AstExprConstantString::QuoteStyle::QuotedRaw)
                {
                    std::string value(literal->value.data, literal->value.size);
                    // Non-UTF8 raw bytes are valid Lua data but cannot be GLSL
                    // source or JSON text. Never change their decoded value.
                    try
                    {
                        (void)Json(value).dump();
                        rawStringLiterals.push_back({{"literal", std::move(value)}, {"span", span(literal->location)}});
                    }
                    catch (const Json::type_error&) {}
                }
        if (auto require = literalRequire(node))
        {
            auto value = literalValue(*require);
            if (validRequireLiteral(value))
            {
                Json fact{{"literal", std::move(value)}, {"span", span(require->literal->location)}};
                if (typeExpressionDepth)
                    fact["typeOnly"] = true;
                requires.push_back(std::move(fact));
            }
            else
                diagnostics.push_back(invalidRequireDiagnostic("", *require));
        }
        return true;
    }
};

Json scanRequires(const char* input, size_t length)
{
    if (!input || length > tua_luau_boundary::maxSourceBytes)
        throw std::runtime_error("Require scan source exceeds bound");
    if (auto where = tua_source_text::rawZero({input, length}))
    {
        auto fact = diagnostic("", "syntax", *where, tua_source_text::rawZeroMessage);
        fact["code"] = "FatalParse";
        return {{"version", 2}, {"status", "syntax-rejected"}, {"diagnostics", Json::array({fact})},
            {"requires", Json::array()}, {"recoveredRequires", Json::array()},
            {"rawStringLiterals", Json::array()}, {"memberUses", Json::array()},
            {"symbols", Json::array()}, {"symbolsStatus", "unqualified"},
            {"symbolsMessage", "Source text is not admitted by the upstream parser boundary"}};
    }
    Allocator allocator;
    AstNameTable names(allocator);
    // Literal extraction is syntax-only; invalid sources provide no guessed
    // edges. The shared host retains syntax diagnostics and owns confinement.
    auto result = Parser::parse(input, length, names, allocator);
    Json diagnostics = Json::array();
    for (const auto& error : result.errors)
    {
        auto fact = diagnostic("", "syntax", error.getLocation(), error.getMessage());
        if (!result.root)
            fact["code"] = "FatalParse";
        diagnostics.push_back(std::move(fact));
    }
    // The pinned parser returns a null root after a fatal syntax error,
    // including its own resource-limit rejection. There is no recovered AST
    // to visit or to use as evidence for a require, symbol, or member.
    if (!result.root)
        return {{"version", 2}, {"status", "syntax-rejected"}, {"diagnostics", std::move(diagnostics)},
            {"requires", Json::array()}, {"recoveredRequires", Json::array()},
            {"rawStringLiterals", Json::array()}, {"memberUses", Json::array()},
            {"symbols", Json::array()}, {"symbolsStatus", "unqualified"},
            {"symbolsMessage", "Upstream parser did not return a recovered source tree"}};
    const std::string source(input, length);
    RequireScanner scanner(source);
    result.root->visit(&scanner);
    for (auto& item : scanner.diagnostics)
        diagnostics.push_back(std::move(item));
    auto recovered = result.errors.empty() ? Json::array() : std::move(scanner.requires);
    Json response = {{"version", 2}, {"status", result.errors.empty() ? "checked" : "syntax-rejected"},
        {"diagnostics", std::move(diagnostics)}, {"requires", result.errors.empty() ? std::move(scanner.requires) : Json::array()},
        {"recoveredRequires", std::move(recovered)}, {"rawStringLiterals", std::move(scanner.rawStringLiterals)},
        {"requireWrite",scanner.requireWrite},
        {"memberUses",std::move(scanner.memberUsage.uses)}, {"memberUsageLimited",scanner.memberUsage.limited}};
    if (result.errors.empty())
    {
        auto candidates = tua_editor::valueExportCandidates(*result.root);
        response["valueExportCandidates"] = std::move(candidates.names);
        response["valueExportCandidatesIncomplete"] = candidates.incomplete;
    }
    try
    {
        response["symbols"] = tua_editor::documentSymbols(result.root, source);
        response["symbolsStatus"] = "checked";
    }
    catch (const std::runtime_error& error)
    {
        response["symbols"] = Json::array();
        response["symbolsStatus"] = "unqualified";
        response["symbolsMessage"] = error.what();
    }
    return response;

}

Json runtimeCapabilityDiagnostic(const std::string& module, const Location& where, std::string message)
{
    auto fact = diagnostic(module, "target", where, std::move(message));
    fact["code"] = "RuntimeCapability";
    return fact;
}

bool isRuntimeCapabilityDiagnostic(const Json& fact)
{
    return fact.at("origin") == "target" && fact.value("code", std::string{}) == "RuntimeCapability";
}

struct DirectGlobalWrite
{
    std::string name;
    Location location;
    bool moduleScope;
};

struct PreferredModuleShadow
{
    std::string name;
    Location location;
    bool explicitImport;
};

struct Preflight : AstVisitor
{
    const std::string& module;
    Json& diagnostics;
    bool ecsRoot = false;
    bool signalsRoot = false;
    bool assetRoot = false;
    bool resourceRoot = false;
    const Json& environment;
    bool stockLuaSource;
    tua_runtime_globals::SourceFacts* runtimeGlobals;
    // Bounded, source-only provenance for stock library objects. This
    // tracks only identities relevant to target legality, never ordinary
    // language expression types, and uses upstream lexical AstLocal IDs.
    using LibraryRoots = std::set<std::string>;
    using LibraryAliases = std::map<const AstLocal*, LibraryRoots>;
    LibraryAliases libraryAliases;
    std::set<std::string> globalWrites;
    // Names given a value of their own; copying a name onto itself defines nothing.
    std::set<std::string> globalDefinitions;
    std::vector<DirectGlobalWrite> directGlobalWrites;
    std::set<std::string> preferredModules;
    const Json* replacements = nullptr;
    std::map<std::string, Location> replacementUses;
    std::map<const AstLocal*, bool> preferredBindings;
    std::vector<PreferredModuleShadow> preferredShadows;
    std::vector<tua_editor::AuthoredSelfAssignment> selfAssignments;
    size_t functionDepth = 0;
    bool checkLayoutSetters = false;
    std::vector<tua_layout::Finding> layoutFindings;
    std::vector<tua_stock_string::Call> stockStringCalls;
    bool runtimeTypeCalls = false;
    std::vector<Location> absentRuntimeAlternatives;
    std::vector<Location> stockNumericStrings;
    size_t typeExpressionDepth = 0;
    std::set<std::string> unavailable;
    std::map<std::string, std::set<std::string>> members;

    Preflight(const std::string& module, Json& diagnostics, const Json& environment, bool stockLua,
        tua_runtime_globals::SourceFacts* runtimeGlobals)
        : module(module)
        , diagnostics(diagnostics)
        , environment(environment)
        , stockLuaSource(!environment.is_null() && stockLua)
        , runtimeGlobals(runtimeGlobals)
    {
        if (!environment.is_null())
        {
            unavailable = environment.at("unavailableGlobals").get<std::set<std::string>>();
            members = environment.at("members").get<std::map<std::string, std::set<std::string>>>();
            preferredModules = environment.value("preferredGameModules", std::set<std::string>{});
            if (!stockLua && environment.contains("runtimeReplacements"))
                replacements = &environment.at("runtimeReplacements");
        }
    }

    bool visit(AstType*) override
    {
        // Visit types as well as runtime expressions, including typeof(...).
        return true;
    }

    bool visit(AstTypeTypeof* node) override
    {
        ++typeExpressionDepth;
        node->expr->visit(this);
        --typeExpressionDepth;
        return false;
    }

    bool visit(AstStatTypeFunction* node) override
    {
        diagnostics.push_back(diagnostic(module, "target", node->location, "User-defined type functions are not allowed in analysis"));
        return false;
    }

    // Lexical stock binding provenance is a hard target check independent
    // of strictness. Upstream ordinary type checking still owns expression
    // semantics; local shadows cannot be mistaken for host libraries.
    bool visit(AstExprGlobal* node) override
    {
        const std::string_view name = node->name.value;
        if (replacements && replacements->contains(node->name.value))
            replacementUses.try_emplace(node->name.value, node->location);
        if (runtimeGlobals && !typeExpressionDepth && name != kParseNameError && name != "require")
            runtimeGlobals->recordRead(*node);
        // Same lexical identities used by the trusted M1 domain extractor.
        // A local replacement of these globals cannot introduce a domain.
        ecsRoot |= name == "ECS";
        signalsRoot |= name == "signal";
        assetRoot |= tua_assets::potentialAssetRoot(name);
        resourceRoot |= name == "Assets";
        if (environment.is_null() ? (name == "buffer" || name == "vector" || name == "bit32" || name == "typeof")
            : unavailable.count(std::string(name)) != 0)
            diagnostics.push_back(runtimeCapabilityDiagnostic(module, node->location, "Unavailable runtime global: " + std::string(name)));
        return true;
    }

    void recordPreferredBinding(const AstLocal* local, AstExpr* initial = nullptr)
    {
        if (local->shadow || !local->name.value || !preferredModules.count(local->name.value))
            return;
        const auto call = initial ? unwrapGroup(initial)->as<AstExprCall>() : nullptr;
        const auto global = call && !call->self ? unwrapGroup(call->func)->as<AstExprGlobal>() : nullptr;
        preferredBindings.emplace(local, global && global->name == "require");
    }

    bool visit(AstExprLocal* node) override
    {
        if (const auto binding = preferredBindings.find(node->local); binding != preferredBindings.end())
        {
            preferredShadows.push_back({node->local->name.value, node->local->location, binding->second});
            preferredBindings.erase(binding);
        }
        return true;
    }

    static void mergeRoots(LibraryRoots& into, const LibraryRoots& from)
    {
        into.insert(from.begin(), from.end());
    }

    static void mergeAliases(LibraryAliases& into, const LibraryAliases& from)
    {
        for (const auto& [local, roots] : from)
            mergeRoots(into[local], roots);
    }

    LibraryRoots library(const AstExpr* receiver)
    {
        if (const auto global = receiver->as<AstExprGlobal>())
        {
            std::string name = global->name.value;
            if (members.count(name) || name == "_G")
                return {name};
        }
        if (const auto local = receiver->as<AstExprLocal>())
        {
            if (auto it = libraryAliases.find(local->local); it != libraryAliases.end())
                return it->second;
        }
        if (const auto group = receiver->as<AstExprGroup>())
            return library(group->expr);
        if (const auto cast = receiver->as<AstExprTypeAssertion>())
            return library(cast->expr);
        if (const auto branch = receiver->as<AstExprIfElse>())
        {
            auto roots = library(branch->trueExpr);
            mergeRoots(roots, library(branch->falseExpr));
            return roots;
        }
        if (const auto indexed = receiver->as<AstExprIndexName>())
            if (library(indexed->expr).count("_G") && members.count(indexed->index.value))
                return {indexed->index.value};
        if (const auto indexed = receiver->as<AstExprIndexExpr>())
            if (library(indexed->expr).count("_G"))
                if (const auto literal = indexed->index->as<AstExprConstantString>())
                {
                    std::string name(literal->value.data, literal->value.size);
                    if (members.count(name))
                        return {name};
                }
        return {};
    }

    bool visit(AstStatIf* node) override
    {
        if (environment.is_null())
            return true;
        node->condition->visit(this);
        const auto before = libraryAliases;
        node->thenbody->visit(this);
        auto combined = std::move(libraryAliases);
        libraryAliases = before;
        if (node->elsebody)
            node->elsebody->visit(this);
        mergeAliases(libraryAliases, combined);
        return false;
    }

    bool visit(AstStatWhile* node) override
    {
        if (environment.is_null())
            return true;
        node->condition->visit(this);
        const auto before = libraryAliases;
        node->body->visit(this);
        mergeAliases(libraryAliases, before);
        return false;
    }

    bool visit(AstStatRepeat* node) override
    {
        if (environment.is_null())
            return true;
        const auto before = libraryAliases;
        node->body->visit(this);
        node->condition->visit(this);
        mergeAliases(libraryAliases, before);
        return false;
    }

    bool visit(AstExprFunction* node) override
    {
        if (environment.is_null())
            return true;
        const auto before = libraryAliases;
        for (auto local : node->args)
        {
            recordPreferredBinding(local);
            if (local->annotation)
                local->annotation->visit(this);
        }
        if (node->self && node->self->annotation)
            node->self->annotation->visit(this);
        if (node->returnAnnotation)
            node->returnAnnotation->visit(this);
        if (node->varargAnnotation)
            node->varargAnnotation->visit(this);
        for (auto generic : node->generics)
            generic->visit(this);
        for (auto generic : node->genericPacks)
            generic->visit(this);
        ++functionDepth;
        node->body->visit(this);
        --functionDepth;
        // A closure may be called later or never; preserve the possible
        // captured identities without pretending it executed here.
        mergeAliases(libraryAliases, before);
        return false;
    }

    bool visit(AstStatLocal* node) override
    {
        if (environment.is_null())
            return true;
        // Lexical AstLocal identity, not the local's spelling. Initializers
        // are visited before installing the new aliases.
        for (auto value : node->values)
            value->visit(this);
        for (size_t i = 0; i < node->vars.size && i < node->values.size; ++i)
            if (auto roots = library(node->values.data[i]); !roots.empty())
                libraryAliases.emplace(node->vars.data[i], std::move(roots));
        for (size_t i = 0; i < node->vars.size; ++i)
        {
            const auto local = node->vars.data[i];
            recordPreferredBinding(local, i < node->values.size ? node->values.data[i] : nullptr);
            if (local->annotation)
                local->annotation->visit(this);
        }
        return false;
    }

    bool visit(AstStatLocalFunction* node) override
    {
        recordPreferredBinding(node->name);
        return true;
    }

    bool visit(AstStatFor* node) override
    {
        recordPreferredBinding(node->var);
        return true;
    }

    bool visit(AstStatForIn* node) override
    {
        for (auto local : node->vars)
            recordPreferredBinding(local);
        return true;
    }

    void defineGlobal(const std::string& name, const AstExpr* value)
    {
        const auto copied = value ? tua_assets::staticExpression(value)->as<AstExprGlobal>() : nullptr;
        if (!copied || copied->name != name.c_str())
            globalDefinitions.insert(name);
    }

    void markGlobalWrite(AstExpr* target, const AstExpr* value = nullptr)
    {
        if (typeExpressionDepth)
            return;
        if (auto global = target->as<AstExprGlobal>())
        {
            globalWrites.insert(global->name.value);
            defineGlobal(global->name.value, value);
            if (runtimeGlobals)
            {
                ++runtimeGlobals->writes[global->name.value];
                runtimeGlobals->unknownGlobalWrite |= global->name == "_G" || global->name == "require" || global->name == "package";
            }
            if (!environment.is_null() && global->location.begin < global->location.end && global->name != kParseNameError)
                directGlobalWrites.push_back({global->name.value, global->location, functionDepth == 0});
            return;
        }
        AstExpr* receiver = nullptr;
        std::optional<std::string> member;
        if (auto indexed = target->as<AstExprIndexName>())
        {
            receiver = indexed->expr;
            member = indexed->index.value;
        }
        else if (auto indexed = target->as<AstExprIndexExpr>())
        {
            receiver = indexed->expr;
            if (auto literal = indexed->index->as<AstExprConstantString>())
                member = std::string(literal->value.data, literal->value.size);
        }
        if (runtimeGlobals && receiver && writesToPackage(*target))
            runtimeGlobals->unknownGlobalWrite = true;
        if (receiver)
            for (const auto& root : library(receiver))
            {
                if (root == "_G")
                {
                    if (member)
                    {
                        globalWrites.insert(*member);
                        defineGlobal(*member, value);
                        if (runtimeGlobals)
                            ++runtimeGlobals->writes[*member];
                    }
                    else
                    {
                        globalWrites.insert(root);
                        if (runtimeGlobals)
                            runtimeGlobals->unknownGlobalWrite = true;
                    }
                }
                else if (member)
                    globalWrites.insert(root + "." + *member);
                else
                    globalWrites.insert(root);
            }
    }

    bool writesToPackage(const AstExpr& target)
    {
        const auto expression = tua_source::ungroup(&target);
        if (const auto member = expression->as<AstExprIndexName>())
            return writesToPackage(*member->expr);
        if (const auto member = expression->as<AstExprIndexExpr>())
            return writesToPackage(*member->expr);
        return library(expression).count("package");
    }

    bool visit(AstStatCompoundAssign* node) override
    {
        // A compound assignment reads its old value before writing.
        markGlobalWrite(node->var, node->var);
        return true;
    }

    void visitWriteTarget(AstExpr* target)
    {
        // Defining a new name or field is legal in stock Lua. A member
        // assignment still evaluates its receiver and any computed key.
        if (const auto member = target->as<AstExprIndexName>())
            member->expr->visit(this);
        else if (const auto indexed = target->as<AstExprIndexExpr>())
        {
            indexed->expr->visit(this);
            indexed->index->visit(this);
        }
        else if (!target->is<AstExprGlobal>() && !target->is<AstExprLocal>())
            target->visit(this);
    }

    bool visit(AstStatFunction* node) override
    {
        markGlobalWrite(node->name);
        if (environment.is_null())
            return true;
        visitWriteTarget(node->name);
        node->func->visit(this);
        return false;
    }

    bool visit(AstStatAssign* node) override
    {
        for (size_t i = 0; i < node->vars.size; ++i)
            markGlobalWrite(node->vars.data[i], i < node->values.size ? node->values.data[i] : nullptr);
        if (environment.is_null())
            return true;
        if (!typeExpressionDepth)
            for (size_t i = 0; i < std::min(node->vars.size, node->values.size); ++i)
            {
                const auto target = node->vars.data[i];
                if (tua_source::sameNamedSlot(target, tua_assets::staticExpression(node->values.data[i])))
                    if (auto name = tua_source::fieldPath(target))
                    {
                        const std::optional<Location> localStatement =
                            node->vars.size == 1 && node->values.size == 1 && target->is<AstExprLocal>()
                                ? std::optional<Location>(node->location) : std::nullopt;
                        selfAssignments.push_back({target->location, std::move(*name), localStatement});
                    }
            }
        std::vector<LibraryRoots> identities;
        for (auto value : node->values)
        {
            value->visit(this);
            identities.push_back(library(value));
        }
        for (auto variable : node->vars)
            visitWriteTarget(variable);
        for (size_t i = 0; i < node->vars.size; ++i)
        {
            if (const auto local = node->vars.data[i]->as<AstExprLocal>())
            {
                libraryAliases.erase(local->local);
                if (i < identities.size() && !identities[i].empty())
                    libraryAliases.emplace(local->local, std::move(identities[i]));
            }
        }
        return false;
    }

    void validateTableMember(AstExpr* receiver, std::string_view name, const Location& location, bool namedMember = false)
    {
        if (!environment.is_null())
        {
            for (const auto& root : library(receiver))
            {
                const bool missing = root == "_G" ? unavailable.count(std::string(name)) != 0
                    : !members.at(root).count(std::string(name));
                if (!missing)
                    continue;
                auto fact = runtimeCapabilityDiagnostic(module, location,
                    "Unavailable runtime member: " + root + "." + std::string(name));
                if (namedMember && root != "_G" && !name.empty())
                {
                    const auto& allowed = members.at(root);
                    const auto candidate = allowed.lower_bound(std::string(name));
                    if (candidate != allowed.end() && candidate->compare(0, name.size(), name) == 0)
                        fact["stockMemberPrefix"] = true;
                }
                diagnostics.push_back(std::move(fact));
            }
            return;
        }
        const auto global = receiver->as<AstExprGlobal>();
        if (!global || std::string_view(global->name.value) != "table")
            return;
        if (name == "freeze" || name == "isfrozen" || name == "clone" || name == "clear" || name == "create" || name == "find")
            diagnostics.push_back(runtimeCapabilityDiagnostic(module, location, "Unavailable runtime table member: " + std::string(name)));
    }

    bool visit(AstExprUnary* node) override
    {
        if (stockLuaSource && typeExpressionDepth == 0)
            tua_stock_numeric_strings::collect(*node, stockNumericStrings);
        return true;
    }

    bool visit(AstExprBinary* node) override
    {
        if (stockLuaSource && typeExpressionDepth == 0)
            tua_stock_numeric_strings::collect(*node, stockNumericStrings);
        // Lua library code commonly chooses the unpack spelling supported
        // by the host. In the stock 5.1 environment table.unpack is nil.
        // Analyze the real global unpack in this selection. An ordinary
        // table.unpack read or call retains the target diagnostic.
        if (node->op != AstExprBinary::Or || environment.is_null() || unavailable.count("unpack"))
            return true;
        const auto table = members.find("table");
        if (table == members.end() || table->second.count("unpack"))
            return true;
        const auto globalUnpack = [](AstExpr* expression) {
            const auto global = unwrapGroup(expression)->as<AstExprGlobal>();
            return global && std::string_view(global->name.value) == "unpack";
        };
        const bool leftIsUnpack = globalUnpack(node->left);
        if (!leftIsUnpack && !globalUnpack(node->right))
            return true;
        const auto optionalRead = unwrapGroup(leftIsUnpack ? node->right : node->left);
        AstExpr* receiver = nullptr;
        if (const auto indexed = optionalRead->as<AstExprIndexName>(); indexed && std::string_view(indexed->index.value) == "unpack")
            receiver = indexed->expr;
        if (const auto indexed = optionalRead->as<AstExprIndexExpr>())
            if (const auto key = indexed->index->as<AstExprConstantString>();
                key && std::string_view(key->value.data, key->value.size) == "unpack")
                receiver = indexed->expr;
        const auto global = receiver ? unwrapGroup(receiver)->as<AstExprGlobal>() : nullptr;
        if (!global || std::string_view(global->name.value) != "table")
            return true;
        absentRuntimeAlternatives.emplace_back(leftIsUnpack ? node->left->location.end : node->location.begin,
            leftIsUnpack ? node->location.end : node->right->location.begin);
        return false;
    }

    bool visit(AstExprCall* node) override
    {
        if (auto require = literalRequire(node))
        {
            const auto literal = literalValue(*require);
            if (!validRequireLiteral(literal))
                diagnostics.push_back(invalidRequireDiagnostic(module, *require));
            if (literal == "tuaassets")
                assetRoot = resourceRoot = true;
        }
        if (!environment.is_null() && !typeExpressionDepth)
        {
            if (runtimeGlobals)
                if (const auto callee = tua_source::ungroup(node->func)->as<AstExprGlobal>())
                {
                    const std::string_view name = callee->name.value;
                    if (name == "require")
                    {
                        const auto literal = node->args.size == 1 ? node->args.data[0]->as<AstExprConstantString>() : nullptr;
                        if (literal)
                            runtimeGlobals->requireLiterals.emplace(literal->value.data, literal->value.size);
                        else
                            runtimeGlobals->unknownGlobalWrite = true;
                    }
                    else if (name == "dofile" || name == "load" || name == "loadstring" || name == "setfenv" ||
                        ((name == "rawset" || name == "setmetatable") && node->args.size &&
                            (library(node->args.data[0]).count("_G") || writesToPackage(*node->args.data[0]))))
                        runtimeGlobals->unknownGlobalWrite = true;
                }
            if (!stockLuaSource && preferredModules.count("Layout") && (!replacements || !replacements->contains("Layout")))
            {
                tua_layout::check(*node, layoutFindings);
                checkLayoutSetters |= tua_layout::invalidSetter(*node).has_value();
            }
            if (auto call = tua_stock_string::capture(*node))
                stockStringCalls.push_back(std::move(*call));
            runtimeTypeCalls |= tua_runtime_type::mayInvoke(*node);
        }
        return true;
    }

    bool visit(AstExprIndexName* node) override
    {
        // The pinned parser creates a zero-width synthetic name after an
        // incomplete dot. Its syntax diagnostic remains mandatory for build,
        // but the synthetic placeholder is not an authored runtime member.
        if (node->indexLocation.begin != node->indexLocation.end ||
            std::string_view(node->index.value) != kParseNameError)
            validateTableMember(node->expr, node->index.value, node->indexLocation, true);
        return true;
    }

    bool visit(AstExprIndexExpr* node) override
    {
        if (const auto literal = node->index->as<AstExprConstantString>())
            validateTableMember(node->expr, {literal->value.data, literal->value.size}, node->index->location);
        else if (!environment.is_null() && !library(node->expr).empty())
            diagnostics.push_back(runtimeCapabilityDiagnostic(module, node->index->location,
                "Computed stock library member is not statically qualified for the target"));
        return true;
    }
};

// Check every input, even unreachable modules and definition files, before
// constructing Frontend. Malformed syntax fails closed for this experiment.
struct ValidatedSource
{
    std::string text;
    bool ecsRoot = false;
    bool signalsRoot = false;
    bool assetRoot = false;
    bool resourceRoot = false;
    Json syntaxDiagnostics = Json::array();
    Json loveConfigEdits = Json::array();
    Json inlineIgnoreComments = Json::array();
    std::set<std::string> globalWrites;
    std::set<std::string> globalDefinitions;
    std::map<std::string, Location> replacementUses;
    std::shared_ptr<const std::vector<DirectGlobalWrite>> directGlobalWrites;
    std::shared_ptr<const std::vector<PreferredModuleShadow>> preferredShadows;
    std::shared_ptr<const std::vector<tua_editor::AuthoredSelfAssignment>> selfAssignments;
    bool checkLayoutSetters = false;
    std::vector<tua_layout::Finding> layoutFindings;
    std::shared_ptr<const std::vector<tua_stock_string::Call>> stockStringCalls;
    std::shared_ptr<const std::vector<tua_table_operations::Finding>> tableOperations;
    tua_optional_lints::Options optionalLintOptions;
    std::shared_ptr<const std::vector<tua_optional_lints::Finding>> optionalLints;
    std::shared_ptr<const std::vector<tua_optional_lints::UncalledFunction>> uncalledFunctions;
    bool optionalLintsLimited = false;
    bool runtimeTypeCalls = false;
    std::vector<tua_domain_spike::Edit> stockReadEdits;
    bool stockLua = false;
    std::shared_ptr<const tua_runtime_globals::SourceFacts> runtimeGlobals;
};

tua_optional_lints::Options optionalLintOptions(const Json& policy)
{
    const auto lints = policy.find("sourceLints");
    if (lints == policy.end())
        return {};
    return {lints->value("maxCyclomaticComplexity", uint64_t(0)),
        lints->value("divideByZero", false), lints->value("almostSwapped", false),
        lints->value("mixedTables", false), lints->value("uncalledLocalFunctions", false),
        lints->value("unusedAssignments", false)};
}

ValidatedSource validate(const std::string& module, const std::string& source, bool definition, Json& diagnostics,
    const Json& environment, bool stockLua, bool trackRuntimeGlobals,
    const tua_optional_lints::Options& lintOptions, FrontendCancellationToken& cancellation)
{
    if (auto where = tua_source_text::rawZero(source))
    {
        auto fact = diagnostic(module, "syntax", *where, tua_source_text::rawZeroMessage);
        fact["code"] = "FatalParse";
        diagnostics.push_back(std::move(fact));
        return ValidatedSource{source};
    }
    Allocator allocator;
    AstNameTable names(allocator);
    ParseOptions options;
    options.allowDeclarationSyntax = definition;
    options.captureComments = !definition;
    ParseResult result = Parser::parse(source.data(), source.size(), names, allocator, options);
    for (const ParseError& error : result.errors)
    {
        auto fact = diagnostic(module, "syntax", error.getLocation(), error.getMessage());
        if (!result.root)
            fact["code"] = "FatalParse";
        diagnostics.push_back(std::move(fact));
    }
    if (!result.root)
        return ValidatedSource{source};
    // Even a recovered AST must pass the no-user-type-function and
    // hard-target preflight. Frontend uses the same pinned parser; a
    // parse error is never permission to evaluate authored type functions.
    const size_t before = diagnostics.size();
    auto runtimeGlobals = trackRuntimeGlobals ? std::make_shared<tua_runtime_globals::SourceFacts>() : nullptr;
    Preflight visitor(module, diagnostics, environment, stockLua, runtimeGlobals.get());
    result.root->visit(&visitor);
    ValidatedSource validated{source, visitor.ecsRoot, visitor.signalsRoot, visitor.assetRoot, visitor.resourceRoot};
    if (runtimeGlobals)
    {
        runtimeGlobals->collectTopLevel(*result.root);
        validated.runtimeGlobals = std::move(runtimeGlobals);
    }
    validated.checkLayoutSetters = visitor.checkLayoutSetters;
    validated.layoutFindings = std::move(visitor.layoutFindings);
    validated.replacementUses = std::move(visitor.replacementUses);
    validated.globalWrites = std::move(visitor.globalWrites);
    validated.globalDefinitions = std::move(visitor.globalDefinitions);
    if (!visitor.directGlobalWrites.empty())
        validated.directGlobalWrites = std::make_shared<const std::vector<DirectGlobalWrite>>(std::move(visitor.directGlobalWrites));
    if (!visitor.preferredShadows.empty())
        validated.preferredShadows = std::make_shared<const std::vector<PreferredModuleShadow>>(std::move(visitor.preferredShadows));
    if (!visitor.selfAssignments.empty())
        validated.selfAssignments = std::make_shared<const std::vector<tua_editor::AuthoredSelfAssignment>>(std::move(visitor.selfAssignments));
    if (!visitor.stockStringCalls.empty())
        validated.stockStringCalls = std::make_shared<const std::vector<tua_stock_string::Call>>(std::move(visitor.stockStringCalls));
    if (!definition && !environment.is_null() && result.errors.empty() &&
        (source.find('#') != std::string::npos || source.find("ipairs") != std::string::npos))
    {
        auto findings = tua_table_operations::collect(*result.root);
        if (!findings.empty())
            validated.tableOperations = std::make_shared<const std::vector<tua_table_operations::Finding>>(std::move(findings));
    }
    validated.optionalLintOptions = lintOptions;
    if (lintOptions && result.errors.empty() && !cancellation.requested())
    {
        tua_optional_lints::Visitor optional{lintOptions, cancellation};
        if (lintOptions.syntaxRules())
            result.root->visit(&optional);
        if (lintOptions.unusedAssignments && !cancellation.requested())
        {
            tua_optional_lints::LocalWrites writes(cancellation, [&](Location location, const char* code, std::string message) {
                optional.add(location, code, std::move(message));
            });
            result.root->visit(&writes);
        }
        if (!optional.findings.empty())
            validated.optionalLints =
                std::make_shared<const std::vector<tua_optional_lints::Finding>>(std::move(optional.findings));
        auto uncalled = optional.uncalled();
        if (!uncalled.empty())
            validated.uncalledFunctions =
                std::make_shared<const std::vector<tua_optional_lints::UncalledFunction>>(std::move(uncalled));
        validated.optionalLintsLimited = optional.limited;
    }
    validated.runtimeTypeCalls = visitor.runtimeTypeCalls;
    if (!visitor.absentRuntimeAlternatives.empty() || !visitor.stockNumericStrings.empty())
    {
        const tua_editor::EditorLineIndex index(source);
        for (const auto& location : visitor.absentRuntimeAlternatives)
            validated.stockReadEdits.push_back({index.offset(location.begin).value(), index.offset(location.end).value(), ""});
        for (const auto& location : visitor.stockNumericStrings)
        {
            const auto begin = index.offset(location.begin).value();
            const auto end = index.offset(location.end).value();
            validated.stockReadEdits.push_back({begin, begin, "(("});
            validated.stockReadEdits.push_back({end, end, " :: unknown) :: number)"});
        }
    }
    // Use only the pinned lexer's real comment ranges, not a scan that
    // mistakes strings, interpolation or multiline comments for directives.
    if (!definition && source.find("tua-ignore-") != std::string::npos)
    {
        std::vector<size_t> lines{0};
        for (size_t i = 0; i < source.size(); ++i)
            if (source[i] == '\n')
                lines.push_back(i + 1);
        for (const auto& comment : result.commentLocations)
            if (comment.type == Lexeme::Comment && comment.location.begin.line == comment.location.end.line &&
                comment.location.begin.line < lines.size())
            {
                const size_t first = lines[comment.location.begin.line] + comment.location.begin.column;
                const size_t end = lines[comment.location.end.line] + comment.location.end.column;
                if (first <= end && end <= source.size() &&
                    std::string_view(source).substr(first, end-first).find("tua-ignore-") != std::string_view::npos)
                    validated.inlineIgnoreComments.push_back(span(comment.location));
            }
    }
    if (!definition && source.find("love") != std::string::npos && source.find("conf") != std::string::npos)
        validated.loveConfigEdits = tua_love_conf::collect(source, result.root);
    // Runtime availability is independent of compiler legality. A retained
    // disconnected-output capability diagnostic never skips this check.
    if (!result.errors.empty() || definition ||
        std::any_of(diagnostics.begin() + before, diagnostics.end(), [](const Json& fact) {
            return !isRuntimeCapabilityDiagnostic(fact);
        }))
        return validated;

    // Compilation verifies non-type semantic legality (but never loads or
    // executes the resulting bytecode). The bytecode itself is discarded.
    try
    {
        BytecodeBuilder bytecode;
        compileOrThrow(bytecode, result, names);
    }
    catch (const CompileError& error)
    {
        diagnostics.push_back(diagnostic(module, "compiler", error.getLocation(), error.what()));
    }
    return validated;
}

class SnapshotResolver : public FileResolver
{
public:
    std::map<std::string, std::string> sources;
    std::map<std::pair<std::string, std::string>, std::string> edges;
    std::set<std::pair<ModuleName, std::string>> runtimeRequireEdges;
    std::set<ModuleName> runtimeRequireParticipants;
    std::set<std::string> testModules;
    std::set<ModuleName> associatedLuaModules;

    bool isStockLua(const ModuleName& name) const
    {
        return tua_source::stockLuaPath(name) || associatedLuaModules.count(name);
    }

    std::optional<std::string> getEnvironmentForModule(const ModuleName& name) const override
    {
        return testModules.count(name) ? std::optional<std::string>("tua-busted") : std::nullopt;
    }

    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        const auto it = sources.find(name);
        if (it == sources.end())
            return std::nullopt;
        return SourceCode{it->second, SourceCode::Module};
    }

    std::optional<ModuleInfo> resolveModule(const ModuleInfo* context, AstExpr* expression, const TypeCheckLimits&) override
    {
        if (!context)
            return std::nullopt;
        const auto literal = expression->as<AstExprConstantString>();
        if (!literal)
            return std::nullopt;
        const auto it = edges.find({context->name, std::string(literal->value.data, literal->value.size)});
        if (it == edges.end() || !sources.count(it->second))
            return std::nullopt;
        return ModuleInfo{it->second};
    }
};

std::set<std::string> unreachableRuntimeOutputs(const Json& request, const SnapshotResolver& resolver)
{
    auto unreachable = request.value("runtimeOutputModules", std::set<std::string>{});
    if (unreachable.empty())
        return unreachable;
    // Use only the exact admitted edges already owned by the shared host.
    // No source scans, guessed spellings or project-wide semantic analysis.
    std::set<std::string> visited;
    std::vector<std::string> pending{request.at("entry").get<std::string>()};
    while (!pending.empty() && !unreachable.empty())
    {
        auto module = std::move(pending.back());
        pending.pop_back();
        if (!visited.insert(module).second)
            continue;
        unreachable.erase(module);
        for (auto edge = resolver.edges.lower_bound({module, {}});
            edge != resolver.edges.end() && edge->first.first == module; ++edge)
            pending.push_back(edge->second);
    }
    return unreachable;
}

// Use the upstream global scope/type table (the LSP has a similar
// disabledGlobals facility). This demonstrates typed environment control,
// not an assertion that deleting a signature enforces runtime validity.
void restrictGlobals(GlobalTypes& globals)
{
    unfreeze(globals.globalTypes);
    for (const char* name : {"buffer", "vector", "typeof", "bit32"})
    {
        const AstName symbol = globals.globalNames.names->get(name);
        if (symbol.value)
            globals.globalScope->bindings.erase(symbol);
    }
    if (auto table = getMutable<TableType>(follow(getGlobalBinding(globals, "table"))))
    {
        for (const char* name : {"freeze", "isfrozen", "clone", "create", "clear", "find"})
            table->props.erase(name);
    }
    freeze(globals.globalTypes);
}

struct UsageFacts : AstVisitor
{
    Json values = Json::array();
    Json types = Json::array();
    Json globals = Json::array();
    Json iterators = Json::array();
    Json imports = Json::array();
    const Module& module;
    const SourceModule& source;
    const SnapshotResolver& resolver;
    bool production;
    size_t typeExpressionDepth = 0;
    std::set<const AstExpr*> globalWrites;

    struct ImportCandidate
    {
        AstLocal* local;
        Location statement;
        std::string target;
    };
    std::map<std::string, std::vector<ImportCandidate>> candidates;

    UsageFacts(const Module& module, const SourceModule& source, const SnapshotResolver& resolver, bool production)
        : module(module), source(source), resolver(resolver), production(production)
    {
    }

    bool visit(AstType*) override
    {
        return true;
    }

    bool visit(AstTypeTypeof* node) override
    {
        ++typeExpressionDepth;
        node->expr->visit(this);
        --typeExpressionDepth;
        return false;
    }

    bool visit(AstExprLocal* node) override
    {
        Json fact{{"name", node->local->name.value}, {"use", span(node->location)}, {"binding", span(node->local->location)}};
        if (production && typeExpressionDepth)
            fact["typeOnly"] = true;
        values.push_back(std::move(fact));
        return true;
    }

    bool visit(AstExprGlobal* node) override
    {
        // These are upstream AST lexical globals, not a second resolver.
        // Local shadowing is represented by AstExprLocal and never appears here.
        if (production)
        {
            Json fact{{"name", node->name.value}, {"use", span(node->location)}};
            if (typeExpressionDepth)
                fact["typeOnly"] = true;
            if (globalWrites.count(node))
                fact["write"] = true;
            globals.push_back(std::move(fact));
        }
        return true;
    }

    void markGlobalWrite(AstExpr* node)
    {
        if (node->is<AstExprGlobal>())
            globalWrites.insert(node);
    }

    bool visit(AstStatAssign* node) override
    {
        for (auto variable : node->vars)
            markGlobalWrite(variable);
        return true;
    }

    bool visit(AstStatCompoundAssign* node) override
    {
        markGlobalWrite(node->var);
        return true;
    }

    bool visit(AstStatFunction* node) override
    {
        markGlobalWrite(node->name);
        return true;
    }

    static bool luaIterator(TypeId type, size_t depth = 0)
    {
        if (depth > 16)
            return false;
        type = follow(type);
        if (get<FunctionType>(type))
            return true;
        if (auto intersection = get<IntersectionType>(type))
            return !intersection->parts.empty() && std::all_of(intersection->parts.begin(), intersection->parts.end(),
                [&](TypeId part) { return luaIterator(part, depth + 1); });
        if (auto unionType = get<UnionType>(type))
            return !unionType->options.empty() && std::all_of(unionType->options.begin(), unionType->options.end(),
                [&](TypeId part) { return luaIterator(part, depth + 1); });
        return false;
    }

    bool visit(AstStatForIn* node) override
    {
        if (!production || node->values.size == 0)
            return true;
        const auto first = node->values.data[0];
        bool qualified = first->is<AstExprFunction>();
        // Use the first upstream result in the actual expression pack.
        if (const auto type = module.astTypes.find(first))
            qualified |= luaIterator(*type);
        if (const auto pack = module.astTypePacks.find(first))
        {
            const auto head = flatten(*pack).first;
            if (!head.empty())
                qualified |= luaIterator(head.front());
        }
        // Standard iterator calls remain qualified in nocheck mode,
        // subject to the emission owner's check for global writes.
        std::string builtin;
        if (auto call = first->as<AstExprCall>())
            if (auto global = call->func->as<AstExprGlobal>())
                if (global->name == "pairs" || global->name == "ipairs")
                    builtin = global->name.value;
        if (auto global = first->as<AstExprGlobal>())
            if (global->name == "next")
                builtin = global->name.value;
        const auto last = node->values.data[node->values.size - 1];
        iterators.push_back({{"use", span(Location{first->location.begin, last->location.end})},
            {"qualified", qualified}, {"builtin", builtin}});
        return true;
    }

    bool visit(AstStatLocal* node) override
    {
        if (!production || node->vars.size != 1 || node->values.size != 1)
            return true;
        const auto require = literalRequire(node->values.data[0]);
        if (!require || require->call->args.size != 1)
            return true;
        const auto literal = literalValue(*require);
        const auto edge = resolver.edges.find({source.name, literal});
        if (edge == resolver.edges.end())
            return true;
        auto local = node->vars.data[0];
        imports.push_back({{"name", local->name.value}, {"binding", span(local->location)},
            {"statement", span(node->location)}, {"require", span(require->call->location)},
            {"literal", literal}, {"target", edge->second}});
        candidates[local->name.value].push_back({local, node->location, edge->second});
        return true;
    }

    void recordTypeNamespaceUse(const Name& alias, const Name& name, const Location& selection, const Scope* owner)
    {
        Json fact{{"namespace", alias}, {"name", name}, {"use", span(selection)}};
        const auto found = candidates.find(alias);
        if (owner && found != candidates.end())
        {
            const auto imported = owner->importedModules.find(alias);
            if (imported != owner->importedModules.end())
            {
                AstLocal* binding = nullptr;
                for (const auto& candidate : found->second)
                {
                    if (candidate.target != imported->second || selection.begin < candidate.statement.end ||
                        owner->bindings.find(candidate.local) == owner->bindings.end())
                        continue;
                    if (binding)
                    {
                        binding = nullptr;
                        break;
                    }
                    binding = candidate.local;
                }
                if (binding)
                    fact["binding"] = span(binding->location);
            }
        }
        types.push_back(std::move(fact));
    }

    bool visit(AstTypeReference* node) override
    {
        if (!node->prefix || !node->prefixLocation)
            return true;
        const Name alias = node->prefix->value;
        auto owner = production ? findScopeAtPosition(module, node->prefixLocation->begin) : nullptr;
        while (owner && !owner->importedModules.count(alias))
            owner = owner->parent;
        recordTypeNamespaceUse(alias, node->name.value, *node->prefixLocation, owner.get());
        return true;
    }

    bool visit(AstExprCall* call) override
    {
        const auto schema = production ? tua_ecs_spike::checkedSchema(module, *call) : nullptr;
        if (!schema)
            return true;
        const auto scope = findScopeAtPosition(module, schema->location.begin);
        if (!scope)
            return true;
        for (const auto& field : schema->items)
        {
            const auto label = field.value->as<AstExprConstantString>();
            if (!label || !field.key || !field.key->is<AstExprConstantString>())
                continue;
            const auto name = tua_ecs_spike::schemaTypeName({label->value.data, label->value.size});
            const auto owner = tua_ecs_spike::importedSchemaScope(*scope, name);
            if (!owner)
                continue;
            auto selection = tua_ecs_spike::schemaLabelContent(*label);
            if (selection)
                selection->end.column = selection->begin.column + name.prefix->size();
            // Without an exact prefix span, retain an unbound occurrence
            // so a rename cannot leave the checked schema referring to the old name.
            recordTypeNamespaceUse(*name.prefix, name.alias, selection.value_or(label->location), selection ? owner : nullptr);
        }
        return true;
    }
};

struct SnapshotConfigResolver : ConfigResolver
{
    Config defaultConfig;
    std::map<ModuleName, Config> modules;

    const Config& getConfig(const ModuleName& name, const TypeCheckLimits&) const override
    {
        auto it = modules.find(name);
        return it == modules.end() ? defaultConfig : it->second;
    }
};

void applyDiagnosticPolicy(Config& config, const Json& policy, bool stockRuntime)
{
    config.enabledLint.warningMask = policy.value("enabled", uint64_t(0));
#ifdef TUA_LUAU_DATAFLOW_OBSERVER
    // Publish the forward-dataflow rule through the authored diagnostic policy.
    config.enabledLint.disableWarning(LintWarning::Code_UninitializedLocal);
#endif
    // These rules have stock-runtime catalogs and source-backed checks.
    // Skip the Luau VM versions for stock projects.
    if (stockRuntime)
    {
        config.enabledLint.disableWarning(LintWarning::Code_FormatString);
        config.enabledLint.disableWarning(LintWarning::Code_UnknownType);
        config.enabledLint.disableWarning(LintWarning::Code_BuiltinGlobalWrite);
    }
    config.fatalLint.warningMask = policy.value("fatal", uint64_t(0));
    config.lintErrors = policy.value("lintErrors", false);
    config.typeErrors = policy.value("typeErrors", true);
    config.globals = policy.value("globals", std::vector<std::string>{});
}

#ifdef TUA_LUAU_CHECKED_IMPORT_INTERFACE
struct ImportRecoveryTypes : TypeOnceVisitor
{
    static constexpr size_t maxTypes = 4096;
    size_t inspected = 0;
    bool hasError = false;

    ImportRecoveryTypes()
        : TypeOnceVisitor("Tua import recovery", true)
    {
    }

    bool visit(TypeId type) override
    {
        return !hasError && inspected++ < maxTypes && !type->persistent;
    }

    bool visit(TypePackId pack) override
    {
        return !hasError && inspected++ < maxTypes && !pack->persistent;
    }

    bool visit(TypeId, const ErrorType&) override
    {
        hasError = true;
        return false;
    }

    bool visit(TypePackId, const ErrorTypePack&) override
    {
        hasError = true;
        return false;
    }
};

bool incompletePublicInterface(const Module& module)
{
    if (!module.returnType || !first(module.returnType))
        return true;
    ImportRecoveryTypes types;
    try
    {
        types.traverse(module.returnType);
        for (const auto& [_, alias] : module.exportedTypeBindings)
        {
            if (types.hasError || types.inspected >= ImportRecoveryTypes::maxTypes)
                break;
            types.traverse(alias.type);
            for (const auto& parameter : alias.typeParams)
                if (parameter.defaultValue)
                    types.traverse(*parameter.defaultValue);
            for (const auto& parameter : alias.typePackParams)
                if (parameter.defaultValue)
                    types.traverse(*parameter.defaultValue);
        }
    }
    catch (const RecursionLimitException&)
    {
        // Prefer the current interface when the scan cannot establish an error.
    }
    return types.hasError;
}
#endif

struct RetainedImportInterface
{
    ModulePtr module;
    std::string source;
    size_t unchangedPrefix = 0;
    bool inUse = false;
};

struct Session
{
    // Destruction order matters: Frontend can reference these resolver/config
    // objects and its types; it is destroyed before both (declared last).
    SnapshotResolver resolver;
    SnapshotConfigResolver config;
    std::string definitions;
    std::string mode;
    std::string strictness;
    std::map<std::string, std::string> moduleStrictness;
    Json diagnosticPolicy = Json::object();
    Json moduleDiagnosticPolicies = Json::object();
    std::set<std::string> nativeDomains;
    Json hostEnvironment = nullptr;
    // Built-in helper names that the project's own sources define.
    std::set<std::string> ownedHelpers;
    bool loveClearNative = false;
    bool shadersEnabled = false;
    bool i18nEnabled = false;
    tua_luau_boundary::DeltaSession delta;
    // Only the latest exact input generation/entry/recovery mode is retained.
    // The projected request is already bounded by the existing source limit.
    Json preparedRequest;
    Json preparedPreflight;
    std::optional<uint64_t> preparedGeneration;
    bool preparedReady = false;
    std::map<std::string, ValidatedSource> validated;
    Json projectionKey;
    Json projectedRequest;
    std::optional<tua_domain_spike::ProjectionMapping> domainProjection;
    tua_domain_spike::ProjectionMapping projection;
    tua_domain_spike::SignalIndexCache signalIndex;
    std::optional<uint64_t> revision;
    tua_runtime_globals::ScopeImports runtimeGlobalImports;
    std::map<ModuleName, std::map<std::string, ModuleName>> implicitImports;
    std::unique_ptr<Frontend> frontend;
    // Retained contract arenas must be dropped before the upstream arena.
    tua_shader::ShaderContracts shaderContracts;
    tua_i18n::Catalog i18nCatalog;
    std::map<ModuleName, ErrorVec> dialogueErrors;
    std::map<ModuleName, Json> dialogueContracts;
    std::map<ModuleName, Json> dialogueRegistryFacts;
    std::map<std::string, Json> assetLoaders;
    std::optional<uint64_t> assetProjectRevision;
    tua_assets::AssetRoots assetProjectModules;
    bool assetSourceCoverageComplete = true;
    std::map<std::string, Json> spriteConstructions;
    std::map<std::string, Json> spritePreviews;
    std::map<std::string, Json> spriteNameUses;
    std::map<std::string, Json> gameInspections;
    bool gameMathAvailable = false;
    std::map<std::string, Json> gameMathUses;
    std::optional<TypeId> vectorFusionType;
    std::map<std::string, Json> vectorFusions;
    std::map<std::string, std::vector<tua_vector_length::Site>> vectorLengths;
    std::map<ModuleName, std::vector<tua_jit::Finding>> jitGuidance;
    std::map<ModuleName, Json> loveCallbackOrder;
    tua_doc::Index documentAnnotations;
    std::map<ModuleName, Json> documentGuidance;
    std::map<ModuleName, std::vector<tua_runtime_type::Finding>> runtimeTypeFindings;
    std::map<ModuleName, tua_local_reads::Findings> initializationReads;
    std::map<ModuleName, RetainedImportInterface> incompleteImportInterfaces;
    std::map<ModuleName, tua_editor::TypeUsageFacts> typeUsage;
    std::map<ModuleName, tua_editor::ValueImportBindings> valueImportBindings;
    tua_audio::GraphIndex audioGraph;
    tua_game_graph::Index poolGraph{tua_game_graph::Kind::Pool};
    tua_game_graph::Index ecsGraph{tua_game_graph::Kind::Ecs};
    tua_domain_spike::SignalContracts signalContracts;
    tua_domain_spike::SignalEditor signalEditor;

    void resetFrontend()
    {
        preparedReady = false;
        preparedPreflight = nullptr;
        signalContracts.reset();
        signalEditor.reset();
        shaderContracts.reset();
        i18nCatalog.reset();
        dialogueErrors.clear();
        dialogueContracts.clear();
        dialogueRegistryFacts.clear();
        assetLoaders.clear();
        assetProjectRevision.reset();
        assetProjectModules.clear();
        assetSourceCoverageComplete = true;
        spriteConstructions.clear();
        spritePreviews.clear();
        spriteNameUses.clear();
        gameInspections.clear();
        gameMathAvailable = false;
        gameMathUses.clear();
        vectorFusionType.reset();
        vectorFusions.clear();
        vectorLengths.clear();
        jitGuidance.clear();
        loveCallbackOrder.clear();
        documentAnnotations.clear();
        documentGuidance.clear();
        runtimeTypeFindings.clear();
        initializationReads.clear();
        typeUsage.clear();
        valueImportBindings.clear();
        audioGraph.reset();
        poolGraph.reset();
        ecsGraph.reset();
        frontend.reset();
        incompleteImportInterfaces.clear();
        runtimeGlobalImports.owners.clear();
        implicitImports.clear();
    }
};

const Json& authoredDiagnosticPolicy(const Session& session, const ModuleName& name)
{
    const auto policy = session.moduleDiagnosticPolicies.find(name);
    return policy == session.moduleDiagnosticPolicies.end() ? session.diagnosticPolicy : *policy;
}

const char* stockLintSeverity(const Session& session, const SourceModule& source, LintWarning::Code code, bool forceEnabled = false)
{
    const auto mask = uint64_t(1) << code;
    const auto& policy = authoredDiagnosticPolicy(session, source.name);
    if ((!forceEnabled && !(policy.value("enabled", uint64_t(0)) & mask)) || (LintWarning::parseMask(source.hotcomments) & mask))
        return nullptr;
    const auto& config = session.config.getConfig(source.name, {});
    return config.lintErrors || config.fatalLint.isEnabled(code) ? "error" : "warning";
}

SnapshotResolver resolverFrom(const Json& request)
{
    const auto sourceLimit = productionRequest(request) ? tua_luau_boundary::maxSources : maxSources;
    if (request.at("sources").size() > sourceLimit)
        throw std::runtime_error("Too many snapshot sources");
    if (productionRequest(request) && request.at("edges").size() > tua_luau_boundary::maxEdges)
        throw std::runtime_error("Too many snapshot require edges");
    SnapshotResolver resolver;
    for (const auto& entry : request.at("sources").items())
        resolver.sources.emplace(entry.key(), entry.value().get<std::string>());
    if (const auto associated = request.find("associatedLuaModules"); associated != request.end())
    {
        if (!associated->is_array() || associated->size() > resolver.sources.size())
            throw std::runtime_error("Invalid associated Lua source set");
        const auto roles = request.value("sourceRoles", Json::object());
        for (const auto& value : *associated)
        {
            const auto module = tua_luau_boundary::identifier(value);
            const auto role = roles.value(module, "authored");
            if (!resolver.sources.count(module) || (role != "authored" && role != "luacats-interface") ||
                !resolver.associatedLuaModules.insert(module).second)
                throw std::runtime_error("Invalid associated Lua source");
        }
    }
    for (const auto& edge : request.at("edges"))
    {
        auto key = std::make_pair(edge.at("from").get<std::string>(), edge.at("literal").get<std::string>());
        auto target = edge.at("to").get<std::string>();
        if (!resolver.edges.emplace(key, target).second)
            throw std::runtime_error("Ambiguous snapshot edge");
        if (edge.value("executesRuntime", false))
        {
            resolver.runtimeRequireParticipants.insert(key.first);
            resolver.runtimeRequireParticipants.insert(std::move(target));
            resolver.runtimeRequireEdges.insert(std::move(key));
        }
    }
    const auto environment = request.value("hostEnvironment", Json(nullptr));
    if (!environment.is_null())
        if (const auto test = environment.value("testEnvironment", Json(nullptr)); !test.is_null())
        {
            resolver.testModules = test.at("modules").get<std::set<std::string>>();
            for (const auto& module : resolver.testModules)
                if (!resolver.sources.count(module))
                    throw std::runtime_error("Test environment names an absent source");
        }
    return resolver;
}

std::set<std::string> changedModules(const SnapshotResolver& previous, const SnapshotResolver& next)
{
    std::set<std::string> changed;
    for (const auto& [name, source] : next.sources)
    {
        auto old = previous.sources.find(name);
        if (old == previous.sources.end() || old->second != source || previous.isStockLua(name) != next.isStockLua(name))
            changed.insert(name);
    }
    for (const auto& [name, _] : previous.sources)
    {
        if (!next.sources.count(name))
            changed.insert(name);
    }
    auto edgesChanged = [&changed](const auto& before, const auto& after) {
        for (const auto& [key, target] : before.edges)
        {
            auto other = after.edges.find(key);
            if (other == after.edges.end() || other->second != target ||
                before.runtimeRequireEdges.count(key) != after.runtimeRequireEdges.count(key))
                changed.insert(key.first);
        }
    };
    edgesChanged(previous, next);
    edgesChanged(next, previous);
    return changed;
}

void remapProjectionQueries(Json& request, const tua_domain_spike::ProjectionMapping& projection)
{
    if (!projection.applied)
        return;
    const auto& entry = projection.modules.at(projection.entry);
    for (auto& query : request.at("queries"))
    {
        const Position original(query.at("line"), query.at("column"));
        const auto authored = tua_domain_spike::offset(entry.original, original);
        size_t target = entry.toProjected(authored);
        const auto operation = query.value("operation", "");
        if (!query.value("complete", false) && (operation.empty() || operation == "definition" || operation == "type-definition"))
            for (const auto& name : entry.copiedTypeNames)
                if (name.authored <= authored && authored < name.authored + name.length)
                {
                    target = name.projected + authored - name.authored;
                    query["authoredAnnotationType"] = span(Location(
                        tua_domain_spike::positionAt(entry.original, name.authored),
                        tua_domain_spike::positionAt(entry.original, name.authored + name.length)));
                    break;
                }
        const Position projected = tua_domain_spike::positionAt(entry.projected, target);
        query["line"] = projected.line;
        query["column"] = projected.column;
    }
}

void applySourceEdits(Json& request, const SnapshotResolver& resolver,
    const std::map<std::string, std::vector<tua_domain_spike::Edit>>& entries,
    tua_domain_spike::ProjectionMapping& projection)
{
    if (!projection.applied)
        projection.modules.clear();
    size_t count = 0;
    for (const auto& [module, edits] : entries)
    {
        auto [entry, added] = projection.modules.try_emplace(module);
        auto& source = entry->second;
        if (added)
            source.original = resolver.sources.at(module);
        count += edits.size();
        if (count > 32768)
            throw std::runtime_error("Authored source projection edits exceed bound");
        source.edits.insert(source.edits.end(), edits.begin(), edits.end());
        source.projected.clear();
        source.finish();
        request["sources"][module] = source.projected;
    }
    projection.entry = request.at("entry").get<std::string>();
    if (auto [entry, added] = projection.modules.try_emplace(projection.entry); added)
    {
        entry->second.original = resolver.sources.at(projection.entry);
        entry->second.projected = entry->second.original;
    }
    projection.requested = true;
    projection.applied = true;
}

void adoptCachedProjection(Json& request, const Session& session)
{
    // The projection owns only a conservative domain-connected subset. The
    // rest of the new snapshot must reach the same ordinary Frontend unchanged.
    for (const auto& [module, source] : session.projectedRequest.at("sources").items())
        request["sources"][module] = source;
    request["definitions"] = session.projectedRequest.at("definitions");
    // A source-backed Signal projection can introduce analysis-only requires.
    // Merge only new resolver edges into the caller-owned canonical graph.
    // A conflicting synthetic edge must fail rather than override a real one.
    std::map<std::pair<std::string, std::string>, std::string> existing;
    for (const auto& edge : request.at("edges"))
        existing.emplace(std::make_pair(edge.at("from").get<std::string>(), edge.at("literal").get<std::string>()),
            edge.at("to").get<std::string>());
    for (const auto& edge : session.projectedRequest.at("edges"))
    {
        auto key = std::make_pair(edge.at("from").get<std::string>(), edge.at("literal").get<std::string>());
        auto target = edge.at("to").get<std::string>();
        auto [it, added] = existing.emplace(std::move(key), target);
        if (added)
            request["edges"].push_back(edge);
        else if (it->second != target)
            throw std::runtime_error("Conflicting projected resolution edge");
    }
}

// The source-backed prototype recognizes only lexical global domain roots
// and values propagated over explicit module edges. Both directions of the
// graph matter: e.g. an otherwise unreachable emitter can constrain listeners
// importing the same bus. Keep entire connected components containing roots,
// so imported schema aliases and nested re-exports are never dropped. This is
// a conservative isolation bound, not a full per-event invalidation index.
Json projectionInput(const Json& request, const SnapshotResolver& resolver,
    const std::map<std::string, ValidatedSource>& validated, const std::string& mode, bool signalOwned)
{
    std::set<std::string> selected;
    std::vector<std::string> pending;
    std::map<std::string, std::vector<std::string>> adjacent;
    for (const auto& [key, target] : resolver.edges)
    {
        if (resolver.sources.count(key.first) && resolver.sources.count(target))
        {
            adjacent[key.first].push_back(target);
            adjacent[target].push_back(key.first);
        }
    }
    auto add = [&](const std::string& module) {
        if (selected.insert(module).second)
            pending.push_back(module);
    };
    const auto& signalRuntime = tua_domain_spike::signal_index::bundledModule;
    const auto roles = request.find("sourceRoles");
    const bool bundledSignal = mode == "signals-index" && productionRequest(request) &&
        resolver.sources.count(signalRuntime) && roles != request.end() &&
        roles->value(signalRuntime, "authored") == "host-interface";
    if (bundledSignal)
        add(signalRuntime);
    Json loveConfigEdits = Json::object();
    const auto nativeDomains = request.value("nativeDomains", Json::array());
    const bool projectLoveConf = mode == "signals-index"
        && std::find(nativeDomains.begin(), nativeDomains.end(), "love-config") != nativeDomains.end();
    for (const auto& [module, source] : resolver.sources)
    {
        // Keep the prototype's reserved-name check for all authored sources,
        // including disconnected modules omitted from domain extraction.
        if (source.find(tua_domain_spike::prefix) != std::string::npos)
            throw std::runtime_error("Authored source collides with reserved domain experiment names");
        const auto& facts = validated.at("authored:" + module);
        if (projectLoveConf && !facts.loveConfigEdits.empty())
        {
            loveConfigEdits[module] = facts.loveConfigEdits;
            add(module);
        }
        if ((mode == "ecs-context" && facts.ecsRoot) || ((mode == "signals-context" || mode == "signals-index") && facts.signalsRoot))
            add(module);
    }
    for (size_t i = 0; i < pending.size(); ++i)
        for (const auto& neighbor : adjacent[pending[i]])
            add(neighbor);
    // The entry is also needed for exact query mapping. A root-free component
    // has no recognized domain facts; include just this unchanged entry file.
    const auto entry = request.at("entry").get<std::string>();
    if (!resolver.sources.count(entry))
        throw std::runtime_error("Entry source unavailable");
    selected.insert(entry);
    Json sources = Json::object();
    for (const auto& module : selected)
        sources[module] = resolver.sources.at(module);
    Json edges = Json::array();
    for (const auto& edge : request.at("edges"))
        if (selected.count(edge.at("from").get<std::string>()) && selected.count(edge.at("to").get<std::string>()))
            edges.push_back(edge);
    return {{"domainProjection", mode}, {"production", productionRequest(request)},
        {"allowIncomplete", request.value("allowIncomplete", false)},
        {"signalHostDefined", productionRequest(request) || request.value("signalHostDefined", false)},
        {"signalGlobalOwned", signalOwned},
        {"bundledSignalModule", bundledSignal ? signalRuntime : ""},
        {"entry", entry}, {"sources", std::move(sources)},
        {"loveConfigEdits", std::move(loveConfigEdits)},
        {"edges", std::move(edges)}, {"definitions", request.at("definitions")}};
}

std::set<std::string> selectNativeDomains(const Json& request, const std::string& mode, std::string& definitions)
{
    std::set<std::string> domains;
    if (request.contains("nativeDomains"))
    {
        // Generated host declarations are authoritative. Never append a
        // competing type graph when the host explicitly selects domain hooks.
        if (!request.at("nativeDomains").is_array())
            throw std::runtime_error("Expected nativeDomains array");
        for (const auto& item : request.at("nativeDomains"))
        {
            auto domain = item.get<std::string>();
            if ((domain != "ecs" && domain != "store" && domain != "love" && domain != "love-config" && domain != "game") || !domains.insert(domain).second)
                throw std::runtime_error("Invalid or duplicate native domain: " + domain);
        }
    }
    else if (mode == "native-ecs" || mode == "native-context")
    {
        if (productionRequest(request))
            throw std::runtime_error("Production requests require explicit native domain selection");
        // The historical fixtures supplied ordinary host definitions and
        // omitted the native declarations. These test-only strings must not
        // shadow an already supplied constructor/type alias.
        Allocator allocator;
        AstNameTable names(allocator);
        ParseOptions options;
        options.allowDeclarationSyntax = true;
        auto result = Parser::parse(definitions.data(), definitions.size(), names, allocator, options);
        if (!result.root)
            throw std::runtime_error("Host declarations did not produce a source tree");
        std::set<std::string> existing;
        for (auto stat : result.root->body)
        {
            if (auto alias = stat->as<AstStatTypeAlias>())
                existing.insert(alias->name.value);
            else if (auto global = stat->as<AstStatDeclareGlobal>())
                existing.insert(global->name.value);
            else if (auto function = stat->as<AstStatDeclareFunction>())
                existing.insert(function->name.value);
        }
        domains.insert("ecs");
        if (!existing.count("ECS") && !existing.count("ecs") && !existing.count("EcsWorld") &&
            !existing.count("EcsComponent") && !existing.count("EcsModule") &&
            !existing.count("EcsSystem") && !existing.count("EcsQuery"))
            definitions += tua_ecs_spike::definitions;
        if (mode == "native-context")
        {
            domains.insert("store");
            if (!existing.count("store") && !existing.count("Store"))
                definitions += tua_store::definitions;
        }
    }
    if (mode == "ecs-context" && domains.count("ecs"))
        throw std::runtime_error("Native and projected ECS types cannot be enabled together");
    return domains;
}

Json analyze(Session& session, Json& request, const std::shared_ptr<FrontendCancellationToken>& cancellation,
    bool reusePrepared = false)
{
    if (request.at("version") != 1)
        throw std::runtime_error("Unsupported experiment ABI version");
    const auto revision = request.at("revision").get<uint64_t>();
    Json response{{"version", 1}, {"revision", revision}, {"diagnostics", Json::array()}, {"queries", Json::array()}};
    auto& diagnostics = response.at("diagnostics");
    response["metrics"] = {{"validatedModules", 0}, {"projectionRecomputed", false}, {"frontendRebuilt", false},
        {"dirtyModules", Json::array()}, {"checkedModules", Json::array()}, {"retainedModules", 0}};
    auto& metrics = response.at("metrics");
    if (session.revision && revision < *session.revision)
    {
        response["status"] = "stale";
        return response;
    }
    session.revision = revision;
    if (cancellation->requested())
    {
        response["status"] = "cancelled";
        return response;
    }

    const bool production = productionRequest(request);
    const std::string mode = request.value("domainProjection", std::string{});
    const Json emptyRoles = Json::object();
    const Json& roles = request.contains("sourceRoles") ? request.at("sourceRoles") : emptyRoles;
    const bool allowIncomplete = production && request.value("allowIncomplete", false);
    std::string definitions = reusePrepared ? std::string{} : request.at("definitions").get<std::string>();
    const auto nativeDomains = reusePrepared ? session.nativeDomains : selectNativeDomains(request, mode, definitions);
    const bool nativeEcs = nativeDomains.count("ecs") != 0;
    const bool nativeStore = nativeDomains.count("store") != 0;
    const bool nativeLove = nativeDomains.count("love") != 0;
    const bool nativeGame = nativeDomains.count("game") != 0;
    const Json nullCatalog;
    const Json& shaderAssets = request.contains("shaderAssets") ? request.at("shaderAssets") : nullCatalog;
    const bool nativeShaders = nativeLove && !shaderAssets.is_null();
    const Json& i18nCatalog = request.contains("i18nCatalog") ? request.at("i18nCatalog") : nullCatalog;
    const bool nativeI18n = nativeGame && !i18nCatalog.is_null();
    decltype(session.resolver.edges) authoredEdgesStorage;
    const auto& authoredEdges = production ? session.delta.edges : authoredEdgesStorage;
    std::set<std::string> changed;
    FrontendOptions options;
    options.retainFullTypeGraphs = true;
    options.runLintChecks = production;
    options.moduleTimeLimitSec = 2.0;
    options.cancellationToken = cancellation;
    tua_domain_spike::ProjectionMapping projection;
    if (reusePrepared)
    {
        // This path is reachable only through a validated, unchanged delta
        // generation, with the same entry and incomplete-source mode.
        // No resolver, preflight or domain synchronization is repeated.
        diagnostics = session.preparedPreflight.at("diagnostics");
        response["projectGlobalWrites"] = session.preparedPreflight.at("projectGlobalWrites");
        response["projectOwnedHelpers"] = session.ownedHelpers;
        response["inlineIgnoreComments"] = session.preparedPreflight.at("inlineIgnoreComments");
        projection = session.projection;
        metrics["preparedSnapshotReused"] = true;
    }
    else
    {
        // Preflight cache is keyed by exact immutable bytes and role. Store only
        // current, valid inputs; deleted or malformed sources cannot retain a
        // stale validation result. The analyzer never receives unchecked input.
        const auto environment = request.value("hostEnvironment", Json(nullptr));
        const auto editorRecoverable = [](const Json& item) {
            return (item.at("origin") == "syntax" && item.value("code", std::string{}) != "FatalParse") ||
                (item.at("origin") == "target" && item.value("code", std::string{}) == "EmptyRequireLiteral") ||
                (isRuntimeCapabilityDiagnostic(item) && item.value("stockMemberPrefix", false));
        };
        auto resolver = resolverFrom(request);
        const auto unreachableOutputs = production ? unreachableRuntimeOutputs(request, resolver) : std::set<std::string>{};
        bool runtimeOutputEntryBound = false;
        auto blockingPreflight = [&] {
            bool blocked = false;
            for (const auto& item : diagnostics)
            {
                const auto module = item.at("module").get<std::string>();
                if (isRuntimeCapabilityDiagnostic(item) && unreachableOutputs.count(module))
                {
                    runtimeOutputEntryBound = true;
                    continue;
                }
                blocked |= !allowIncomplete || !editorRecoverable(item)
                    || module == "@host" || roles.value(module, "authored") != "authored";
            }
            return blocked;
        };
        std::map<std::string, ValidatedSource> validated;
        const auto diagnosticPolicy = request.value("diagnosticPolicy", Json::object());
        const auto moduleDiagnosticPolicies = request.value("moduleDiagnosticPolicies", Json::object());
        auto validateInput = [&](const std::string& key, const std::string& module, const std::string& text, bool definition) {
            auto old = session.validated.find(key);
            const bool stockLua = !definition && resolver.isStockLua(module);
            const auto role = roles.value(module, "authored");
            const auto modulePolicy = moduleDiagnosticPolicies.find(module);
            const auto lintOptions = production && !definition && role == "authored"
                ? optionalLintOptions(modulePolicy == moduleDiagnosticPolicies.end() ? diagnosticPolicy : *modulePolicy)
                : tua_optional_lints::Options{};
            const bool runtimeGlobals = !definition && !environment.is_null() &&
                (role == "authored" || role == "dialogue-interface") && resolver.runtimeRequireParticipants.count(module);
            if (old != session.validated.end() && old->second.text == text && old->second.stockLua == stockLua &&
                bool(old->second.runtimeGlobals) == runtimeGlobals &&
                old->second.optionalLintOptions == lintOptions &&
                session.hostEnvironment == environment)
            {
                for (const auto& item : old->second.syntaxDiagnostics)
                    diagnostics.push_back(item);
                validated.emplace(key, old->second);
                return;
            }
            const auto before = diagnostics.size();
            auto facts = validate(module, text, definition, diagnostics, environment, stockLua, runtimeGlobals,
                lintOptions, *cancellation);
            facts.stockLua = stockLua;
            metrics["validatedModules"] = metrics["validatedModules"].get<size_t>() + 1;
            // Recovered facts are required by the trusted domain index. Keep
            // their syntax diagnostics with their exact bytes, so a subsequent
            // strict request never mistakes cached recovery for valid syntax.
            bool recoverable = !definition;
            for (size_t i = before; i < diagnostics.size(); ++i)
            {
                recoverable &= editorRecoverable(diagnostics[i]) || isRuntimeCapabilityDiagnostic(diagnostics[i]);
                facts.syntaxDiagnostics.push_back(diagnostics[i]);
            }
            if (diagnostics.size() == before || recoverable)
                validated.emplace(key, std::move(facts));
        };

        if (!production)
            authoredEdgesStorage = resolver.edges;

        if (mode != "" && mode != "native-ecs" && mode != "native-context" &&
            mode != "ecs-context" && mode != "signals-context" && mode != "signals-index")
            throw std::runtime_error("Unknown domain projection mode");
        const std::string strictness = request.value("strictness", "strict");
        const Mode checkingMode = parseMode(strictness);
        const auto moduleStrictness = request.value("moduleStrictness", std::map<std::string, std::string>{});
        for (const auto& [name, mode] : moduleStrictness)
        {
            (void)name;
            parseMode(mode);
        }
        request["definitions"] = definitions;
        validateInput("authored:@host", "@host", definitions, true);
        const auto testEnvironment = environment.is_null() ? Json(nullptr) : environment.value("testEnvironment", Json(nullptr));
        if (!testEnvironment.is_null())
            validateInput("test:@host", "@host", testEnvironment.at("definitions").get<std::string>(), true);
        for (const auto& [module, source] : resolver.sources)
            validateInput("authored:" + module, module, source, false);
        if (blockingPreflight())
        {
            session.validated = std::move(validated);
            response["status"] = "preflight-rejected";
            return response;
        }

        std::set<std::string> ownedHelpers;
        if (productionRequest(request))
        {
            std::set<std::string> writes;
            const auto helpers = environment.is_null() ? std::set<std::string>{}
                : environment.value("builtinHelpers", std::set<std::string>{});
            Json inlineIgnoreComments = Json::object();
            for (const auto& [module, _] : resolver.sources)
                if (roles.value(module, "authored") == "authored")
                {
                    const auto& facts = validated.at("authored:" + module);
                    // A test's stand-in does not take a helper away from the game.
                    const bool test = resolver.testModules.count(module) != 0;
                    for (const auto& name : facts.globalWrites)
                        if (!test || !helpers.count(name))
                            writes.insert(name);
                    if (!test)
                        std::set_intersection(helpers.begin(), helpers.end(), facts.globalDefinitions.begin(),
                            facts.globalDefinitions.end(), std::inserter(ownedHelpers, ownedHelpers.end()));
                    if (!facts.inlineIgnoreComments.empty())
                        inlineIgnoreComments[module] = facts.inlineIgnoreComments;
                }
            response["projectGlobalWrites"] = writes;
            response["projectOwnedHelpers"] = ownedHelpers;
            response["inlineIgnoreComments"] = std::move(inlineIgnoreComments);
        }

        // The trusted source-backed domain fixture prepass is not a second
        // semantic engine. Cache exact inputs in the domain-connected subset.
        // A disconnected ordinary edit cannot force another domain extraction.
        // M2/M4 still need finer-grained per-domain invalidation within this
        // conservative graph component, where multiple roots can share imports.
        if (mode == "ecs-context" || mode == "signals-context" || mode == "signals-index")
        {
            Json key = projectionInput(request, resolver, validated, mode, ownedHelpers.count("signal") != 0);
            if (session.projectionKey == key)
            {
                projection = session.domainProjection ? *session.domainProjection : session.projection;
                adoptCachedProjection(request, session);
            }
            else
            {
                Json projected = key;
                projected["queries"] = request.at("queries");
                tua_domain_spike::applyDomainProjection(projected, projection, &session.signalIndex);
                session.projectionKey = std::move(key);
                session.projectedRequest = {{"sources", projected["sources"]}, {"definitions", projected["definitions"]},
                    {"edges", projected["edges"]}};
                session.domainProjection.reset();
                adoptCachedProjection(request, session);
                metrics["projectionRecomputed"] = true;
            }
        }
        else
        {
            session.projectionKey = nullptr;
            session.projectedRequest = nullptr;
            session.domainProjection.reset();
        }
        // These edits belong to their authored module. Applying them after
        // the domain projection keeps a disconnected Signal index warm.
        std::map<std::string, std::vector<tua_domain_spike::Edit>> sourceEdits;
        for (const auto& [module, _] : resolver.sources)
            if (const auto& edits = validated.at("authored:" + module).stockReadEdits; !edits.empty())
                sourceEdits[module] = edits;
        if (const auto annotations = request.find("generatedDataInsertions"); production && annotations != request.end())
            for (const auto& [module, insertions] : annotations->items())
                for (const auto& insertion : insertions)
                {
                    const auto at = insertion.at("at").get<size_t>();
                    sourceEdits[module].push_back({at, at, insertion.at("text").get<std::string>()});
                    if (const auto names = insertion.find("copiedTypeNames"); names != insertion.end())
                        for (const auto& name : *names)
                            sourceEdits[module].back().copiedTypeNames.push_back(
                                {name.at(0).get<size_t>(), name.at(1).get<size_t>(), name.at(2).get<size_t>()});
                }
        if (!sourceEdits.empty())
        {
            if (!session.domainProjection)
                session.domainProjection = projection;
            applySourceEdits(request, resolver, sourceEdits, projection);
        }
        else
            session.domainProjection.reset();
        session.projection = projection;
        remapProjectionQueries(request, projection);
        if (mode != "signals-index")
            session.signalIndex = {};
        if (projection.applied)
        {
            const size_t limit = productionRequest(request) ? tua_luau_boundary::maxSnapshotBytes : maxRequestBytes;
            if (request.dump().size() > limit)
                throw std::runtime_error("Projected snapshot exceeds input bound");
            auto projected = resolverFrom(request);
            definitions = request.at("definitions").get<std::string>();
            validateInput("projected:@host", "@host", definitions, true);
            for (const auto& [module, source] : projected.sources)
            {
                auto original = resolver.sources.find(module);
                if (original == resolver.sources.end() || original->second != source)
                    validateInput("projected:" + module, module, source, false);
            }
            resolver = std::move(projected);
            if (blockingPreflight())
            {
                session.validated = std::move(validated);
                response["status"] = "preflight-rejected";
                tua_domain_spike::remapDomainProjection(response, projection);
                return response;
            }
        }
        session.validated = std::move(validated);
        if (cancellation->requested())
        {
            response["status"] = "cancelled";
            return response;
        }

        if (mode == "signals-index" && projection.stats.contains("unqualifiedEvents") &&
            !projection.stats.at("unqualifiedEvents").empty())
        {
            response["status"] = "domain-unqualified";
            tua_domain_spike::remapDomainProjection(response, projection);
            return response;
        }

        changed = changedModules(session.resolver, resolver);
        // Removing a source drops the whole old arena in this bounded prototype,
        // ensuring arbitrarily many rename/delete edits do not retain modules.
        // Ordinary source edits dirty only the upstream dependency closure.
        bool removed = std::any_of(session.resolver.sources.begin(), session.resolver.sources.end(),
            [&](const auto& item) { return !resolver.sources.count(item.first); });
        const bool rebuild = !session.frontend || removed || session.definitions != definitions || session.mode != mode ||
            session.strictness != strictness || session.moduleStrictness != moduleStrictness ||
            session.nativeDomains != nativeDomains || session.hostEnvironment != environment ||
            session.ownedHelpers != ownedHelpers ||
            session.diagnosticPolicy != diagnosticPolicy || session.moduleDiagnosticPolicies != moduleDiagnosticPolicies ||
            session.shadersEnabled != nativeShaders || session.i18nEnabled != nativeI18n;
        if (rebuild)
        {
            session.resetFrontend();
            session.resolver = std::move(resolver);
            session.config.defaultConfig.mode = checkingMode;
            const bool stockRuntime = production && !environment.is_null();
            applyDiagnosticPolicy(session.config.defaultConfig, diagnosticPolicy, stockRuntime);
            session.diagnosticPolicy = diagnosticPolicy;
            session.moduleDiagnosticPolicies = moduleDiagnosticPolicies;
            session.definitions = definitions;
            session.mode = mode;
            session.strictness = strictness;
            session.moduleStrictness = moduleStrictness;
            session.config.modules.clear();
            for (const auto& [name, mode] : moduleStrictness)
            {
                Config config = session.config.defaultConfig;
                config.mode = parseMode(mode);
                session.config.modules.emplace(name, std::move(config));
            }
            for (const auto& [name, policy] : moduleDiagnosticPolicies.items())
            {
                auto [it, _] = session.config.modules.try_emplace(name, session.config.defaultConfig);
                applyDiagnosticPolicy(it->second, policy, stockRuntime);
            }
            session.nativeDomains = nativeDomains;
            session.hostEnvironment = environment;
            session.ownedHelpers = ownedHelpers;
            session.shadersEnabled = nativeShaders;
            session.i18nEnabled = nativeI18n;
            session.frontend = std::make_unique<Frontend>(&session.resolver, &session.config, options);
            auto& frontend = *session.frontend;
            registerBuiltinGlobals(frontend, frontend.globals);
            tua_host::restrictStockGlobals(frontend.globals, environment);
            unfreeze(frontend.globals.globalTypes);
            tua_readonly::registerTypeFunction(frontend.globals);
            if (mode == "signals-index")
                tua_domain_spike::registerSignalConsensus(frontend.globals);
            if (nativeLove)
                tua_love::registerCatalogTypes(frontend.globals, frontend.builtinTypes);
            auto loaded = frontend.loadDefinitionFile(frontend.globals, frontend.globals.globalScope, definitions, "@host", true);
            if (!loaded.success)
            {
                if (loaded.module)
                    for (const auto& error : loaded.module->errors)
                        diagnostics.push_back(diagnostic("@host", "definition", error.location, toString(error)));
                session.resetFrontend();
                response["status"] = "definition-rejected";
                tua_domain_spike::remapDomainProjection(response, projection);
                return response;
            }
            if (nativeEcs)
            {
                unfreeze(frontend.globals.globalTypes);
                tua_ecs_spike::registerHooks(frontend.globals);
            }
            if (nativeStore)
            {
                unfreeze(frontend.globals.globalTypes);
                tua_store::registerHooks(frontend.globals);
            }
            unfreeze(frontend.globals.globalTypes);
            tua_readonly::registerIteratorHooks(frontend.globals);
            tua_readonly::registerReaderHooks(frontend.globals);
            if (stockRuntime)
                tua_stock_require::registerHook(frontend, session.resolver.associatedLuaModules, session.resolver.runtimeRequireEdges);
            session.loveClearNative = nativeLove && tua_love::registerHooks(frontend.globals, frontend.builtinTypes);
            if (nativeLove && production)
                tua_assets::registerHooks(frontend.globals);
            if (nativeGame)
            {
                tua_game::registerHooks(frontend.globals);
                session.gameMathAvailable = production && tua_game_math::registerBindings(frontend.globals);
                if (production) session.vectorFusionType = tua_vector_fusion::registerConstructor(frontend.globals);
                tua_pool::registerHook(frontend.globals);
                if (production) tua_pool::registerLifecycle(frontend.globals);
                tua_save::registerHooks(frontend.globals);
                tua_dialogue::registerHooks(frontend.globals);
                tua_state_machine::registerHooks(frontend.globals);
                tua_behavior::registerHooks(frontend.globals);
                tua_input::registerHooks(frontend.globals);
                tua_audio::registerHooks(frontend.globals, frontend.builtinTypes);
                tua_sprite::registerHooks(frontend.globals, frontend.builtinTypes);
            }
            if (environment.is_null())
                restrictGlobals(frontend.globals);
            else
                tua_host::registerAugmentations(frontend.globals, environment);
            if (!testEnvironment.is_null())
            {
                auto scope = frontend.addEnvironment("tua-busted");
                unfreeze(frontend.globals.globalTypes);
                const auto loaded = frontend.loadDefinitionFile(frontend.globals, scope,
                    testEnvironment.at("definitions").get<std::string>(), "@host-tests", true);
                freeze(frontend.globals.globalTypes);
                if (!loaded.success)
                {
                    if (loaded.module)
                        for (const auto& error : loaded.module->errors)
                            diagnostics.push_back(diagnostic("@host", "definition", error.location,
                                "Busted definitions: " + toString(error)));
                    session.resetFrontend();
                    response["status"] = "definition-rejected";
                    tua_domain_spike::remapDomainProjection(response, projection);
                    return response;
                }
            }
            // A globals allow-list describes dynamic *unknown* host names; never
            // replace the precise generated or upstream types of existing APIs.
            auto preserveKnown = [&](Config& config, const ScopePtr& scope) {
                config.globals.erase(std::remove_if(config.globals.begin(), config.globals.end(), [&](const std::string& name) {
                    return scope->lookup(frontend.globals.globalNames.names->getOrAdd(name.c_str())).has_value();
                }), config.globals.end());
            };
            preserveKnown(session.config.defaultConfig, frontend.globals.globalScope);
            for (auto& [name, config] : session.config.modules)
                preserveKnown(config, session.resolver.testModules.count(name)
                    ? frontend.getEnvironmentScope("tua-busted") : frontend.globals.globalScope);
            for (const auto& name : session.resolver.testModules)
                if (!session.config.modules.count(name))
                {
                    auto config = session.config.defaultConfig;
                    preserveKnown(config, frontend.getEnvironmentScope("tua-busted"));
                    session.config.modules.emplace(name, std::move(config));
                }
        }
        else
        {
#ifdef TUA_LUAU_CHECKED_IMPORT_INTERFACE
            for (const auto& module : changed)
            {
                const auto validated = session.validated.find("authored:" + module);
                const bool incomplete = allowIncomplete && roles.value(module, "authored") == "authored" &&
                    validated != session.validated.end() &&
                    std::any_of(validated->second.syntaxDiagnostics.begin(), validated->second.syntaxDiagnostics.end(),
                        [](const Json& diagnostic) { return diagnostic.at("origin") == "syntax"; });
                if (!incomplete)
                {
                    session.incompleteImportInterfaces.erase(module);
                    continue;
                }
                auto retained = session.incompleteImportInterfaces.find(module);
                if (retained == session.incompleteImportInterfaces.end() || !retained->second.inUse)
                {
                    const auto previousText = session.resolver.sources.find(module);
                    const auto previousSource = session.frontend->getSourceModule(module);
                    const auto previous = session.frontend->moduleResolver.getModule(module);
                    const bool wasRecovered = retained != session.incompleteImportInterfaces.end();
                    if (previousText != session.resolver.sources.end() && previousSource && previous &&
                        previous->type == SourceCode::Module && previous->retainedImportInterfaces.empty() &&
                        (wasRecovered || (previousSource->parseErrors.empty() && previous->errors.empty() &&
                            !incompletePublicInterface(*previous))))
                    {
                        retained = session.incompleteImportInterfaces.insert_or_assign(
                            module, RetainedImportInterface{previous, previousText->second}).first;
                    }
                }
                if (retained != session.incompleteImportInterfaces.end())
                {
                    const auto& original = retained->second.source;
                    const auto& current = resolver.sources.at(module);
                    const auto matching = std::mismatch(original.begin(), original.end(), current.begin(), current.end());
                    retained->second.unchangedPrefix = static_cast<size_t>(matching.first - original.begin());
                }
            }
#endif
            // Existing resolver object stays at the same address; update only its
            // immutable source values and explicit edges, then dirty changed IDs.
            session.resolver = std::move(resolver);
            for (const auto& module : changed)
                session.frontend->markDirty(module);
        }
        auto& frontend = *session.frontend;
        if (mode == "signals-index")
        {
            const auto signalDirty = session.signalContracts.synchronize(
                session.signalIndex, session.projection, authoredEdges, changed, rebuild);
            for (const auto& module : signalDirty)
                if (session.resolver.sources.count(module))
                {
                    frontend.markDirty(module);
                    changed.insert(module);
                }
            if (production)
                session.signalEditor.synchronize(session.signalIndex, changed, rebuild);
            if (rebuild)
            {
                unfreeze(frontend.globals.globalTypes);
                session.signalContracts.attach(frontend);
                freeze(frontend.globals.globalTypes);
            }
        }
        if (nativeShaders)
        {
            const auto assetDirty = session.shaderContracts.synchronize(shaderAssets, session.projection);
            for (const auto& module : assetDirty)
                if (session.resolver.sources.count(module))
                {
                    frontend.markDirty(module);
                    changed.insert(module);
                }
            if (rebuild)
            {
                unfreeze(frontend.globals.globalTypes);
                session.shaderContracts.attach(frontend);
                freeze(frontend.globals.globalTypes);
            }
            metrics["shaderAssetDirtyModules"] = assetDirty;
        }
        if (nativeI18n)
        {
            const auto dirty = session.i18nCatalog.synchronize(i18nCatalog);
            session.i18nCatalog.synchronizeSources(session.resolver.sources, roles, authoredEdges, changed, session.projection);
            for (const auto& module : dirty)
                if (session.resolver.sources.count(module))
                {
                    frontend.markDirty(module);
                    changed.insert(module);
                }
            if (rebuild)
            {
                unfreeze(frontend.globals.globalTypes);
                session.i18nCatalog.attach(frontend);
                freeze(frontend.globals.globalTypes);
            }
            metrics["i18nCatalogDirtyModules"] = dirty;
        }
        // The emitter imports unshadowed module globals without a source
        // require. Give the frontend the same dependency, preserving authored
        // positions and normal reverse invalidation on replacement edits.
        if (!environment.is_null() && environment.contains("runtimeReplacements"))
        {
            const auto& replacements = environment.at("runtimeReplacements");
            session.implicitImports.clear();
            std::vector<ModuleName> inputs;
            for (const auto& [name, _] : session.resolver.sources)
            {
                const auto found = session.validated.find("authored:" + name);
                if (found == session.validated.end() || roles.value(name, "authored") != "authored")
                    continue;
                for (const auto& [global, location] : found->second.replacementUses)
                {
                    const auto& target = replacements.at(global).get_ref<const std::string&>();
                    if (target == name || session.ownedHelpers.count(global) || !session.resolver.sources.count(target))
                        continue;
                    session.implicitImports[name].emplace(global, target);
                    inputs.push_back(name);
                    inputs.push_back(target);
                }
            }
            frontend.parseModules(inputs);
            for (const auto& [name, imports] : session.implicitImports)
            {
                auto& consumer = *frontend.sourceNodes.at(name);
                for (const auto& [global, target] : imports)
                {
                    if (consumer.requireSet.contains(target))
                        continue;
                    consumer.requireSet.insert(target);
                    consumer.requireLocations.emplace_back(target, session.validated.at("authored:" + name).replacementUses.at(global));
                    frontend.sourceNodes.at(target)->dependents.insert(name);
                }
            }
        }
        // Every domain hook is attached by now; none may see a project's value.
        if (rebuild)
            tua_host::releaseOwnedHelpers(frontend.globals, frontend.builtinTypes, session.ownedHelpers);
        metrics["frontendRebuilt"] = rebuild;
        metrics["dirtyModules"] = changed;
        if (production)
        {
            session.preparedPreflight = {
                {"diagnostics", diagnostics},
                {"projectGlobalWrites", response.at("projectGlobalWrites")},
                {"inlineIgnoreComments", response.at("inlineIgnoreComments")},
                {"runtimeOutputEntryBound", runtimeOutputEntryBound}};
            session.preparedReady = true;
        }
    }
    auto& frontend = *session.frontend;
#ifdef TUA_LUAU_CHECKED_IMPORT_INTERFACE
    request.erase("retainedImportPrefixes");
    frontend.options.checkedImportInterface = nullptr;
    if (allowIncomplete && !session.incompleteImportInterfaces.empty())
    {
        frontend.options.checkedImportInterface = [&session](const ModuleName& importer, const ModuleName& target) -> ModulePtr {
            const auto contract = session.incompleteImportInterfaces.find(target);
            if (importer != target && contract != session.incompleteImportInterfaces.end() && contract->second.inUse)
                return contract->second.module;
            return nullptr;
        };
    }
#endif
#ifdef TUA_LUAU_DATAFLOW_OBSERVER
    frontend.options.dataFlowGraphObserver = nullptr;
    if (production)
        frontend.options.dataFlowGraphObserver = [&session, cancellation](const SourceModule& source, const DataFlowGraph& graph) {
            session.initializationReads.erase(source.name);
            const auto authored = session.delta.sources.find(source.name);
            if (cancellation->requested() || !source.parseErrors.empty() ||
                authored == session.delta.sources.end() || authored->second.role != "authored" ||
                !stockLintSeverity(session, source, LintWarning::Code_UninitializedLocal))
                return;
            tua_local_reads::UninitializedReads reads(graph, *cancellation);
            source.root->visit(&reads);
            if (!reads.findings.reads.empty() || reads.findings.limited)
                session.initializationReads.emplace(source.name, std::move(reads.findings));
        };
#endif
    if (!session.resolver.runtimeRequireEdges.empty() || !session.implicitImports.empty())
        frontend.prepareModuleScope = [&session, &frontend, cancellation](const ModuleName& name, const ScopePtr& scope, bool) {
            const auto lookup = [&session](const ModuleName& module) -> const tua_runtime_globals::SourceFacts* {
                const auto found = session.validated.find("authored:" + module);
                return found != session.validated.end() && found->second.syntaxDiagnostics.empty()
                    ? found->second.runtimeGlobals.get() : nullptr;
            };
            session.runtimeGlobalImports.prepare(frontend, name, scope, session.resolver.edges,
                session.resolver.runtimeRequireEdges, lookup, *cancellation);
            if (const auto imports = session.implicitImports.find(name); imports != session.implicitImports.end())
            {
                for (const auto& [global, target] : imports->second)
                {
                    const auto provider = frontend.moduleResolver.getModule(target);
                    const auto type = provider && provider->returnType ? first(provider->returnType) : std::nullopt;
                    const auto symbol = frontend.getSourceModule(name)->names->get(global.c_str());
                    if (symbol.value)
                        scope->bindings.emplace(Symbol(symbol), Binding{type.value_or(frontend.builtinTypes->unknownType)});
                    if (provider)
                        session.runtimeGlobalImports.owners[name].push_back(provider);
                }
            }
        };
    else
        frontend.prepareModuleScope = nullptr;
    frontend.options.cancellationToken = cancellation;
    const std::string entry = request.at("entry");
    if (!session.resolver.sources.count(entry))
        throw std::runtime_error("Entry source unavailable");
    if (nativeLove && production)
        for (auto it = session.assetLoaders.begin(); it != session.assetLoaders.end();)
            if (!session.resolver.sources.count(it->first))
                it = session.assetLoaders.erase(it);
            else
                ++it;
    const bool inspectRequested = production && std::any_of(request.at("queries").begin(), request.at("queries").end(),
        [](const Json& query) { return query.value("operation", std::string{}) == "inspect"; });
    if (production)
        for (auto* cache : {&session.gameInspections, &session.gameMathUses, &session.vectorFusions,
                 &session.loveCallbackOrder, &session.documentGuidance})
            for (auto it = cache->begin(); it != cache->end();)
                if (!session.resolver.sources.count(it->first))
                    it = cache->erase(it);
                else
                    ++it;
    session.documentAnnotations.retain(session.resolver.sources);
    for (auto it = session.typeUsage.begin(); it != session.typeUsage.end();)
        if (!session.resolver.sources.count(it->first))
            it = session.typeUsage.erase(it);
        else
            ++it;
    for (auto it = session.initializationReads.begin(); it != session.initializationReads.end();)
        if (!session.resolver.sources.count(it->first))
            it = session.initializationReads.erase(it);
        else
            ++it;
    if (production)
        for (auto it = session.vectorLengths.begin(); it != session.vectorLengths.end();)
            if (!session.resolver.sources.count(it->first)) it = session.vectorLengths.erase(it);
            else ++it;
    for (auto it = session.jitGuidance.begin(); it != session.jitGuidance.end();)
        if (!session.resolver.sources.count(it->first))
            it = session.jitGuidance.erase(it);
        else
            ++it;
    const bool assetProjectRequested = production && std::any_of(request.at("queries").begin(), request.at("queries").end(),
        [](const Json& query) { return query.value("operation", std::string{}) == "asset-project"; });
    if (production && (nativeLove || assetProjectRequested) && session.assetProjectRevision != revision)
    {
        tua_assets::AssetRoots roots;
        session.assetSourceCoverageComplete = true;
        for (const auto& [name, _] : session.resolver.sources)
        {
            const auto found = session.validated.find("authored:" + name);
            if (found == session.validated.end())
                continue; // analysis-only projected helper
            const auto role = roles.value(name, std::string("authored"));
            if ((role != "authored" && role != "host-interface") || (role == "authored" && !found->second.syntaxDiagnostics.empty()))
                session.assetSourceCoverageComplete = false;
            if (found->second.resourceRoot)
                session.assetSourceCoverageComplete = false;
            if (nativeLove && found->second.assetRoot)
                roots.insert(name);
        }
        session.assetProjectModules = tua_assets::assetCandidateClosure(roots, authoredEdges, roles);
        session.assetProjectRevision = revision;
    }
    const auto audioConstructor = nativeGame ? tua_ecs_spike::lookupHostBinding(frontend.globals, "audioSystem") : std::nullopt;
    const bool audioGraphAvailable = production && audioConstructor && tua_audio::constructorHook(*audioConstructor);
    const auto spriteConstructor = nativeGame ? tua_ecs_spike::lookupHostBinding(frontend.globals, "spriteSheet") : std::nullopt;
    const bool spriteAvailable = production && spriteConstructor && tua_sprite::constructorHook(*spriteConstructor);
    if (spriteAvailable)
        for (auto* cache : {&session.spriteConstructions, &session.spritePreviews, &session.spriteNameUses})
            for (auto it = cache->begin(); it != cache->end();)
                if (!session.resolver.sources.count(it->first))
                    it = cache->erase(it);
                else
                    ++it;
    const bool poolGraphAvailable = production && nativeGame &&
        bool(tua_ecs_spike::lookupHostBinding(frontend.globals, "objectPool"));
    const bool ecsGraphAvailable = production && nativeEcs;
    if (poolGraphAvailable)
        session.poolGraph.synchronize(session.resolver.sources, changed, projection);
    if (ecsGraphAvailable)
        session.ecsGraph.synchronize(session.resolver.sources, changed, projection);
    if (audioGraphAvailable)
        session.audioGraph.synchronize(session.resolver.sources, roles, changed, session.projection);
    options.customModuleCheck = [&](const SourceModule& source, const Module& module) {
        metrics["checkedModules"].push_back(source.name);
#ifdef TUA_LUAU_CHECKED_IMPORT_INTERFACE
        if (const auto contract = session.incompleteImportInterfaces.find(source.name);
            contract != session.incompleteImportInterfaces.end())
            contract->second.inUse = !source.parseErrors.empty() && incompletePublicInterface(module);
        if (!module.retainedImportInterfaces.empty())
        {
            auto names = Json::array();
            for (const auto& contract : module.retainedImportInterfaces)
                names.push_back(contract->name);
            metrics["checkedRetainedImportInterfaces"][source.name] = std::move(names);
        }
#endif
        if (production)
        {
            session.gameInspections.erase(source.name);
            session.gameMathUses.erase(source.name);
            session.vectorFusions.erase(source.name);
            session.vectorLengths.erase(source.name);
            session.documentGuidance.erase(source.name);
            session.runtimeTypeFindings.erase(source.name);
            session.typeUsage.erase(source.name);
            session.valueImportBindings.erase(source.name);
            if (const auto text = session.resolver.sources.find(source.name); text != session.resolver.sources.end())
            {
                const auto role = roles.value(source.name, "authored");
                if (role == "authored" || role == "luacats-interface")
                    session.documentAnnotations.update(source, text->second);
                else
                    session.documentAnnotations.erase(source.name);
            }
            if (!session.hostEnvironment.is_null() && roles.value(source.name, "authored") == "authored")
            {
                const auto validated = session.validated.find("authored:" + source.name);
                if (validated != session.validated.end() && validated->second.runtimeTypeCalls &&
                    stockLintSeverity(session, source, LintWarning::Code_UnknownType))
                {
                    const auto object = nativeLove ? frontend.globals.globalScope->lookupType("Object") : std::nullopt;
                    auto findings = tua_runtime_type::capture(source, module,
                        object ? get<ExternType>(follow(object->type)) : nullptr);
                    if (!findings.empty())
                        session.runtimeTypeFindings.emplace(source.name, std::move(findings));
                }
            }
        }
        if (audioGraphAvailable)
            session.audioGraph.invalidate(source.name);
        if (poolGraphAvailable)
            session.poolGraph.invalidate(source.name);
        if (ecsGraphAvailable)
            session.ecsGraph.invalidate(source.name);
        if (nativeShaders && !cancellation->requested())
            session.shaderContracts.capture(source, module);
        if (nativeI18n && !cancellation->requested())
            session.i18nCatalog.captureModule(source, module);
        if (nativeLove && production && !cancellation->requested())
            session.assetLoaders[source.name] = tua_assets::capture(source, module);
        if (spriteAvailable && !cancellation->requested())
        {
            session.spriteConstructions[source.name] = tua_sprite::constructionFacts(source, module);
            auto previews = tua_sprite::previewFacts(source, module);
            if (nativeLove && production)
                for (auto& loader : tua_sprite::imageLoaders(previews))
                    session.assetLoaders[source.name].push_back(std::move(loader));
            session.spritePreviews[source.name] = std::move(previews);
            session.spriteNameUses[source.name] = tua_sprite::nameUses(source, module);
        }
        if (mode == "signals-index" && production && !cancellation->requested())
            session.signalEditor.capture(session.signalIndex, session.projection, source, module, frontend.builtinTypes,
                [&](TypeId type, const std::string& method) { return session.signalContracts.editorMethod(type, method); });
    };
    const bool readsCheckedEntry = reusePrepared && !frontend.isDirty(entry) &&
        (mode != "signals-index" || !session.signalContracts.hasEvents());
    auto checked = mode == "signals-index"
        ? session.signalContracts.check(frontend, entry, options, projection, metrics)
        : frontend.check(entry, options);
    if (cancellation->requested())
    {
        // Upstream only read cached check results. No partial check or domain
        // capture needs repair when the editor supersedes this request.
        if (!readsCheckedEntry)
            session.resetFrontend();
        response["status"] = "cancelled";
        return response;
    }
    if (!checked.timeoutHits.empty())
    {
        session.resetFrontend();
        response["status"] = "timeout";
        return response;
    }
    if (mode == "signals-index" && projection.stats.contains("unqualifiedEvents") &&
        !projection.stats.at("unqualifiedEvents").empty())
    {
        response["status"] = "domain-unqualified";
        tua_domain_spike::remapDomainProjection(response, projection);
        return response;
    }
    // Explicit cross-module reference/rename requests may need importers
    // outside the entry's dependency closure. Check only the exact reverse
    // require closure of qualified declaration identities, never for hover,
    // completion or ordinary diagnostics. The same retained Frontend and
    // host Signal contract lifecycle own these incremental checks.
    // Signal event names are domain-owned identities, not ordinary string
    // symbol references. Only positional domain queries request event facts;
    // the explicit graph request may lazily check all dirty event modules.
    std::set<ModuleName> signalTargets;
    std::set<std::string> signalQueries;
    bool signalFactsRequested = false;
    if (mode == "signals-index" && production)
        for (const auto& query : request.at("queries"))
        {
            const auto operation = query.value("operation", std::string{});
            if (operation == "signal-graph")
            {
                signalFactsRequested = true;
                const auto graphModules = session.signalEditor.eventModules(session.signalIndex);
                signalTargets.insert(graphModules.begin(), graphModules.end());
                continue;
            }
            Position position(query.at("line"), query.at("column"));
            if (projection.applied)
                if (auto source = projection.modules.find(entry); source != projection.modules.end())
                    position = tua_domain_spike::signal_editor::originalPosition(source->second, position);
            if (!session.signalEditor.hasContext(session.signalIndex, entry, position))
                continue;
            signalFactsRequested = true;
            signalQueries.insert(query.at("id").get<std::string>());
            if (!query.value("complete", false))
            {
                const auto related = session.signalEditor.relatedModules(session.signalIndex, entry, position);
                signalTargets.insert(related.begin(), related.end());
            }
        }
    std::set<ModuleName> referenceTargets;
    if (productionRequest(request))
    {
        auto entryModule = frontend.moduleResolver.getModule(entry);
        auto entrySource = frontend.getSourceModule(entry);
        if (entryModule && entrySource)
            for (const auto& query : request.at("queries"))
            {
                const auto operation = query.value("operation", std::string{});
                if (operation == "type-imports" || operation == "value-imports")
                {
                    for (const auto& candidate : query.at("importCandidates"))
                    {
                        const auto target = candidate.at("module").get<std::string>();
                        if (target == entry || !request.at("sources").contains(target) ||
                            request.value("sourceRoles", Json::object()).value(target, "authored") != "authored")
                            throw std::runtime_error("Import candidate is outside the authored project snapshot");
                        referenceTargets.insert(target);
                    }
                    if (referenceTargets.size() > tua_editor::maxReferenceModules)
                        throw std::runtime_error("Aggregate editor contract scope exceeds bound");
                    continue;
                }
                if (signalQueries.count(query.at("id").get<std::string>()))
                    continue;
                if (operation != "references" && operation != "rename" && operation != "call-hierarchy-incoming" &&
                    operation != "implementation")
                    continue;
                const Position position(query.at("line"), query.at("column"));
                if (operation == "call-hierarchy-incoming")
                {
                    auto callers = tua_editor::callHierarchyCheckTargets(frontend, *entryModule, *entrySource, position, request, cancellation);
                    referenceTargets.insert(callers.begin(), callers.end());
                }
                else if (operation == "implementation")
                {
                    if (auto method = tua_editor::selectedStructuralMethod(frontend, *entryModule, *entrySource, entry, position, request))
                        if (auto targets = tua_editor::propertyReferenceModules(method->origin, request))
                            referenceTargets.insert(targets->begin(), targets->end());
                }
                else
                {
                    auto aliases = tua_editor::typeReferenceCheckTargets(frontend, *entryModule, *entrySource, entry, position, request);
                    auto properties = tua_editor::propertyReferenceCheckTargets(*entryModule, *entrySource, entry, position, request);
                    referenceTargets.insert(aliases.begin(), aliases.end());
                    referenceTargets.insert(properties.begin(), properties.end());
                    if (operation == "references")
                    {
                        auto functions = tua_editor::functionReferenceCheckTargets(frontend, *entryModule, *entrySource, position, request, cancellation);
                        referenceTargets.insert(functions.begin(), functions.end());
                    }
                }
                if (referenceTargets.size() > tua_editor::maxReferenceModules)
                    throw std::runtime_error("Aggregate editor reverse-reference scope exceeds bound");
            }
    }
    if (!signalTargets.empty())
    {
        metrics["editorSignalModules"] = signalTargets;
        referenceTargets.insert(signalTargets.begin(), signalTargets.end());
    }
    const bool audioGraphRequested = production && std::any_of(request.at("queries").begin(), request.at("queries").end(),
        [](const Json& query) { return query.value("operation", std::string{}) == "audio-graph"; });
    std::set<ModuleName> audioGraphTargets;
    if (audioGraphRequested && audioGraphAvailable)
    {
        audioGraphTargets = session.audioGraph.targets(session.resolver.edges, roles);
        referenceTargets.insert(audioGraphTargets.begin(), audioGraphTargets.end());
    }
    const bool poolGraphRequested = production && std::any_of(request.at("queries").begin(), request.at("queries").end(),
        [](const Json& query) { return query.value("operation", std::string{}) == "object-pool-graph"; });
    const bool ecsGraphRequested = production && std::any_of(request.at("queries").begin(), request.at("queries").end(),
        [](const Json& query) { return query.value("operation", std::string{}) == "ecs-graph"; });
    std::set<ModuleName> poolGraphTargets, ecsGraphTargets;
    if (poolGraphRequested && poolGraphAvailable)
    {
        poolGraphTargets = session.poolGraph.targets(session.resolver.edges, roles);
        referenceTargets.insert(poolGraphTargets.begin(), poolGraphTargets.end());
    }
    if (ecsGraphRequested && ecsGraphAvailable)
    {
        ecsGraphTargets = session.ecsGraph.targets(session.resolver.edges, roles);
        referenceTargets.insert(ecsGraphTargets.begin(), ecsGraphTargets.end());
    }
    const bool i18nUsesRequested = production && std::any_of(request.at("queries").begin(), request.at("queries").end(),
        [](const Json& query) { return query.value("operation", std::string{}) == "i18n-uses"; });
    if (i18nUsesRequested && nativeI18n)
        referenceTargets.insert(session.i18nCatalog.targets.begin(), session.i18nCatalog.targets.end());
    if (assetProjectRequested)
    {
        size_t remaining = tua_assets::kAssetProjectCheckChunk;
        metrics["assetProjectModules"] = session.assetProjectModules;
        for (const auto& module : session.assetProjectModules)
            if (remaining && frontend.isDirty(module))
            {
                referenceTargets.insert(module);
                --remaining;
            }
    }
    if (!referenceTargets.empty())
    {
        referenceTargets.insert(entry);
        metrics["editorReferenceModules"] = referenceTargets;
        const double deadline = TimeTrace::getClock() + 2.0;
        auto mergeSignalMetrics = [&](const Json& extra) {
            for (const char* key : {"signalContractModules", "signalContractProducerModules"})
                if (extra.contains(key))
                {
                    auto names = metrics.value(key, Json::array()).get<std::set<std::string>>();
                    auto other = extra.at(key).get<std::set<std::string>>();
                    names.insert(other.begin(), other.end());
                    metrics[key] = names;
                }
            if (extra.contains("signalContractRounds"))
                metrics["signalContractRounds"] = metrics.value("signalContractRounds", size_t(0)) +
                    extra.at("signalContractRounds").get<size_t>();
            // These counters describe the same retained contract lifecycle;
            // its latest values already include earlier target work.
            for (const char* key : {"signalContractCaptures", "signalContractChanges", "signalContractResets"})
                if (extra.contains(key))
                    metrics[key] = extra.at(key);
        };
        bool stable = false;
        // A newly checked importer can change a connected Signal contract
        // and dirty an earlier module. Stabilize this bounded explicit
        // target set before exporting any reference/rename location facts.
        for (size_t round = 0; round < 8 && !stable; ++round)
        {
            for (const auto& target : referenceTargets)
            {
                if (cancellation->requested())
                {
                    session.resetFrontend();
                    response["status"] = "cancelled";
                    return response;
                }
                if (TimeTrace::getClock() >= deadline)
                {
                    session.resetFrontend();
                    response["status"] = "timeout";
                    return response;
                }
                if (!frontend.isDirty(target) && frontend.moduleResolver.getModule(target) && frontend.getSourceModule(target))
                    continue;
                FrontendOptions referenceOptions = options;
                referenceOptions.moduleTimeLimitSec = std::min(options.moduleTimeLimitSec.value_or(2.0), deadline - TimeTrace::getClock());
                Json extraMetrics = Json::object();
                auto related = mode == "signals-index"
                    ? session.signalContracts.check(frontend, target, referenceOptions, projection, extraMetrics)
                    : frontend.check(target, referenceOptions);
                mergeSignalMetrics(extraMetrics);
                if (cancellation->requested())
                {
                    session.resetFrontend();
                    response["status"] = "cancelled";
                    return response;
                }
                if (!related.timeoutHits.empty())
                {
                    session.resetFrontend();
                    response["status"] = "timeout";
                    return response;
                }
                if (mode == "signals-index" && projection.stats.contains("unqualifiedEvents") &&
                    !projection.stats.at("unqualifiedEvents").empty())
                {
                    response["status"] = "domain-unqualified";
                    tua_domain_spike::remapDomainProjection(response, projection);
                    return response;
                }
            }
            stable = std::none_of(referenceTargets.begin(), referenceTargets.end(),
                [&](const auto& target) { return frontend.isDirty(target); });
        }
        if (!stable)
        {
            session.resetFrontend();
            response["status"] = "timeout";
            return response;
        }
        for (const char* key : {"inferredConflicts", "unqualifiedEvents"})
            if (projection.stats.contains(key))
            {
                auto& events = projection.stats[key];
                Json unique = Json::array();
                for (const auto& item : events)
                    if (std::find(unique.begin(), unique.end(), item) == unique.end())
                        unique.push_back(item);
                events = std::move(unique);
            }
    }
#ifdef TUA_LUAU_CHECKED_IMPORT_INTERFACE
    if (allowIncomplete)
        for (const auto& [name, contract] : session.incompleteImportInterfaces)
            if (contract.inUse)
                request["retainedImportPrefixes"][name] = contract.unchangedPrefix;
#endif
    // Upstream has finished its final checker pass. Re-attach exact native
    // expectations only in freshly checked modules; also retain diagnostic
    // ownership for upstream secondary errors that omit moduleName.
    // Warm queries reuse these retained facts without another graph walk.
    if (production)
        metrics["attributedDiagnostics"] = 0;
    const auto jitPolicy = session.diagnosticPolicy.find("jitHints");
    const bool jitTableShape = production && jitPolicy != session.diagnosticPolicy.end() && jitPolicy->value("tableShapeDrift", false);
    const bool jitHotLoop = production && jitPolicy != session.diagnosticPolicy.end() && jitPolicy->value("hotLoopHints", false);
    const bool loveOrder = production && nativeLove && session.diagnosticPolicy.value("loveCallbackOrder", false);
    const bool documentGuidance = production && session.documentAnnotations.hasGuidance() &&
        session.diagnosticPolicy.value("documentGuidance", false);
    const bool unusedTypeAliases = production && session.diagnosticPolicy.value("unusedTypeAliases", false);
    if (production || nativeEcs || nativeStore || session.loveClearNative || nativeGame)
    {
        if (nativeEcs)
            metrics["restoredNativeExpectations"] = Json::object();
        if (session.loveClearNative)
            metrics["checkedLoveClearCalls"] = Json::object();
        if (nativeGame)
            metrics["checkedGameCalls"] = Json::object();
        const auto freshlyChecked = metrics.at("checkedModules").get<std::set<std::string>>();
        for (const auto& name : freshlyChecked)
        {
            if (cancellation->requested())
            {
                session.resetFrontend();
                response["status"] = "cancelled";
                return response;
            }
            auto checkedModule = frontend.moduleResolver.getModule(name);
            const auto* checkedSource = frontend.getSourceModule(name);
            if (!checkedModule || !checkedSource)
                throw std::runtime_error("Missing freshly checked native module");
            if (production && (nativeEcs || unusedTypeAliases) && roles.value(name, "authored") == "authored")
            {
                auto facts = tua_editor::checkedTypeUsage(*checkedSource, *checkedModule, unusedTypeAliases, *cancellation);
                if (!facts.usedImports.empty() || !facts.unusedAliases.empty())
                    session.typeUsage.emplace(name, std::move(facts));
            }
            if (loveOrder && roles.value(name, "authored") == "authored")
            {
                auto findings = Json::array();
                for (const auto& [location, message] : tua_love::callbackOrder(*checkedSource->root))
                {
                    auto item = diagnostic(name, "lint", location, message);
                    item["code"] = "TuaLoveCallbackOrder";
                    item["severity"] = "warning";
                    findings.push_back(std::move(item));
                }
                if (findings.empty())
                    session.loveCallbackOrder.erase(name);
                else
                    session.loveCallbackOrder.insert_or_assign(name, std::move(findings));
            }
            if ((jitTableShape || jitHotLoop) && roles.value(name, "authored") == "authored")
            {
                tua_jit::Guidance guidance(*checkedModule, jitTableShape, jitHotLoop, *cancellation);
                checkedSource->root->visit(&guidance);
                session.jitGuidance.insert_or_assign(name, std::move(guidance.findings));
            }
            if (documentGuidance && roles.value(name, "authored") == "authored")
            {
                tua_doc::Guidance guidance(*checkedModule, session.documentAnnotations, *cancellation);
                checkedSource->root->visit(&guidance);
                if (!guidance.findings.empty())
                {
                    auto findings = Json::array();
                    for (const auto& finding : guidance.findings)
                    {
                        auto item = diagnostic(name, "lint", finding.location, finding.message);
                        item["code"] = finding.rule == tua_doc::Rule::Deprecated ? "TuaDocumentDeprecated" : "TuaDocumentMustUse";
                        item["severity"] = "warning";
                        findings.push_back(std::move(item));
                    }
                    session.documentGuidance.insert_or_assign(name, std::move(findings));
                }
            }
            session.dialogueRegistryFacts.erase(name);
            // Readonly is a language-level trusted type function. Its
            // checked indexer mutation facts share the existing retained
            // module diagnostics, independently of game-helper selection.
            if (production || nativeGame)
                for (const auto& error : tua_readonly::writes(*checkedSource, *checkedModule, frontend.globals))
                    if (std::find(checkedModule->errors.begin(), checkedModule->errors.end(), error) == checkedModule->errors.end())
                        checkedModule->errors.push_back(error);
            if (nativeEcs)
                metrics["restoredNativeExpectations"][name] = tua_ecs_spike::restoreExpectedTypes(*checkedSource, *checkedModule);
            if (nativeStore)
                tua_store::restoreExpectedTypes(*checkedSource, *checkedModule);
            if (production && nativeLove && roles.value(name, "authored") == "authored")
            {
                tua_love::checkCallbackDeclarations(*checkedSource, *checkedModule, frontend.globals, frontend.builtinTypes, *cancellation);
                tua_love::checkDotMethodCalls(*checkedModule, *cancellation);
            }
            if (session.loveClearNative)
                metrics["checkedLoveClearCalls"][name] = tua_love::checkOverloadedCalls(*checkedSource, *checkedModule, frontend.builtinTypes);
            if (nativeGame)
            {
                metrics["checkedGameCalls"][name] = tua_game::checkNativeCalls(*checkedSource, *checkedModule, frontend.builtinTypes);
                metrics["restoredStateMachineExpectations"][name] = tua_state_machine::restoreExpectedTypes(*checkedSource, *checkedModule);
                tua_behavior::restoreExpectedTypes(*checkedSource, *checkedModule);
                tua_input::restoreExpectedTypes(*checkedSource, *checkedModule);
                tua_audio::restoreExpectedTypes(*checkedSource, *checkedModule, frontend.builtinTypes);
                tua_sprite::restoreExpectedTypes(*checkedSource, *checkedModule);
                auto& dialogueErrors = session.dialogueErrors[name];
                dialogueErrors.clear();
                if (roles.value(name, "authored") == "dialogue-interface")
                {
                    auto facts = tua_dialogue::documentContractFacts(*checkedSource, *checkedModule, frontend.builtinTypes, cancellation);
                    dialogueErrors.insert(dialogueErrors.end(), facts.errors.begin(), facts.errors.end());
                    session.dialogueContracts[name] = {{"contextFields", std::move(facts.contextFields)},
                        {"events", std::move(facts.events)}, {"actions", std::move(facts.actions)}, {"origins", std::move(facts.origins)}};
                }
                else
                {
                    session.dialogueContracts.erase(name);
                    auto errors = tua_dialogue::programmaticDocumentDiagnostics(*checkedSource, *checkedModule, frontend.builtinTypes, cancellation);
                    dialogueErrors.insert(dialogueErrors.end(), errors.begin(), errors.end());
                }
                for (const auto& error : dialogueErrors)
                    if (std::find(checkedModule->errors.begin(), checkedModule->errors.end(), error) == checkedModule->errors.end())
                        checkedModule->errors.push_back(error);
            }
            if (production)
            {
                // TypeChecker2 can construct ExtraInformation{Available
                // overloads...} without moduleName. The owning Module's
                // error list is authoritative; never guess the requested
                // entry or attribute an error from some other module.
                for (auto& error : checkedModule->errors)
                    if (error.moduleName.empty())
                    {
                        error.moduleName = checkedSource->name;
                        metrics["attributedDiagnostics"] = metrics["attributedDiagnostics"].get<size_t>() + 1;
                    }
            }
        }
    }
    // Frontend::check returns only newly checked modules on a dirty build.
    // Reuse the upstream accumulated diagnostics to include cached dependency
    // errors too, rather than dropping them on an unrelated importer edit.
    auto accumulated = frontend.getCheckResult(entry, true);
    if (!accumulated)
        throw std::runtime_error("Missing accumulated upstream check result");
    if (metrics.contains("signalContractProducerModules"))
        for (const auto& producer : metrics.at("signalContractProducerModules"))
            if (const auto result = frontend.getCheckResult(producer.get<std::string>(), true))
                for (const auto& error : result->errors)
                    if (std::find(accumulated->errors.begin(), accumulated->errors.end(), error) == accumulated->errors.end())
                        accumulated->errors.push_back(error);
    for (const auto& error : accumulated->errors)
    {
        if (production && !get<SyntaxError>(error) &&
            !session.config.getConfig(error.moduleName, {}).typeErrors)
            continue;
        if (production && recoveredPropertyDiagnostic(frontend, error))
            continue;
        const auto domainFinding = tua_domain_diagnostics::finding(error);
        // Typed resource errors name the members and directories a user can
        // write, instead of printing the whole directory type.
        const auto resourceFinding =
            !domainFinding && production ? tua_assets::resourceFinding(frontend, error) : std::nullopt;
        auto item = domainFinding
            ? diagnostic(error.moduleName, "domain", error.location, std::string(domainFinding->message))
            : resourceFinding
            ? diagnostic(error.moduleName, "domain", error.location, *resourceFinding)
            : diagnostic(error.moduleName, get<SyntaxError>(error) ? "syntax" : "type", error.location,
                production && mode == "signals-index"
                    ? tua_domain_spike::signal_editor::publicDiagnostic(error, frontend, projection, session.signalEditor)
                    : toString(error));
        if (resourceFinding)
            item["code"] = tua_assets::resourceCode;
        if (domainFinding)
        {
            item["code"] = domainFinding->code;
            if (domainFinding->code == "TuaLoveUnknownCallback")
                item["severity"] = "warning";
            if (domainFinding->code == "TuaLoveDotMethod")
            {
                item["origin"] = "lint";
                item["severity"] = "warning";
            }
        }
        if (get<ExplicitFunctionAnnotationRecommended>(error))
            item["code"] = "ExplicitFunctionAnnotationRecommended";
        if (get<UnknownRequire>(error))
            item["code"] = "UnknownRequire";
        if (auto domain = session.dialogueErrors.find(error.moduleName); domain != session.dialogueErrors.end() &&
            std::find(domain->second.begin(), domain->second.end(), error) != domain->second.end())
        {
            item["origin"] = "domain";
            item["code"] = "TL5012";
        }
        if (get<SyntaxError>(error) && std::find(diagnostics.begin(), diagnostics.end(), item) != diagnostics.end())
            continue;
        if (production && get<ExtraInformation>(error))
            item["severity"] = "info";
        if (production && (get<TypeMismatch>(error) || get<MissingProperties>(error)))
        {
            auto related = tua_editor::structuralDiagnosticOrigins(frontend, error, projection, request);
            if (!related.empty())
                item["related"] = std::move(related);
        }
        diagnostics.push_back(std::move(item));
    }
    if (production)
    {
        // Upstream owns lint filtering (including --!nolint) and fatal
        // classification. Publish the entry's retained exact lint facts.
        const auto usage = session.typeUsage.find(entry);
        const auto lintSource = frontend.getSourceModule(entry);
        const auto initialization = session.initializationReads.find(entry);
        const auto assignmentLints = authoredDiagnosticPolicy(session, entry).value("assignmentLints", std::string{});
        auto addLint = [&](const LintWarning& lint, const char* severity) {
            if (lintSource && recoveredSyntaxLint(*lintSource, lint))
                return;
            if (lint.code == LintWarning::Code_ImportUnused && usage != session.typeUsage.end() &&
                usage->second.usedImports.count(lint.location.begin))
                return;
            const char* code = LintWarning::getName(lint.code);
            if (lint.code == LintWarning::Code_UnbalancedAssignment && lintSource)
            {
                // The pinned linter uses one code for both statement kinds.
                // Use its exact source location to honor the two Tua options.
                const auto ancestry = findAstAncestryOfPosition(*lintSource, lint.location.begin, true);
                for (auto it = ancestry.rbegin(); it != ancestry.rend(); ++it)
                {
                    if ((*it)->location != lint.location)
                        continue;
                    if ((*it)->is<AstStatLocal>())
                    {
                        if (assignmentLints == "assignments")
                            return;
                        code = "TuaUnbalancedLocalDeclaration";
                        break;
                    }
                    if ((*it)->is<AstStatAssign>())
                    {
                        if (assignmentLints == "declarations")
                            return;
                        break;
                    }
                }
            }
            auto item = diagnostic(entry, "lint", lint.location, lint.text);
            item["code"] = code;
            item["severity"] = severity;
            diagnostics.push_back(std::move(item));
        };
        for (const auto& lint : accumulated->lintResult.errors)
            addLint(lint, "error");
        for (const auto& lint : accumulated->lintResult.warnings)
            addLint(lint, "warning");
        if (lintSource && initialization != session.initializationReads.end())
            if (const char* severity = stockLintSeverity(session, *lintSource, LintWarning::Code_UninitializedLocal))
            {
                std::optional<tua_editor::IndexedEditorSource> sourceView;
                if (const auto mapped = projection.modules.find(entry); projection.applied && mapped != projection.modules.end())
                    sourceView.emplace(session.resolver.sources.at(entry), &mapped->second);
                for (const auto& finding : initialization->second.reads)
                {
                    const auto declaration = sourceView ? sourceView->exact(finding.declaration) : std::optional{finding.declaration};
                    if (!declaration || (sourceView && !sourceView->exact(finding.use)))
                        continue;
                    auto item = diagnostic(entry, "lint", finding.use,
                        "local `" + finding.name + "` defined at line " + std::to_string(declaration->begin.line + 1) +
                            " may be read before it is initialized; initialize with `nil` to silence");
                    item["code"] = "UninitializedLocal";
                    item["severity"] = severity;
                    diagnostics.push_back(std::move(item));
                }
                if (initialization->second.limited)
                {
                    auto item = diagnostic(entry, "lint", Location{}, "Uninitialized local diagnostics exceeded the per-file limit");
                    item["code"] = "TuaSourceLintLimit";
                    item["severity"] = severity;
                    diagnostics.push_back(std::move(item));
                }
            }
        if (!session.hostEnvironment.is_null() && roles.value(entry, "authored") == "authored")
        {
            const auto source = frontend.getSourceModule(entry);
            if (source)
            {
                const auto validated = session.validated.find("authored:" + entry);
                const auto& policy = authoredDiagnosticPolicy(session, entry);
                if (validated != session.validated.end() && validated->second.directGlobalWrites)
                {
                    const char* severity = stockLintSeverity(session, *source, LintWarning::Code_BuiltinGlobalWrite);
                    const auto functionUnused = stockLintSeverity(session, *source, LintWarning::Code_FunctionUnused);
                    if (severity || functionUnused || policy.value("unscopedGlobalWrites", false))
                    {
                        Json writes = Json::array();
                        for (const auto& write : *validated->second.directGlobalWrites)
                            writes.push_back({{"name", write.name}, {"span", span(write.location)}, {"moduleScope", write.moduleScope}});
                        response["stockGlobalWrites"] = std::move(writes);
                        if (severity)
                            response["stockBuiltinWriteSeverity"] = severity;
                    }
                }
                if (validated != session.validated.end() && validated->second.stockStringCalls)
                    if (const char* severity = stockLintSeverity(session, *source, LintWarning::Code_FormatString))
                    {
                        response["stockStringCalls"] = tua_stock_string::publish(
                            *validated->second.stockStringCalls, response.at("projectGlobalWrites"),
                            [](const Location& loc) { return span(loc); });
                        response["stockStringSeverity"] = severity;
                    }
                if (const auto found = session.runtimeTypeFindings.find(entry); found != session.runtimeTypeFindings.end())
                {
                    const auto globals = policy.find("globals");
                    const bool replacedType = tua_stock_string::hasWrite(response.at("projectGlobalWrites"), "type") ||
                        (globals != policy.end() && std::find(globals->begin(), globals->end(), "type") != globals->end());
                    const char* severity = stockLintSeverity(session, *source, LintWarning::Code_UnknownType);
                    for (const auto& finding : found->second)
                        if (severity && (finding.loveObject || !replacedType))
                        {
                            auto item = diagnostic(entry, "lint", finding.location, "");
                            // The literal may contain arbitrary stock Lua bytes.
                            item["message"] = Json::parse(Json(finding.name).dump(-1, ' ', false, Json::error_handler_t::replace));
                            item["code"] = finding.loveObject ? "TuaLoveTypeName" : "TuaLuaTypeName";
                            item["severity"] = severity;
                            diagnostics.push_back(std::move(item));
                        }
                }
            }
        }
        if (usage != session.typeUsage.end())
            for (const auto& [location, name] : usage->second.unusedAliases)
            {
                auto item = diagnostic(entry, "lint", location, "type `" + name + "` is never used; prefix with `_` to silence");
                item["code"] = "TuaTypeUnused";
                item["severity"] = "warning";
                diagnostics.push_back(std::move(item));
            }
        if (const auto order = session.loveCallbackOrder.find(entry); order != session.loveCallbackOrder.end())
            for (const auto& item : order->second)
                diagnostics.push_back(item);
        if (const auto guidance = session.documentGuidance.find(entry); guidance != session.documentGuidance.end())
            for (const auto& item : guidance->second)
                diagnostics.push_back(item);
        if (const auto guidance = session.jitGuidance.find(entry); guidance != session.jitGuidance.end())
            for (const auto& finding : guidance->second)
            {
                const bool tableShape = finding.rule == tua_jit::Rule::TableShape;
                auto item = diagnostic(entry, "lint", finding.location, finding.message);
                item["code"] = tableShape ? "TuaJitTableShape" : "TuaJitHotLoop";
                item["severity"] = tableShape ? "warning" : "hint";
                diagnostics.push_back(std::move(item));
            }
    }
    if (nativeShaders)
    {
        // Facts are retained per actually checked module and survive warm
        // requests. Publish exact entry facts; callers check each admitted
        // module in the common project inventory.
        for (const auto& item : session.shaderContracts.diagnosticsFor({entry}))
            diagnostics.push_back(item);
        response["shaderSends"] = session.shaderContracts.sends(entry);
        response["shaderLoaders"] = session.shaderContracts.loaders(entry);
        if (production && (request.at("queries").empty() || assetProjectRequested))
        {
            // Only retained, clean authored modules have current checked
            // loader facts. Explicit asset project work is bounded above.
            auto projectLoaders = Json::object();
            for (const auto& [name, facts] : session.shaderContracts.retained)
                if (roles.value(name, "authored") == "authored" && !frontend.isDirty(name)
                    && !facts.loaders.empty())
                    projectLoaders[name] = facts.loaders;
            response["shaderProjectLoaders"] = std::move(projectLoaders);
        }
        metrics["shaderConstructorCalls"] = session.shaderContracts.calls;
        metrics["shaderHandlesCreated"] = session.shaderContracts.created;
    }
    if (nativeLove && production)
    {
        auto facts = session.assetLoaders.find(entry);
        response["assetLoaders"] = facts == session.assetLoaders.end() ? Json::array() : facts->second;
        if (request.at("queries").empty() || assetProjectRequested)
        {
            auto projectLoaders = Json::object();
            for (const auto& [name, loaders] : session.assetLoaders)
                if (roles.value(name, "authored") == "authored" && !frontend.isDirty(name) && !loaders.empty())
                    projectLoaders[name] = loaders;
            response["assetProjectLoaders"] = std::move(projectLoaders);
        }
    }
    if (production && (assetProjectRequested || (nativeLove && request.at("queries").empty())))
    {
        const size_t pending = std::count_if(session.assetProjectModules.begin(), session.assetProjectModules.end(),
            [&](const auto& module) { return frontend.isDirty(module); });
        response["assetProjectComplete"] = pending == 0;
        response["assetProjectCoverageComplete"] = pending == 0 && session.assetSourceCoverageComplete;
        if (assetProjectRequested)
            metrics["assetProjectRemaining"] = pending;
    }
    if (audioGraphRequested)
    {
        std::set<ModuleName> captured;
        response["audioGraphs"] = audioGraphAvailable
            ? session.audioGraph.graph(frontend, audioGraphTargets, session.resolver.sources, roles, session.projection, cancellation, captured)
            : Json::object();
        metrics["audioGraphModules"] = audioGraphTargets;
        metrics["audioGraphCapturedModules"] = captured;
    }
    if (poolGraphRequested)
    {
        std::set<ModuleName> captured;
        response["poolGraphs"] = poolGraphAvailable
            ? session.poolGraph.graph(frontend, poolGraphTargets, session.resolver.sources, roles, projection,
                cancellation, tua_pool::captureLifecycle, captured)
            : Json::object();
        metrics["poolGraphModules"] = poolGraphTargets;
        metrics["poolGraphCapturedModules"] = captured;
    }
    if (ecsGraphRequested)
    {
        std::set<ModuleName> captured;
        response["ecsGraphs"] = ecsGraphAvailable
            ? session.ecsGraph.graph(frontend, ecsGraphTargets, session.resolver.sources, roles, projection,
                cancellation, tua_ecs_graph::capture, captured)
            : Json::object();
        metrics["ecsGraphModules"] = ecsGraphTargets;
        metrics["ecsGraphCapturedModules"] = captured;
    }
    // Lifecycle diagnostics and the explicit explorer consume identical
    // retained authored facts. No project graph traversal on an edit.
    Json poolInsights = Json::array();
    if (poolGraphAvailable && request.at("queries").empty() && roles.value(entry, "authored") == "authored")
    {
        bool captured = false;
        if (const auto facts = session.poolGraph.current(frontend, entry, session.resolver.sources, roles,
                projection, cancellation, tua_pool::captureLifecycle, captured))
            poolInsights = facts->at("insights");
        metrics["poolLifecycleCaptured"] = captured;
    }
    if (nativeI18n)
    {
        for (const auto& item : session.i18nCatalog.diagnosticsFor({entry}))
            diagnostics.push_back(item);
        const auto targets = i18nUsesRequested ? session.i18nCatalog.targets : std::set<ModuleName>{entry};
        response["i18nUses"] = session.i18nCatalog.usesFor(targets);
        if (projection.applied)
            for (auto& [name, uses] : response.at("i18nUses").items())
                if (auto found = projection.modules.find(name); found != projection.modules.end())
                    for (auto& use : uses)
                        for (const auto field : {"span", "callSpan", "argumentsSpan"})
                            if (use.contains(field))
                                use[field] = found->second.remap(use.at(field));
        if (i18nUsesRequested)
            metrics["i18nUseModules"] = targets;
    }
    if (auto facts = session.dialogueContracts.find(entry); facts != session.dialogueContracts.end())
    {
        response["dialogueContracts"] = facts->second;
        if (projection.applied)
            for (auto& origin : response["dialogueContracts"]["origins"])
                if (auto found = projection.modules.find(origin.at("module").get<std::string>()); found != projection.modules.end())
                    origin["span"] = found->second.remap(origin.at("span"));
    }
    if (spriteAvailable && request.at("queries").empty())
    {
        const auto found = session.spriteConstructions.find(entry);
        response["spriteConstructions"] = found == session.spriteConstructions.end()
            ? Json::array() : found->second;
    }
    if (spriteAvailable && (request.at("queries").empty() || inspectRequested))
    {
        const auto previews = session.spritePreviews.find(entry);
        response["spritePreviews"] = previews == session.spritePreviews.end() ? Json::array() : previews->second;
    }
    metrics["retainedModules"] = frontend.sourceModules.size();

    auto module = frontend.moduleResolver.getModule(entry);
    SourceModule* source = frontend.getSourceModule(entry);
    if (!module || !source)
        throw std::runtime_error("No checked entry module");
    if (production && nativeGame && roles.value(entry, "authored") == "authored")
        if (const auto validated = session.validated.find("authored:" + entry);
            validated != session.validated.end() && validated->second.checkLayoutSetters &&
            !tua_stock_string::hasWrite(response.at("projectGlobalWrites"), "Layout"))
        {
            // Only visit modules containing a contradictory literal setter.
            // Resolve its receiver in the checked AST before projection remaps diagnostics.
            struct CheckSetters final : AstVisitor
            {
                std::function<bool(AstExprCall*)> check;
                bool visit(AstExprCall* call) override { return check(call); }
            } visitor;
            unsigned remaining = 128;
            visitor.check = [&](AstExprCall* call) {
                if (!remaining || cancellation->requested())
                    return false;
                if (const auto reason = tua_layout::invalidSetter(*call))
                {
                    const auto member = call->func->as<AstExprIndexName>();
                    const auto receiver = module->astTypes.find(member->expr);
                    const auto owner = receiver ? tua_editor::layoutFieldOwner(frontend.globals, *receiver, member->index.value) : nullptr;
                    if (owner && (std::string_view(owner) == "LayoutNode" || std::string_view(owner) == "LayoutGroup"))
                    {
                        auto item = diagnostic(entry, "domain", reason->location, std::string(member->index.value) + " " + reason->message);
                        item["code"] = "TL5013";
                        item["severity"] = "error";
                        diagnostics.push_back(std::move(item));
                        --remaining;
                    }
                }
                return true;
            };
            source->root->visit(&visitor);
        }
    if (inspectRequested && roles.value(entry, "authored") == "authored" && !cancellation->requested())
    {
        auto found = session.gameInspections.find(entry);
        if (found == session.gameInspections.end())
        {
            found = session.gameInspections.emplace(entry, tua_game_inspector::capture(*source, *module)).first;
            metrics["inspectorCaptured"] = true;
        }
        response["gameInspections"] = found->second;
    }
    if (session.gameMathAvailable && request.at("queries").empty() && roles.value(entry, "authored") == "authored" && !cancellation->requested())
    {
        auto found = session.gameMathUses.find(entry);
        if (found == session.gameMathUses.end())
        {
            found = session.gameMathUses.emplace(entry, tua_game_math::capture(*source, *module)).first;
            metrics["gameMathCaptured"] = true;
        }
        if (!found->second.empty())
            response["mathHelpers"] = found->second;
    }
    if (session.vectorFusionType && request.at("queries").empty() && !request.value("allowIncomplete", false)
        && roles.value(entry, "authored") == "authored" && !cancellation->requested())
    {
        auto found = session.vectorFusions.find(entry);
        if (found == session.vectorFusions.end())
        {
            const auto mapped = projection.modules.find(entry);
            const auto& authoredNames = projection.applied && mapped != projection.modules.end()
                ? mapped->second.original : session.resolver.sources.at(entry);
            found = session.vectorFusions.emplace(entry, tua_vector_fusion::capture(*source, *module,
                *session.vectorFusionType, frontend.builtinTypes->numberType, authoredNames)).first;
            metrics["vectorFusionCaptured"] = true;
        }
        if (!found->second.at("operations").empty())
            response["vectorFusions"] = found->second;
    }
    std::vector<tua_vector_length::AuthoredFact> vectorLengthFacts;
    const bool lengthRequested = request.at("queries").empty() || std::any_of(request.at("queries").begin(), request.at("queries").end(),
        [](const Json& query) { return query.value("operation", std::string{}) == "code-actions"; });
    if (session.vectorFusionType && lengthRequested && roles.value(entry, "authored") == "authored" && !cancellation->requested())
    {
        auto found = session.vectorLengths.find(entry);
        if (found == session.vectorLengths.end())
            found = session.vectorLengths.emplace(entry, tua_vector_length::capture(*source, *module, *session.vectorFusionType)).first;
        if (!found->second.empty())
        {
            const auto mapped = projection.modules.find(entry);
            const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
            const tua_editor::IndexedEditorSource view{session.resolver.sources.at(entry), mapping};
            vectorLengthFacts = tua_vector_length::describe(*source, found->second, view);
            for (const auto& fact : vectorLengthFacts)
            {
                auto item = diagnostic(entry, "lint", fact.projected, fact.message);
                item["code"] = "TuaVectorLength";
                item["severity"] = "warning";
                diagnostics.push_back(std::move(item));
            }
        }
    }
    // Ordinary cursor/document operations already use the checked upstream
    // AST and domain facts. Do not walk/serialize every entry occurrence for
    // those explicit request shapes. Full facts remain mandatory for build,
    // diagnostics, model, graph, code actions and semantic tokens.
    if (!production || request.value("includeUsageFacts", true))
    {
        UsageFacts usage{*module, *source, session.resolver, production};
        source->root->visit(&usage);
        response["valueUses"] = std::move(usage.values);
        response["typeUses"] = std::move(usage.types);
        if (production)
        {
            response["globalUses"] = std::move(usage.globals);
            response["iteratorUses"] = std::move(usage.iterators);
            response["importBindings"] = std::move(usage.imports);
        }
        response["imports"] = module->getModuleScope()->importedModules;
    }
    else
        response["usageFactsIncluded"] = false;
    if (signalFactsRequested && !cancellation->requested())
        response.update(session.signalEditor.facts(frontend, session.signalIndex, session.projection, entry,
            [&](const auto& key) { return session.signalContracts.editorContract(key); },
            [&](const auto& key) { return session.signalContracts.editorConflict(key); }));
    const auto editorTypeLabel = [&](TypeId type) {
        return production && mode == "signals-index" && projection.applied ? session.signalEditor.publicTypeLabel(type) : toString(type);
    };
    for (const auto& query : request.at("queries"))
    {
        Position position(query.at("line"), query.at("column"));
        Json result{{"id", query.at("id")}, {"type", nullptr}, {"binding", nullptr}, {"completions", Json::object()}};
        if (const auto annotation = query.find("authoredAnnotationType"); annotation != query.end())
        {
            // The upstream autocomplete ancestry includes return type
            // packs, which ordinary expression ancestry skips.
            const auto ancestry = findAncestryAtPositionForAutocomplete(*source, position);
            const auto operation = query.value("operation", "");
            tua_editor::LocationCollector locations{projection, request};
            for (auto node = ancestry.rbegin(); node != ancestry.rend(); ++node)
                if (const auto type = (*node)->as<AstTypeReference>();
                    type && type->prefix && type->nameLocation.containsClosed(position))
                {
                    if (tua_editor::typeAliasTarget(frontend, *module, entry, *type, position, locations))
                        if (const auto checked = module->astResolvedTypes.find(type); checked && !get<ErrorType>(follow(*checked)))
                        {
                            result["type"] = editorTypeLabel(*checked);
                            if (operation.empty())
                                result["hoverSelection"] = *annotation;
                        }
                    break;
                }
            if (!operation.empty())
                result["details"] = std::move(locations).finish(operation);
            response["queries"].push_back(std::move(result));
            continue;
        }
        const bool modelFacts = query.value("operation", "") == "model-facts" || query.value("operation", "") == "module-exports" || query.value("operation", "") == "asset-project" ||
            query.value("operation", "") == "inspect" || query.value("operation", "") == "dialogue-registry" ||
            query.value("operation", "") == "i18n-uses" || query.value("operation", "") == "object-pool-graph" ||
            query.value("operation", "") == "ecs-graph" || query.value("operation", "") == "emission-annotations";
        // An explicit interface fact request has no authored cursor. It
        // must not return arbitrary generated LuaCATS body bindings.
        if (!modelFacts)
        {
            // Use exactly the expression/type pairing from upstream
            // findTypeAtPosition. The selected identifier is presentation
            // provenance, not a new type lookup or inferred name.
            auto expr = findExprAtPosition(*source, position);
            std::optional<Location> hoverSelection;
            const bool hoverQuery = !query.value("complete", false) &&
                (!query.contains("operation") || query.value("operation", "") == "definition");
            AstLocal* local = nullptr;
            if (!expr && hoverQuery)
            {
                local = findExprOrLocalAtPosition(*source, position).getLocal();
                if (!local && position.column > 0)
                {
                    // A VS Code hover cursor can sit immediately after a
                    // name. Accept only an exact checked AST name end.
                    const Position left(position.line, position.column - 1);
                    auto previous = findExprOrLocalAtPosition(*source, left);
                    if (auto* declaration = previous.getLocal(); declaration && declaration->location.end == position)
                        local = declaration;
                    if (auto* reference = previous.getExpr())
                    {
                        if ((reference->is<AstExprLocal>() || reference->is<AstExprGlobal>()) && reference->location.end == position)
                            expr = reference;
                        else if (auto* member = reference->as<AstExprIndexName>(); member && member->indexLocation.end == position)
                            expr = member;
                    }
                }
            }
            if (expr)
                if (auto type = module->astTypes.find(expr); type && (!hoverQuery || !tua_editor::isRecoveredHover(*module, expr, *type)))
                {
                    result["type"] = editorTypeLabel(*type);
                    if (auto member = expr->as<AstExprIndexName>(); member && member->indexLocation.containsClosed(position))
                        hoverSelection = member->indexLocation;
                    else if ((expr->is<AstExprLocal>() || expr->is<AstExprGlobal>()) && expr->location.containsClosed(position))
                        hoverSelection = expr->location;
                }
            if (auto binding = findBindingAtPosition(*module, *source, position))
                result["binding"] = {{"type", editorTypeLabel(binding->typeId)}, {"span", span(binding->location)}};
            // Upstream expression lookup deliberately skips declarations.
            // Read the checked binding by its exact lexical AST identity.
            if (local)
                for (auto scope = findScopeAtPosition(*module, position); scope; scope = scope->parent)
                    if (const auto binding = scope->bindings.find(local); binding != scope->bindings.end())
                    {
                        result["type"] = editorTypeLabel(binding->second.typeId);
                        hoverSelection = local->location;
                        break;
                    }
            if (production && hoverQuery && !query.contains("operation") &&
                roles.value(entry, "authored") == "authored" && result.at("type").is_null())
            {
                if (auto alias = tua_editor::selectedAlias(frontend, *module, *source, entry, position))
                {
                    const auto owner = frontend.moduleResolver.getModule(alias->module);
                    const auto declaration = tua_editor::authoredAliasDeclaration(frontend, *alias);
                    const auto type = owner && declaration ? owner->astResolvedTypes.find(declaration->type) : nullptr;
                    if (type && !get<ErrorType>(follow(*type)))
                    {
                        result["type"] = editorTypeLabel(*type);
                        hoverSelection = alias->selection;
                        if (roles.value(alias->module, "authored") == "authored")
                        {
                            tua_editor::LocationCollector origin{projection, request};
                            origin.add(alias->module, declaration->location);
                            if (origin.locations.size() == 1)
                                result["authoredAliasHover"] = std::move(origin.locations.front());
                        }
                    }
                }
            }
            if (nativeEcs && expr && expr->is<AstExprConstantString>() &&
                !query.value("complete", false) &&
                (!query.contains("operation") || query.value("operation", "") == "definition"))
                if (const auto label = tua_editor::ecsSchemaLabel(*module, findAstAncestryOfPosition(*source, position, true)))
                    if (const auto scope = findScopeAtPosition(*module, position))
                    {
                        const auto name = tua_ecs_spike::schemaTypeName({label->value.data, label->value.size});
                        if (auto type = tua_ecs_spike::schemaType(*scope, name))
                        {
                            result["type"] = editorTypeLabel(*type);
                            hoverSelection = label->location;
                        }
                    }
            // API hover asks for the type and definition in one native query.
            if (nativeStore && expr && expr->is<AstExprConstantString>() &&
                !query.value("complete", false) &&
                (!query.contains("operation") || query.value("operation", "") == "definition"))
                if (auto key = tua_editor::storeKey(*module, findAstAncestryOfPosition(*source, position, true)))
                    if (auto field = tua_store::Watch::fieldType(key->state, key->name))
                    {
                        result["type"] = editorTypeLabel(*field);
                        const auto literal = key->literal;
                        if (literal->location.begin.line == literal->location.end.line &&
                            (literal->quoteStyle == AstExprConstantString::QuotedSimple ||
                                literal->quoteStyle == AstExprConstantString::QuotedSingle))
                            hoverSelection = literal->location;
                    }
            if (production && roles.value(entry, "authored") == "authored" &&
                !query.value("complete", false) && !query.contains("operation") && hoverSelection)
            {
                const auto mapped = projection.modules.find(entry);
                if (projection.applied && mapped != projection.modules.end())
                {
                    if (auto exact = tua_editor::exactProjectedSpan(mapped->second, *hoverSelection))
                        result["hoverSelection"] = *exact;
                }
                else
                    result["hoverSelection"] = span(*hoverSelection);
            }
            if (production && hoverSelection && hoverQuery)
            {
                if (!result.contains("hoverSelection"))
                    result.erase("authoredAliasHover");
                if (const auto* tags = session.documentAnnotations.forExpression(*module, expr); tags && tags->deprecated)
                    result["documentation"] = tua_doc::deprecationDocumentation(*tags->deprecated);
                if (!query.contains("operation"))
                {
                    const auto* prose = session.documentAnnotations.forExpression(*module, expr, true);
                    if (!prose && !result.contains("authoredAliasHover"))
                    {
                        if (!expr)
                            prose = session.documentAnnotations.at(entry, hoverSelection->begin);
                        else if (const auto local = expr->as<AstExprLocal>())
                            prose = session.documentAnnotations.at(entry, local->local->location.begin);
                    }
                    if (prose && !prose->prose.empty() && result.contains("hoverSelection"))
                        result["authoredHoverDocumentation"] = prose->prose;
                    if (const auto* field = expr ? expr->as<AstExprIndexName>() : nullptr;
                        field && result.contains("hoverSelection"))
                    {
                        if (const auto* receiver = module->astTypes.find(field->expr))
                        {
                            const auto origins = tua_editor::propertyOrigins(*receiver, field->index.value);
                            if (!origins.unresolved && origins.locations.size() == 1)
                            {
                                const auto& origin = origins.locations.front();
                                if (origin.module != entry && roles.value(origin.module, "authored") != "host-interface")
                                {
                                    tua_editor::LocationCollector target{projection, request};
                                    target.add(origin.module, origin.declaration);
                                    if (target.locations.size() == 1)
                                        result["authoredMemberHover"] = std::move(target.locations.front());
                                }
                            }
                        }
                    }
                }
                if (const auto type = module->astTypes.find(expr))
                {
                    if (const auto documentation = tua_save::editorDocumentation(*type))
                        result["builtinDocumentation"] = documentation;
                    else if (const auto documentation = tua_game::editorDocumentation(*type))
                    {
                        result["builtinDocumentation"] = documentation;
                        if (std::string_view(documentation) == "scene3d-module")
                            result["type"] = "Scene3D";
                    }
                    if (const auto target = tua_love::hoverDocumentationTarget(*type))
                        result["loveDocumentationTarget"] = *target;
                    if (tua_editor::hasCheckedDomainSignature(*type))
                    {
                        const auto ancestry = findAstAncestryOfPosition(*source, position, true);
                        for (auto node = ancestry.rbegin(); node != ancestry.rend(); ++node)
                            if (const auto call = (*node)->as<AstExprCall>(); call && call->func == expr)
                            {
                                TypeArena displayTypes;
                                result["type"] = editorTypeLabel(tua_editor::checkedDomainSignature(*module, *call, *type, displayTypes));
                                break;
                            }
                    }
                }
            }
            if (nativeGame && hoverSelection && expr && !query.value("complete", false) &&
                (!query.contains("operation") || query.value("operation", "") == "definition") &&
                roles.value(entry, "authored") == "authored" && result.contains("type"))
            {
                if (const auto field = expr->as<AstExprIndexName>())
                    if (const auto receiver = module->astTypes.find(field->expr))
                        if (const auto owner = tua_editor::layoutFieldOwner(frontend.globals, *receiver, field->index.value))
                        {
                            const auto mapped = projection.modules.find(entry);
                            const auto exact = projection.applied && mapped != projection.modules.end() ?
                                tua_editor::exactProjectedSpan(mapped->second, field->indexLocation) :
                                std::optional<Json>(span(field->indexLocation));
                            if (exact)
                                result["schemaField"] = {{"owner", owner}, {"field", field->index.value},
                                    {"span", *exact}, {"type", result.at("type")}};
                        }
            }
            if ((poolGraphAvailable || spriteAvailable) && roles.value(entry, "authored") == "authored" &&
                !query.value("complete", false) && !cancellation->requested() &&
                (!query.contains("operation") || query.value("operation", "") == "definition"))
            {
                const auto mapped = projection.modules.find(entry);
                const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
                auto schema = poolGraphAvailable ?
                    tua_pool::schemaField(*source, *module, position, session.resolver.sources.at(entry), mapping, cancellation) :
                    Json(nullptr);
                if (schema.is_null() && spriteAvailable)
                    if (auto previews = session.spritePreviews.find(entry); previews != session.spritePreviews.end())
                        schema = tua_sprite::configSchemaField(previews->second, frontend.globals, position, mapping, cancellation);
                if (!schema.is_null())
                {
                    result["type"] = schema.at("type");
                    result["schemaField"] = std::move(schema);
                }
            }
            if (query.value("complete", false))
            {
                // Tagged arguments invoke the platform callback before Luau
                // offers its ordinary expected-type string candidates. The
                // generated `Assets.new` lists its directories this way.
                auto items = autocomplete(frontend, entry, position,
                    [&frontend](std::string tag, std::optional<const ExternType*>, std::optional<std::string>)
                        -> std::optional<AutocompleteEntryMap> { return tua_assets::directoryCompletions(frontend.globals, tag); });
                std::optional<TypeArena> completionTypes;
                if (productionRequest(request))
                {
                    std::optional<Json> memberContext;
                    std::optional<std::string_view> luaDocTypePrefix;
                    if (const auto prefix = query.find("luaDocTypePrefix"); prefix != query.end())
                        luaDocTypePrefix = prefix->get_ref<const std::string&>();
                    result["completionMetadata"] = tua_editor::ownedCompletionMetadata(frontend, *module, *source, items, entry,
                        position, request, projection, cancellation, session.documentAnnotations,
                        nativeLove && roles.value(entry, "authored") == "authored", completionTypes, luaDocTypePrefix, &memberContext);
                    if (memberContext)
                        result["memberContext"] = std::move(*memberContext);
                    if (auto context = tua_editor::ownedRequireCompletionContext(*module, items, entry, position,
                            request, projection, response))
                        result["requireContext"] = std::move(*context);
                    if (auto context = tua_editor::ownedTypeImportCompletionContext(frontend, *module, *source, items,
                            entry, position, request, projection, response, *cancellation))
                        result["typeImportContext"] = std::move(*context);
                    if (items.context == AutocompleteContext::Expression && roles.value(entry, "authored") == "authored")
                    {
                        const auto mapped = projection.modules.find(entry);
                        const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
                        const auto& text = request.at("sources").at(entry).get_ref<const std::string&>();
                        const tua_editor::IndexedEditorSource view{text, mapping};
                        if (auto context = tua_editor::valueImportCompletionContext(*source, items, position, view, response))
                        {
                            const auto edge = session.resolver.runtimeRequireEdges.lower_bound({entry, {}});
                            if (edge != session.resolver.runtimeRequireEdges.end() && edge->first == entry)
                            {
                                const auto [bindings, fresh] = session.valueImportBindings.try_emplace(entry);
                                if (fresh)
                                    source->root->visit(&bindings->second);
                                bool incomplete = false;
                                tua_editor::CompletionDocumentation documentation{frontend, request, projection, cancellation};
                                (*context)["existing"] = tua_editor::existingValueImports(frontend, *module, position,
                                    context->at("prefix").get_ref<const std::string&>(), bindings->second,
                                    [&](const auto& literal) {
                                        return tua_runtime_globals::runtimeTarget(entry, literal, session.resolver.edges,
                                            session.resolver.runtimeRequireEdges);
                                    }, *cancellation, documentation, incomplete);
                                (*context)["existingIncomplete"] = incomplete;
                            }
                            result["valueImportContext"] = std::move(*context);
                        }
                    }
                }
                for (const auto& [name, item] : items.entryMap)
                    if (name.find(tua_domain_spike::prefix) != 0 &&
                        (!productionRequest(request) || result["completionMetadata"].contains(name)))
                        result["completions"][name] = item.type ? Json(editorTypeLabel(*item.type)) : Json(nullptr);
            }
        }
        if (productionRequest(request) && query.contains("operation"))
        {
            const auto operation = query.at("operation").get<std::string>();
            if (operation == "references" || operation == "prepare-rename" || operation == "rename")
            {
                auto details = tua_editor::genericReferenceDetails(*module, *source, entry, position,
                    operation, projection, cancellation, request, query);
                std::optional<std::string> category;
                if (details)
                    category = "type-parameter";
                if (!details)
                {
                    details = tua_editor::typeReferenceDetails(frontend, *module, *source, entry, position,
                        operation, projection, cancellation, request, query);
                    if (details)
                        category = "type-alias";
                }
                if (!details && operation == "references" && !signalQueries.count(query.at("id").get<std::string>()))
                {
                    details = tua_editor::exportedFunctionReferences(frontend, *module, *source, entry, position,
                        projection, cancellation, request, query);
                    if (details)
                        category = "function";
                }
                if (!details && !tua_editor::lexicalTarget(*source, position, response))
                {
                    details = tua_editor::propertyReferenceDetails(*module, *source, entry, position,
                        operation, projection, cancellation, request, query, frontend);
                    if (details)
                        category = "table-field";
                }
                if (!details)
                {
                    details = tua_editor::lexicalReferenceDetails(*source, entry, position,
                        operation, projection, cancellation, request, response, query);
                    category = tua_editor::lexicalReferenceCategory(*source, position, response);
                }
                if (operation == "references" && category)
                    (*details)["category"] = *category;
                result["details"] = std::move(*details);
            }
            else if (operation == "document-symbols" || operation == "folding-ranges" ||
                operation == "selection-range" || operation == "inlay-hints")
                result["details"] = tua_editor::documentDetails(*module, *source, entry, position,
                    operation, projection, cancellation, request, query);
            else if (operation == "semantic-tokens")
                result["details"] = tua_editor::semanticTokensDetails(frontend, *module, *source, entry,
                    projection, cancellation, request, query, response, frontend.globals.globalScope, session.documentAnnotations);
            else if (operation == "document-highlights")
                result["details"] = tua_editor::documentHighlightsDetails(frontend, *module, *source, entry,
                    position, projection, cancellation, request, response);
            else if (operation == "implementation")
                result["details"] = tua_editor::implementationDetails(frontend, *module, *source, entry,
                    position, projection, cancellation, request);
            else if (operation == "call-hierarchy-prepare" || operation == "call-hierarchy-incoming" ||
                operation == "call-hierarchy-outgoing")
                result["details"] = tua_editor::callHierarchyDetails(frontend, *module, *source, entry,
                    position, operation, projection, cancellation, request);
            else if (operation == "dialogue-registry")
            {
                auto found = session.dialogueRegistryFacts.find(entry);
                if (found == session.dialogueRegistryFacts.end())
                {
                    auto facts = tua_dialogue::RegistryFacts(frontend, *module, cancellation).capture();
                    found = session.dialogueRegistryFacts.emplace(entry, std::move(facts)).first;
                    metrics["dialogueRegistryCaptured"] = true;
                }
                auto facts = found->second;
                auto mapOrigin = [&](Json& origin) {
                    const auto name = origin.at("module").get<std::string>();
                    if (roles.value(name, "authored") != "authored")
                        return false; // generated declarations need their own real source provenance
                    if (projection.applied)
                        if (auto mapped = projection.modules.find(name); mapped != projection.modules.end())
                            origin["span"] = mapped->second.remap(origin.at("span"));
                    return true;
                };
                auto& origins = facts["origins"];
                for (auto it = origins.begin(); it != origins.end();)
                    if (!mapOrigin(it.value()))
                        it = origins.erase(it);
                    else
                        ++it;
                auto optionalOrigin = [&](Json& item) {
                    if (item.contains("origin") && !mapOrigin(item["origin"]))
                        item.erase("origin");
                };
                for (auto& field : facts["contextFields"])
                    optionalOrigin(field);
                for (const char* kind : {"events", "actions"})
                    for (auto& payload : facts[kind])
                    {
                        optionalOrigin(payload);
                        for (auto& field : payload["fields"])
                            optionalOrigin(field);
                    }
                for (auto& character : facts["characters"])
                {
                    if (character.contains("origin") && !mapOrigin(character["origin"]))
                        character.erase("origin");
                    for (auto& expression : character["expressions"])
                        if (expression.contains("origin") && !mapOrigin(expression["origin"]))
                            expression.erase("origin");
                }
                result["details"] = {{"kind", "dialogue-registry"}, {"facts", std::move(facts)}};
            }
            else if (operation == "explain-type")
            {
                auto selection = findExprOrLocalAtPosition(*source, position);
                auto location = selection.getLocation();
                auto type = findTypeAtPosition(*module, *source, position);
                auto binding = findBindingAtPosition(*module, *source, position);
                if (!type && binding && selection.getLocal())
                    type = binding->typeId;
                Json fact = nullptr;
                if (location && type)
                {
                    tua_editor::LocationCollector selected{projection, request};
                    selected.add(entry, *location);
                    if (selected.locations.size() == 1)
                    {
                        auto navigation = tua_editor::details(frontend, *module, *source, entry,
                            position, "definition", projection, cancellation, request);
                        fact = {{"selection", std::move(selected.locations.front())},
                            {"type", editorTypeLabel(*type)}, {"isAny", get<AnyType>(follow(*type)) != nullptr},
                            {"locations", std::move(navigation.at("locations"))}};
                        if (auto expected = findExpectedTypeAtPosition(*module, *source, position))
                            fact["expectedType"] = editorTypeLabel(*expected);
                        if (binding)
                            fact["bindingType"] = editorTypeLabel(binding->typeId);
                        if (const auto annotation = tua_editor::explicitAnyReceiver(*module, selection.getExpr()))
                        {
                            tua_editor::LocationCollector origin{projection, request};
                            origin.add(entry, *annotation);
                            if (origin.locations.size() == 1)
                                fact["explicitAnyReceiver"] = std::move(origin.locations.front());
                        }
                    }
                }
                result["details"] = {{"kind", "explain-type"}, {"fact", std::move(fact)}};
            }
            else if (operation == "model-facts" || operation == "module-exports")
                result["details"] = tua_editor::modelFactsDetails(*module, *source, entry,
                    projection, cancellation, request, operation == "module-exports");
            else if (operation == "emission-annotations")
                result["details"] = tua_luacats_emission::facts(*module, *source, entry, projection);
            else if (operation == "code-lenses")
                result["details"] = tua_editor::codeLensDetails(frontend, *module, *source, entry,
                    projection, cancellation, request);
            else if (operation == "type-definition")
            {
                auto origin = tua_editor::forwardedTypeDefinition(frontend, *module, *source, entry,
                    position, projection, cancellation, request);
                result["details"] = origin ? std::move(*origin) : tua_editor::details(frontend, *module, *source, entry,
                    position, operation, projection, cancellation, request);
            }
            else if (operation == "definition" && spriteAvailable)
            {
                auto sprite = tua_sprite::definitionDetails(frontend, entry, position,
                    session.spriteNameUses, session.spriteConstructions, projection, request);
                result["details"] = sprite ? std::move(*sprite) : tua_editor::details(frontend, *module, *source, entry,
                    position, operation, projection, cancellation, request);
            }
            else if (operation == "signature")
            {
                auto captured = mode == "signals-index" ? tua_domain_spike::signal_editor::capturedSignature(
                    session.signalContracts, session.signalIndex, session.projection, *module, *source, position) : std::nullopt;
                result["details"] = captured ? std::move(*captured) : tua_editor::signatureHelp(frontend, *module,
                    *source, entry, position, projection, cancellation, session.documentAnnotations, session.signalIndex);
            }
            else if (operation == "signal-graph")
                result["details"] = {{"kind", "signal-graph"}};
            else if (operation == "audio-graph")
                result["details"] = {{"kind", "audio-graph"}};
            else if (operation == "object-pool-graph" || operation == "ecs-graph")
                result["details"] = {{"kind", operation}};
            else if (operation == "asset-project")
                result["details"] = {{"kind", "asset-project"}};
            else if (operation == "inspect")
                result["details"] = {{"kind", "inspect"}};
            else if (operation == "i18n-uses")
                result["details"] = {{"kind", "i18n-uses"}};
            else if (operation == "type-imports")
                result["details"] = tua_editor::typeImportContractDetails(frontend, query, request, cancellation);
            else if (operation == "value-imports")
                result["details"] = tua_editor::valueImportContractDetails(frontend, *source, query, request, projection, cancellation);
            else if (operation == "code-actions")
            {
                const auto guidance = session.documentGuidance.find(entry);
                const auto usage = session.typeUsage.find(entry);
                const bool authored = roles.value(entry, "authored") == "authored";
                auto details = tua_editor::codeActionDetails(frontend, *module, *source, entry, position, projection, cancellation,
                    request, query, response, session.config.getConfig(entry, {}).typeErrors, session.documentAnnotations,
                    guidance == session.documentGuidance.end() ? nullptr : &guidance->second,
                    usage == session.typeUsage.end() ? nullptr : &usage->second.usedImports,
                    nativeLove && authored, authored && !session.resolver.isStockLua(entry), authored);
                if (!details.contains("omission"))
                    for (const auto& fact : vectorLengthFacts)
                    {
                        if (details["actions"].size() >= tua_editor::maxCodeActions || cancellation->requested()) break;
                        auto action = tua_vector_length::action(fact);
                        if (!action.is_null()) details["actions"].push_back(std::move(action));
                    }
                if (authored && !details.contains("omission") &&
                    authoredDiagnosticPolicy(session, entry).value("selfAssignments", false))
                    if (const auto validated = session.validated.find("authored:" + entry);
                        validated != session.validated.end() && validated->second.selfAssignments)
                    {
                        const tua_editor::EditorLineIndex authoredLines{session.resolver.sources.at(entry)};
                        for (const auto& assignment : *validated->second.selfAssignments)
                        {
                            if (details["actions"].size() >= tua_editor::maxCodeActions || cancellation->requested())
                                break;
                            if (auto action = tua_editor::selfAssignmentAction(authoredLines, assignment))
                                details["actions"].push_back(std::move(*action));
                        }
                    }
                if (!details.contains("omission") && poolGraphAvailable &&
                    roles.value(entry, "authored") == "authored" && !cancellation->requested())
                {
                    const auto mapped = projection.modules.find(entry);
                    const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
                    details["poolWraps"] = tua_pool::wrapActions(frontend, *source, *module,
                        session.resolver.sources.at(entry), mapping, cancellation);
                }
                result["details"] = std::move(details);
            }
            else
                result["details"] = tua_editor::details(frontend, *module, *source, entry, position,
                    operation, projection, cancellation, request);
        }
        response["queries"].push_back(std::move(result));
    }
    if (cancellation->requested())
    {
        const auto& queries = request.at("queries");
        const bool readOnlyInlays = readsCheckedEntry && !queries.empty() &&
            std::all_of(queries.begin(), queries.end(), [](const Json& query) {
                return !query.value("complete", false) && query.value("operation", std::string{}) == "inlay-hints";
            });
        if (!readOnlyInlays)
            session.resetFrontend();
        response["status"] = "cancelled";
        response["diagnostics"] = Json::array();
        response["queries"] = Json::array();
        response.erase("valueUses");
        response.erase("typeUses");
        response.erase("globalUses");
        response.erase("iteratorUses");
        response.erase("importBindings");
        response.erase("imports");
        response.erase("shaderSends");
        response.erase("shaderLoaders");
        response.erase("shaderProjectLoaders");
        response.erase("assetLoaders");
        response.erase("assetProjectLoaders");
        response.erase("assetProjectComplete");
        response.erase("assetProjectCoverageComplete");
        response.erase("audioGraphs");
        response.erase("poolGraphs");
        response.erase("ecsGraphs");
        response.erase("spriteConstructions");
        response.erase("spritePreviews");
        response.erase("gameInspections");
        response.erase("mathHelpers");
        response.erase("vectorFusions");
        response.erase("signalEvents");
        response.erase("signalSlots");
        return response;
    }
    response["status"] = "checked";
    if (nativeShaders && projection.applied)
        if (auto found = projection.modules.find(entry); found != projection.modules.end())
        {
            for (auto& send : response.at("shaderSends"))
                send["span"] = found->second.remap(send.at("span"));
            for (auto& loader : response.at("shaderLoaders"))
            {
                loader["span"] = found->second.remap(loader.at("span"));
                for (auto& literal : loader.at("literals"))
                    literal["span"] = found->second.remap(literal.at("span"));
            }
        }
    if (nativeShaders && projection.applied && response.contains("shaderProjectLoaders"))
        for (auto& [name, loaders] : response.at("shaderProjectLoaders").items())
            if (auto found = projection.modules.find(name); found != projection.modules.end())
                for (auto& loader : loaders)
                {
                    loader["span"] = found->second.remap(loader.at("span"));
                    for (auto& literal : loader.at("literals"))
                        literal["span"] = found->second.remap(literal.at("span"));
                }
    const auto remapAssetLoaders = [&](const std::string& name, Json& loaders) {
        if (auto found = projection.modules.find(name); found != projection.modules.end())
            for (auto& loader : loaders)
            {
                loader["span"] = found->second.remap(loader.at("span"));
                loader["callSpan"] = found->second.remap(loader.at("callSpan"));
            }
    };
    if (projection.applied && response.contains("assetLoaders"))
        remapAssetLoaders(entry, response.at("assetLoaders"));
    if (projection.applied && response.contains("assetProjectLoaders"))
        for (auto& [name, loaders] : response.at("assetProjectLoaders").items())
            remapAssetLoaders(name, loaders);
    if (projection.applied && response.contains("spriteConstructions"))
        if (const auto found = projection.modules.find(entry); found != projection.modules.end())
            for (auto& sprite : response.at("spriteConstructions"))
            {
                for (const auto field : {"callSpan", "argumentSpan", "configSpan"})
                    sprite[field] = found->second.remap(sprite.at(field));
                for (const auto collection : {"animationKeys", "childKeys", "markers"})
                    for (auto& key : sprite.at(collection))
                        key["span"] = found->second.remap(key.at("span"));
            }
    if (projection.applied && response.contains("spritePreviews"))
        if (const auto found = projection.modules.find(entry); found != projection.modules.end())
            tua_sprite::remapPreviews(response["spritePreviews"], found->second);
    if (projection.applied && response.contains("gameInspections"))
        if (const auto found = projection.modules.find(entry); found != projection.modules.end())
            tua_game_inspector::remap(response["gameInspections"], found->second);
    if (projection.applied && response.contains("mathHelpers"))
        if (const auto found = projection.modules.find(entry); found != projection.modules.end())
            for (auto& use : response["mathHelpers"])
                use["span"] = found->second.remap(use.at("span"));
    if (projection.applied && response.contains("vectorFusions"))
        if (const auto found = projection.modules.find(entry); found != projection.modules.end())
        {
            // Optimization recipes need exact copied authored bytes, not
            // the approximate diagnostic remap of a generated projection.
            // Keep only operations wholly owned by one copied interval.
            const tua_editor::IndexedEditorSource view{session.resolver.sources.at(entry), &found->second};
            Json exact = Json::array();
            auto& fusions = response["vectorFusions"];
            for (auto& operation : fusions["operations"])
            {
                const auto authored = view.exact(tua_editor::readEditorSpan(operation.at("span")));
                if (!authored) continue;
                bool qualified = true;
                operation["span"] = span(*authored);
                for (auto& segment : operation["segments"])
                {
                    const auto key = segment.contains("copy") ? "copy" : "anchor";
                    const auto location = view.exact(tua_editor::readEditorSpan(segment.at(key)));
                    if (!location) { qualified = false; break; }
                    segment[key] = span(*location);
                }
                if (qualified) exact.push_back(std::move(operation));
            }
            if (exact.empty()) response.erase("vectorFusions");
            else fusions["operations"] = std::move(exact);
        }
    tua_domain_spike::remapDomainProjection(response, projection);
    // These locations already refer to the original source accepted in
    // preflight. Consume them after remapping projected native diagnostics.
    if (production && roles.value(entry, "authored") == "authored")
        if (const auto validated = session.validated.find("authored:" + entry);
            validated != session.validated.end() && validated->second.tableOperations)
            if (const auto severity = stockLintSeverity(session, *source, LintWarning::Code_TableOperations))
            {
                const auto& policy = authoredDiagnosticPolicy(session, entry);
                const auto globals = policy.find("globals");
                const auto replaced = [&](const std::string& name) {
                    return tua_stock_string::hasWrite(response.at("projectGlobalWrites"), name) ||
                        (globals != policy.end() && std::find(globals->begin(), globals->end(), name) != globals->end());
                };
                const bool replacedIpairs = replaced("ipairs");
                const bool replacedTable = replaced("table") || replaced("table.insert") || replaced("table.remove");
                for (const auto& finding : *validated->second.tableOperations)
                {
                    using tua_table_operations::Operation;
                    if ((finding.operation == Operation::Ipairs && replacedIpairs) ||
                        (finding.operation == Operation::Table && replacedTable))
                        continue;
                    auto item = diagnostic(entry, "lint", finding.span, finding.message);
                    item["code"] = "TableOperations";
                    item["severity"] = severity;
                    response.at("diagnostics").push_back(std::move(item));
                }
            }
    if (production && roles.value(entry, "authored") == "authored" &&
        authoredDiagnosticPolicy(session, entry).value("selfAssignments", false))
        if (const auto validated = session.validated.find("authored:" + entry);
            validated != session.validated.end() && validated->second.selfAssignments)
            for (const auto& assignment : *validated->second.selfAssignments)
            {
                auto item = diagnostic(entry, "lint", assignment.target, assignment.message());
                item["code"] = "TuaSelfAssignment";
                item["severity"] = "warning";
                response.at("diagnostics").push_back(std::move(item));
            }
    if (production && roles.value(entry, "authored") == "authored")
        if (const auto validated = session.validated.find("authored:" + entry); validated != session.validated.end())
        {
            const auto add = [&](const Location& location, const char* code, const std::string& message) {
                auto item = diagnostic(entry, "lint", location, message);
                item["code"] = code;
                item["severity"] = "warning";
                response.at("diagnostics").push_back(std::move(item));
            };
            if (!validated->second.layoutFindings.empty() &&
                !tua_stock_string::hasWrite(response.at("projectGlobalWrites"), "Layout"))
                for (const auto& finding : validated->second.layoutFindings)
                {
                    auto item = diagnostic(entry, "domain", finding.location, finding.message);
                    item["code"] = "TL5013";
                    item["severity"] = "error";
                    response.at("diagnostics").push_back(std::move(item));
                }
            if (validated->second.optionalLints)
                for (const auto& finding : *validated->second.optionalLints)
                    add(finding.location, finding.code, finding.message);
            if (validated->second.uncalledFunctions)
            {
                const auto mapped = projection.modules.find(entry);
                const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
                const auto& text = request.at("sources").at(entry).get_ref<const std::string&>();
                const tua_editor::IndexedEditorSource view{text, mapping};
                const auto exported = tua_optional_lints::returnedFunctionLocations(*module, *source,
                    [&](const Location& location) { return view.exact(location); }, *cancellation);
                if (exported)
                    for (const auto& function : *validated->second.uncalledFunctions)
                        if (!exported->count({function.nameLocation.begin, function.nameLocation.end}))
                            add(function.nameLocation, "TuaUncalledLocalFunction",
                                "local function `" + function.name + "` is referenced but never directly called");
            }
            if (validated->second.optionalLintsLimited)
                add(Location{}, "TuaSourceLintLimit", "Optional source lint diagnostics exceeded the per-file limit");
        }
    if (production && roles.value(entry, "authored") == "authored" &&
        authoredDiagnosticPolicy(session, entry).value("preferredModuleShadows", false))
        if (const auto validated = session.validated.find("authored:" + entry);
            validated != session.validated.end() && validated->second.preferredShadows)
            if (const auto severity = stockLintSeverity(session, *source, LintWarning::Code_LocalShadow, true))
                for (const auto& shadow : *validated->second.preferredShadows)
                    if (!shadow.explicitImport || validated->second.globalWrites.count("require"))
                    {
                        auto item = diagnostic(entry, "lint", shadow.location, "local `" + shadow.name + "` hides Tua's built-in `" +
                            shadow.name + "` module; use a different name or an explicit import when replacing it");
                        item["code"] = "TuaPreferredModuleShadow";
                        item["severity"] = severity;
                        response.at("diagnostics").push_back(std::move(item));
                    }
    // These ownership facts are already in exact authored coordinates.
    for (const auto& insight : poolInsights)
    {
        auto item = diagnostic(entry, "domain", tua_editor::editorSpanLocation(insight.at("span")),
            insight.at("message").get<std::string>());
        item["code"] = "TL5007";
        item["severity"] = "warning";
        diagnostics.push_back(std::move(item));
    }
    // Solver and final checker may independently report exactly the same
    // trusted hook failure. Keep one identical final source-owned record;
    // never suppress a different origin, range, severity, code or message.
    std::set<std::string> seenDiagnostics;
    Json uniqueDiagnostics = Json::array();
    for (auto& item : diagnostics)
        if (seenDiagnostics.insert(item.dump()).second)
            uniqueDiagnostics.push_back(std::move(item));
    diagnostics = std::move(uniqueDiagnostics);
    return response;
}

std::string call(Session& session, const char* input, size_t length, const std::shared_ptr<FrontendCancellationToken>& cancellation)
{
    try
    {
        if (!input || length > maxRequestBytes)
            throw std::runtime_error("Input exceeds experiment request bound");
        initializeSolver();
        auto request = Json::parse(input, input + length);
        // Only the validated delta boundary may activate production limits.
        request.erase("production");
        if (session.delta.revision)
            throw std::runtime_error("Cannot mix v1 and v2 session requests");
        const bool includeMetrics = request.value("metrics", false);
        auto response = analyze(session, request, cancellation);
        if (!includeMetrics)
            response.erase("metrics");
        return response.dump();
    }
    catch (const std::exception& error)
    {
        session.resetFrontend();
        return Json{{"version", 1}, {"status", "adapter-error"}, {"message", error.what()}}.dump();
    }
}
} // namespace

// Versioned, owned C ABI. No pointer into a Luau arena crosses this boundary.
// Cancellation handle is retained by the caller until the call returns.
extern "C" void* tua_luau_spike_cancellation_new()
{
    try
    {
        return new std::shared_ptr<FrontendCancellationToken>(std::make_shared<FrontendCancellationToken>());
    }
    catch (...)
    {
        return nullptr;
    }
}

extern "C" void tua_luau_spike_cancel(void* handle)
{
    (*static_cast<std::shared_ptr<FrontendCancellationToken>*>(handle))->cancel();
}

extern "C" void tua_luau_spike_cancellation_free(void* handle)
{
    delete static_cast<std::shared_ptr<FrontendCancellationToken>*>(handle);
}

extern "C" void* tua_luau_spike_session_new()
{
    try { return new Session; }
    catch (...) { return nullptr; }
}

extern "C" void tua_luau_spike_session_free(void* session)
{
    delete static_cast<Session*>(session);
}

extern "C" char* tua_luau_spike_session_analyze(void* session, const char* input, size_t length, void* handle)
{
    if (!handle || !session)
        return nullptr;
    try
    {
        const auto result = call(*static_cast<Session*>(session), input, length, *static_cast<std::shared_ptr<FrontendCancellationToken>*>(handle));
        auto output = std::make_unique<char[]>(result.size() + 1);
        std::memcpy(output.get(), result.c_str(), result.size() + 1);
        return output.release();
    }
    catch (...)
    {
        return nullptr;
    }
}

extern "C" char* tua_luau_session_apply(void* session, const char* input, size_t length, void* handle)
{
    if (!session || !handle)
        return nullptr;
    auto& state = *static_cast<Session*>(session);
    try
    {
        initializeSolver();
        const auto& cancellation = *static_cast<std::shared_ptr<FrontendCancellationToken>*>(handle);
        if (!state.delta.revision && state.revision)
            throw std::runtime_error("Cannot mix v1 and v2 session requests");
        const auto response = tua_luau_boundary::applyDelta(
            state.delta, input, length,
            [&] { return cancellation->requested(); },
            [&](const tua_luau_boundary::DeltaSession& retained, const Json& delta) {
                // A real projection's coordinate/provenance map owns its
                // original entry. Root-free snapshots have no such mapping:
                // every classified source was preflight-validated and the
                // same retained resolver can check a different entry.
                const bool sameEntry = state.preparedReady &&
                    state.preparedRequest.at("entry") == delta.at("entry");
                const bool reuse = state.preparedReady && state.frontend &&
                    state.preparedGeneration == retained.contentGeneration &&
                    (sameEntry || (!state.projection.applied &&
                        !state.preparedPreflight.value("runtimeOutputEntryBound", false))) &&
                    state.preparedRequest.value("allowIncomplete", false) == delta.value("allowIncomplete", false);
                if (reuse)
                {
                    state.preparedRequest["revision"] = *retained.revision;
                    state.preparedRequest["entry"] = delta.at("entry");
                    state.preparedRequest["queries"] = delta.at("queries");
                    state.preparedRequest["includeUsageFacts"] = delta.value("includeUsageFacts", true);
                    remapProjectionQueries(state.preparedRequest, state.projection);
                }
                else
                {
                    state.preparedReady = false;
                    state.preparedPreflight = nullptr;
                    state.preparedRequest = tua_luau_boundary::materialize(retained, delta);
                    state.preparedGeneration = retained.contentGeneration;
                }
                auto result = analyze(state, state.preparedRequest, cancellation, reuse);
                if (reuse && !sameEntry)
                    result["metrics"]["preparedEntryChanged"] = true;
                return result;
            });
        if (response.at("status") == "adapter-error")
            state.resetFrontend();
        auto bytes = response.dump();
        if (bytes.size() > tua_luau_boundary::maxResponseBytes)
            return nullptr;
        auto output = std::make_unique<char[]>(bytes.size() + 1);
        std::memcpy(output.get(), bytes.c_str(), bytes.size() + 1);
        return output.release();
    }
    catch (...)
    {
        state.resetFrontend();
        return nullptr;
    }
}

extern "C" char* tua_luau_parse_config(const char* input, size_t length)
{
    try
    {
        const auto bytes = parseConfigMetadata(input, length).dump();
        auto output = std::make_unique<char[]>(bytes.size() + 1);
        std::memcpy(output.get(), bytes.c_str(), bytes.size() + 1);
        return output.release();
    }
    catch (...) { return nullptr; }
}

extern "C" char* tua_luau_test_discovery(const char* input, size_t length)
{
    try
    {
        auto bytes = tua_test_discovery::discover(input, length).dump();
        if (bytes.size() > tua_luau_boundary::maxResponseBytes)
            return nullptr;
        auto output = std::make_unique<char[]>(bytes.size() + 1);
        std::memcpy(output.get(), bytes.c_str(), bytes.size() + 1);
        return output.release();
    }
    catch (...) { return nullptr; }
}

extern "C" char* tua_luau_scan_requires(const char* input, size_t length)
{
    try
    {
        const auto bytes = scanRequires(input, length).dump();
        if (bytes.size() > tua_luau_boundary::maxResponseBytes)
            return nullptr;
        auto output = std::make_unique<char[]>(bytes.size() + 1);
        std::memcpy(output.get(), bytes.c_str(), bytes.size() + 1);
        return output.release();
    }
    catch (...) { return nullptr; }
}

extern "C" char* tua_luau_scan_inline_scope(const char* input, size_t length)
{
    constexpr size_t maxInlineSourceBytes = 128 * 1024;
    if (!input || length > maxInlineSourceBytes || tua_source_text::rawZero({input, length}))
        return nullptr;
    try
    {
        Allocator allocator;
        AstNameTable names(allocator);
        const auto parsed = Parser::parse(input, length, names, allocator);
        if (!parsed.root)
            return nullptr;
        const std::string source(input, length);
        tua_editor::InlineLexicalSpans visitor(source);
        parsed.root->visit(&visitor);
        size_t validThrough = length;
        for (const auto& error : parsed.errors)
            if (const auto position = visitor.view.index->authored.offset(error.getLocation().begin))
                validThrough = std::min(validThrough, *position);
            else
                return nullptr;
        visitor.spans.erase(std::remove_if(visitor.spans.begin(), visitor.spans.end(), [validThrough](const auto& span) {
            return span.second > validThrough;
        }), visitor.spans.end());
        std::sort(visitor.spans.begin(), visitor.spans.end());
        visitor.spans.erase(std::unique(visitor.spans.begin(), visitor.spans.end()), visitor.spans.end());
        const auto bytes = Json{{"complete", parsed.errors.empty()}, {"validThrough", validThrough},
            {"locals", visitor.spans}}.dump();
        auto output = std::make_unique<char[]>(bytes.size() + 1);
        std::memcpy(output.get(), bytes.c_str(), bytes.size() + 1);
        return output.release();
    }
    catch (...) { return nullptr; }
}

extern "C" char* tua_luau_spike_analyze(const char* input, size_t length, void* handle)
{
    // One-shot reference path for simple contract tests. The shared core and
    // persistent worker reuse a session instead.
    try
    {
        Session session;
        return tua_luau_spike_session_analyze(&session, input, length, handle);
    }
    catch (...) { return nullptr; }
}

extern "C" void tua_luau_spike_free(char* result)
{
    delete[] result;
}

#ifdef TUA_LUAU_SPIKE_WORKER
// A persistent worker comparison using the same in-memory adapter. This is
// an experiment protocol, not a production transport: compare overhead and
// crash isolation, do not expose it as an unrestricted project service.
int main()
{
    Session session;
    std::string line;
    while (std::getline(std::cin, line))
        std::cout << call(session, line.data(), line.size(), std::make_shared<FrontendCancellationToken>()) << std::endl;
}
#endif
