#pragma once

// Source-backed quick fixes from actual pinned upstream lint/type errors.
// Preserve runtime require order and side effects. The upstream Luau-LSP
// CodeAction implementation is the precedent; this narrower stock Lua
// target deliberately does not sort runtime requires or delete call effects.
#include "authored_expression.hpp"
#include "asset_helper_rewrites.hpp"
#include "editor_source_index.hpp"
#include "editor_references.hpp"
#include "expression_refactors.hpp"
#include "editor_type_imports.hpp"
#include "document_annotations.hpp"
#include "editor_semantic.hpp"
#include "love_callback_order.hpp"
#include "named_table_type_actions.hpp"
#include "structural_method_stubs.hpp"
#include <Luau/LinterConfig.h>
#include <Luau/Error.h>
#include <Luau/Parser.h>

namespace tua_editor
{
constexpr size_t maxCodeActions = 512;

struct AuthoredSelfAssignment
{
    Location target;
    std::string name;
    std::optional<Location> localStatement;

    std::string message() const { return "self-assignment of `" + name + "`"; }
};

inline std::optional<Json> selfAssignmentAction(const EditorLineIndex& text, const AuthoredSelfAssignment& assignment)
{
    if (!assignment.localStatement)
        return std::nullopt;
    const auto statement = *assignment.localStatement;
    if (statement.begin.line != statement.end.line)
        return std::nullopt;
    const unsigned line = statement.begin.line;
    const auto first = text.offset(statement.begin);
    const auto last = text.offset(statement.end);
    if (!first || !last || *last <= *first)
        return std::nullopt;
    const auto lineStart = text.starts[line];
    const auto lineEnd = text.offset(Position(line + 1, 0)).value_or(text.text.size());
    const auto before = std::string_view(text.text).substr(lineStart, *first - lineStart);
    const auto after = std::string_view(text.text).substr(*last, lineEnd - *last);
    if (before.find_first_not_of(" \t") != std::string_view::npos ||
        after.find_first_not_of(" \t\r\n;") != std::string_view::npos)
        return std::nullopt;
    const auto end = text.position(lineEnd);
    if (!end)
        return std::nullopt;
    return Json{{"title", "Remove self-assignment"}, {"category", "self-assignment"}, {"safeForFixAll", true},
        {"diagnostic", {{"origin", "lint"}, {"code", "TuaSelfAssignment"}, {"span", span(assignment.target)},
            {"message", assignment.message()}}},
        {"edits", Json::array({{{"span", span(Location(Position(line, 0), *end))}, {"newText", ""}}})}};
}

inline Json loveCallbackInsertions(const SourceModule& source, const IndexedEditorSource& view,
    FrontendCancellationToken& cancellation)
{
    Json result = Json::array();
    const auto missing = tua_love::missingCoreCallbacks(*source.root, cancellation);
    if (missing.empty())
        return result;
    const auto lineText = [&](unsigned line) {
        const auto start = view.authored.starts[line];
        const auto end = line + 1 < view.authored.starts.size() ? view.authored.starts[line + 1] : view.authored.text.size();
        return std::string_view(view.authored.text).substr(start, end - start);
    };
    const auto blank = [](std::string_view text) { return text.find_first_not_of(" \t\r\n") == std::string_view::npos; };
    std::map<unsigned, unsigned> commentStarts;
    for (const auto& comment : source.commentLocations)
        if (const auto owned = view.exact(comment.location); owned &&
            blank(lineText(owned->begin.line).substr(0, owned->begin.column)) &&
            blank(lineText(owned->end.line).substr(owned->end.column)))
            commentStarts.emplace(owned->end.line, owned->begin.line);

    for (const auto& callback : missing)
    {
        Json insertion{{"name", callback.name}};
        if (const auto before = callback.before)
        {
            const auto token = view.exact(Location(*before, Position(before->line, before->column + 1)));
            if (!token || !blank(lineText(token->begin.line).substr(0, token->begin.column)))
                continue;
            auto line = token->begin.line;
            while (line > 0)
            {
                if (auto comment = commentStarts.find(line - 1); comment != commentStarts.end())
                    line = comment->second;
                else if (blank(lineText(line - 1)))
                    --line;
                else
                    break;
            }
            insertion["before"] = Json::array({line, 0});
        }
        result.push_back(std::move(insertion));
    }
    return result;
}

inline bool pureUnusedInitializer(AstExpr* value, size_t depth = 0)
{
    if (!value || depth > 32)
        return false;
    if (value->is<AstExprConstantNil>() || value->is<AstExprConstantBool>() ||
        value->is<AstExprConstantNumber>() || value->is<AstExprConstantString>() || value->is<AstExprFunction>())
        return true;
    if (auto group = value->as<AstExprGroup>())
        return pureUnusedInitializer(group->expr, depth + 1);
    if (auto cast = value->as<AstExprTypeAssertion>())
        return pureUnusedInitializer(cast->expr, depth + 1);
    if (auto table = value->as<AstExprTable>())
    {
        // Literal table construction and closure creation do not invoke a
        // project function. Computed reads/indexes/operators may metamethod.
        for (const auto& item : table->items)
            if ((item.key && !pureUnusedInitializer(item.key, depth + 1)) ||
                !pureUnusedInitializer(item.value, depth + 1))
                return false;
        return true;
    }
    return false;
}

using CodeActionLocationKey = std::pair<Position, Position>;

struct CodeActionNames : AstVisitor
{
    const std::shared_ptr<FrontendCancellationToken>& cancellation;
    std::set<std::string> names;
    std::map<CodeActionLocationKey, AstLocal*> locals;
    std::map<CodeActionLocationKey, AstStat*> singleStatements;
    std::set<CodeActionLocationKey> tableWarnings;
    std::map<CodeActionLocationKey, std::string> duplicateRecordReplacements;
    std::vector<const AstStatLocal*> localDeclarations;
    std::vector<const AstExprCall*> assetCalls;
    bool collectRefactors;
    RefactorBindings refactorBindings;
    size_t visited = 0;

    explicit CodeActionNames(const std::shared_ptr<FrontendCancellationToken>& cancellation, bool collectRefactors = false)
        : cancellation(cancellation), collectRefactors(collectRefactors)
    {
    }

    void collectTableWarnings(const LintResult& lint)
    {
        for (const auto warnings : {&lint.warnings, &lint.errors})
            for (const auto& warning : *warnings)
                if (warning.code == LintWarning::Code_TableLiteral)
                    tableWarnings.emplace(warning.location.begin, warning.location.end);
    }

    bool step()
    {
        if (++visited > 500000)
            throw std::runtime_error("Code action AST visit bound exceeded");
        return !cancellation->requested();
    }
    bool visit(AstNode*) override { return step(); }
    bool visit(AstType*) override { return step(); }
    bool visit(AstTypePack*) override { return step(); }

    void local(AstLocal* local, AstStat* statement = nullptr)
    {
        if (!local || !local->name.value)
            return;
        const auto key = std::make_pair(local->location.begin, local->location.end);
        names.emplace(local->name.value);
        locals.emplace(key, local);
        if (collectRefactors)
            ++refactorBindings.names[local->name.value];
        if (statement)
            singleStatements.emplace(key, statement);
    }
    bool visit(AstStatLocal* node) override
    {
        localDeclarations.push_back(node);
        for (auto variable : node->vars)
            local(variable, node->vars.size == 1 ? node : nullptr);
        return step();
    }
    bool visit(AstStatLocalFunction* node) override
    {
        local(node->name, node);
        return step();
    }
    bool visit(AstExprFunction* node) override
    {
        local(node->self);
        for (auto argument : node->args)
            local(argument);
        return step();
    }
    bool visit(AstExprCall* node) override
    {
        if (!step())
            return false;
        if (const auto index = node->func->as<AstExprIndexName>();
            index && (index->index == "newImage" || index->index == "newSource"))
            assetCalls.push_back(node);
        return true;
    }
    bool visit(AstExprLocal* node) override
    {
        if (collectRefactors)
            refactorBindings.uses[node->local].push_back(node);
        return step();
    }
    bool visit(AstStatAssign* node) override
    {
        if (collectRefactors)
            for (auto target : node->vars)
                refactorBindings.write(target);
        return step();
    }
    bool visit(AstStatCompoundAssign* node) override
    {
        if (collectRefactors)
            refactorBindings.write(node->var);
        return step();
    }
    bool visit(AstStatFunction* node) override
    {
        if (collectRefactors)
            refactorBindings.write(node->name);
        return step();
    }
    bool visit(AstExprTable* node) override
    {
        if (!step())
            return false;
        const auto warning = tableWarnings.lower_bound({node->location.begin, node->location.begin});
        if (warning == tableWarnings.end() || warning->first >= node->location.end)
            return true;
        std::set<std::string_view> keys;
        std::vector<const AstExprConstantString*> duplicateRecords;
        for (const auto& item : node->items)
        {
            if (cancellation->requested())
                return false;
            if (const auto key = item.key ? item.key->as<AstExprConstantString>() : nullptr)
            {
                const std::string_view name{key->value.data, key->value.size};
                const auto inserted = keys.insert(name).second;
                if (!inserted && item.kind == AstExprTable::Item::Record &&
                    tableWarnings.count({key->location.begin, key->location.end}) &&
                    validRenameIdentifier(std::string(name)))
                    duplicateRecords.push_back(key);
            }
        }
        std::map<std::string_view, size_t> suffixes;
        for (const auto key : duplicateRecords)
        {
            if (cancellation->requested())
                return false;
            if (duplicateRecordReplacements.size() >= maxCodeActions)
                throw std::runtime_error("Duplicate key fixes exceed the code action bound");
            const std::string_view name{key->value.data, key->value.size};
            auto& suffix = suffixes.try_emplace(name, 2).first->second;
            std::string replacement;
            do
            {
                replacement = std::string(name) + std::to_string(suffix++);
            } while (keys.count(replacement));
            duplicateRecordReplacements.emplace(CodeActionLocationKey{key->location.begin, key->location.end},
                std::move(replacement));
        }
        return true;
    }
    bool visit(AstStatFor* node) override
    {
        local(node->var);
        return step();
    }
    bool visit(AstStatForIn* node) override
    {
        for (auto variable : node->vars)
            local(variable);
        return step();
    }
    bool visit(AstExprGlobal* node) override
    {
        if (node->name.value)
            names.emplace(node->name.value);
        return step();
    }
    bool visit(AstTypeReference* node) override
    {
        if (node->prefix && node->prefix->value)
            names.emplace(node->prefix->value);
        return step();
    }
};

inline bool spellableAnnotation(const ToStringResult& rendering)
{
    if (rendering.invalid || rendering.error || rendering.cycle || rendering.truncated ||
        rendering.name.empty() || rendering.name.size() > maxLabelBytes ||
        rendering.name.find(tua_domain_spike::prefix) != std::string::npos)
        return false;
    const std::string declaration = "type T = " + rendering.name;
    Allocator allocator;
    AstNameTable astNames(allocator);
    const auto parsed = Parser::parse(declaration.data(), declaration.size(), astNames, allocator);
    return parsed.errors.empty() && parsed.root->body.size == 1 && parsed.root->body.data[0]->is<AstStatTypeAlias>();
}

inline Json localAnnotationDetails(const CodeActionNames& names, const Module& module, const IndexedEditorSource& view,
    const Json& query, FrontendCancellationToken& cancellation)
{
    Json result = Json::array();
    std::optional<Location> selection;
    if (const auto range = query.find("range"); range != query.end())
        selection = readEditorSpan(*range);
    for (const auto declaration : names.localDeclarations)
    {
        if (cancellation.requested() || result.size() == maxCodeActions)
            break;
        // Reuse the checked scope for all bindings on the same statement.
        ScopePtr scope;
        for (size_t index = 0; index < declaration->vars.size && result.size() < maxCodeActions; ++index)
        {
            const auto local = declaration->vars.data[index];
            if (local->annotation || local->name == "_")
                continue;
            const auto authored = view.exact(local->location);
            if (!authored || (selection && !selection->containsClosed(authored->end)))
                continue;
            if (index < declaration->values.size)
            {
                const auto initializer = tua_source::ungroup(declaration->values.data[index]);
                if (initializer->is<AstExprFunction>())
                    continue;
                // An import creates a type namespace. An annotation at this
                // binding cannot name types from the namespace it creates.
                if (const auto call = initializer->as<AstExprCall>())
                    if (const auto global = tua_source::ungroup(call->func)->as<AstExprGlobal>(); global && global->name == "require")
                        continue;
            }
            if (!scope)
                scope = findScopeAtPosition(module, declaration->location.begin);
            const auto binding = scope ? scope->lookup(local) : std::nullopt;
            if (!binding)
                continue;
            const auto type = follow(*binding);
            if (get<AnyType>(type) || get<UnknownType>(type) || get<ErrorType>(type))
                continue;
            ToStringOptions options;
            options.scope = scope;
            options.hideTableKind = true;
            options.ignoreSyntheticName = true;
            options.maxTypeLength = maxLabelBytes;
            const auto rendering = toStringDetailed(type, options);
            if (spellableAnnotation(rendering))
                result.push_back({{"binding", span(*authored)}, {"type", rendering.name}});
        }
    }
    return result;
}

inline std::optional<Location> typoPropertyLocation(const SourceModule& source, const IndexedEditorSource& view,
    const Location& error, const Name& key)
{
    auto ancestry = findAstAncestryOfPosition(source, error.begin, true);
    for (auto it = ancestry.rbegin(); it != ancestry.rend(); ++it)
    {
        if (auto member = (*it)->as<AstExprIndexName>(); member && member->index.value &&
            key == member->index.value && error.begin <= member->indexLocation.begin && member->indexLocation.end <= error.end)
            return view.property(member->indexLocation, key);
        if (auto member = (*it)->as<AstExprIndexExpr>())
            if (auto literal = member->index->as<AstExprConstantString>(); literal &&
                key == std::string(literal->value.data, literal->value.size) &&
                error.begin <= literal->location.begin && literal->location.end <= error.end)
                return view.property(literal->location, key);
        if (auto table = (*it)->as<AstExprTable>())
            for (const auto& item : table->items)
                if (auto literal = item.key ? item.key->as<AstExprConstantString>() : nullptr;
                    literal && key == std::string(literal->value.data, literal->value.size) &&
                    error.begin <= literal->location.begin && literal->location.end <= error.end)
                    return view.property(literal->location, key);
    }
    // Some upstream property diagnostics already identify the exact member.
    // This is a verified AST diagnostic range, not a text search elsewhere.
    return view.property(error, key);
}

struct CodeActionCollector
{
    const SourceModule& source;
    const Module& module;
    const IndexedEditorSource& view;
    const Json& facts;
    std::shared_ptr<FrontendCancellationToken> cancellation;
    CodeActionNames names;
    std::set<CodeActionLocationKey> usedBindings;
    std::set<std::string> unqualifiedNamespaces;
    Json actions = Json::array();

    CodeActionCollector(const SourceModule& source, const Module& module, const IndexedEditorSource& view,
        const Json& facts, std::shared_ptr<FrontendCancellationToken> cancellation, bool collectRefactors)
        : source(source), module(module), view(view), facts(facts), cancellation(std::move(cancellation)),
          names(this->cancellation, collectRefactors)
    {
        names.collectTableWarnings(module.lintResult);
        source.root->visit(&names);
        for (const char* field : {"valueUses", "typeUses"})
            for (const auto& use : facts.at(field))
                if (use.contains("binding"))
                {
                    const auto binding = readEditorSpan(use.at("binding"));
                    usedBindings.emplace(binding.begin, binding.end);
                }
        for (const auto& use : facts.at("typeUses"))
            if (!use.contains("binding"))
                unqualifiedNamespaces.insert(use.at("namespace").get<std::string>());
    }

    std::optional<Json> diagnostic(const Location& location, const char* origin,
        const std::string& message, const char* code = nullptr)
    {
        const auto authored = view.exact(location);
        if (!authored || message.empty() || message.size() > maxLabelBytes)
            return std::nullopt;
        Json result{{"origin", origin}, {"span", span(*authored)}, {"message", message}};
        if (code)
            result["code"] = code;
        return result;
    }

    void add(const std::string& title, const char* category, const Json& diagnostic,
        const Location& authored, std::string replacement, bool safeForFixAll)
    {
        if (actions.size() >= maxCodeActions)
            throw std::runtime_error("Code action result exceeds 512 qualified fixes");
        if (title.empty() || title.size() > maxLabelBytes || replacement.size() > maxLabelBytes)
            return;
        if (!view.authored.offset(authored.begin) || !view.authored.offset(authored.end) || authored.end < authored.begin)
            return;
        Json result{{"title", title}, {"category", category}, {"diagnostic", diagnostic},
            {"safeForFixAll", safeForFixAll}, {"edits", Json::array({{{"span", span(authored)}, {"newText", std::move(replacement)}}})}};
        if (std::find(actions.begin(), actions.end(), result) == actions.end())
            actions.push_back(std::move(result));
    }

    void unused(const LintWarning& lint, const Json& reason)
    {
        auto name = view.spelling(lint.location);
        const auto key = std::make_pair(lint.location.begin, lint.location.end);
        if (name.empty() || name.front() == '_' || name.size() >= 1024 || !validRenameIdentifier(std::string(name)) ||
            usedBindings.count(key) || unqualifiedNamespaces.count(std::string(name)))
            return;
        const std::string replacement = "_" + std::string(name);
        const auto local = names.locals.find(key);
        if (local == names.locals.end() || !view.exact(local->second->location))
            return;
        // Same conservative capture policy as rename, indexed once for all
        // actual diagnostics rather than a whole AST walk per candidate.
        if (!names.names.count(replacement))
            if (auto actual = view.exact(lint.location))
                add("Prefix '" + std::string(name) + "' with '_'", "unused-prefix", reason,
                    Location(actual->begin, actual->begin), "_", true);

        const auto statementSite = names.singleStatements.find(key);
        if (statementSite == names.singleStatements.end())
            return;
        auto statement = statementSite->second;
        const auto authored = view.exact(statement->location);
        if (!authored)
            return;
        if (statement->is<AstStatLocalFunction>())
        {
            add("Remove unused function '" + std::string(name) + "'", "unused-declaration", reason,
                *authored, "", false);
            return;
        }
        const auto localStatement = statement->as<AstStatLocal>();
        if (!localStatement)
            return;
        if (localStatement->values.size == 0 || (localStatement->values.size == 1 &&
            pureUnusedInitializer(localStatement->values.data[0])))
            add("Remove unused local '" + std::string(name) + "'", "unused-declaration", reason,
                *authored, "", false);

        if (lint.code == LintWarning::Code_ImportUnused && facts.contains("importBindings"))
            for (const auto& binding : facts.at("importBindings"))
                if (binding.at("binding") == span(lint.location) && binding.at("statement") == span(statement->location))
                {
                    const auto call = readEditorSpan(binding.at("require"));
                    const auto exactCall = view.exact(call);
                    if (!exactCall || !(statement->location.begin < call.begin) || call.end > statement->location.end)
                        continue;
                    const auto prefix = view.spelling(Location(statement->location.begin, call.begin));
                    const auto suffix = view.spelling(Location(call.end, statement->location.end));
                    // Preserve comments and any authored statement suffix.
                    // Remove only a plain local binding prefix: the exact
                    // runtime require expression remains in its original order.
                    if (prefix.find("--") != std::string_view::npos ||
                        (!suffix.empty() && suffix != ";"))
                        continue;
                    add("Remove unused import binding '" + std::string(name) + "' (keep require)", "unused-import-binding",
                        reason, Location(authored->begin, exactCall->begin), "", false);
                }
    }

    void lint(const LintWarning& lint)
    {
        if (cancellation->requested())
            return;
        const auto reason = diagnostic(lint.location, "lint", lint.text, LintWarning::getName(lint.code));
        if (!reason)
            return;
        switch (lint.code)
        {
        case LintWarning::Code_LocalUnused:
        case LintWarning::Code_FunctionUnused:
        case LintWarning::Code_ImportUnused:
            unused(lint, *reason);
            break;
        case LintWarning::Code_UnreachableCode:
            if (auto actual = view.exact(lint.location))
                add("Remove unreachable statement", "unreachable", *reason, *actual, "", false);
            break;
        case LintWarning::Code_TableLiteral:
        {
            const auto key = names.duplicateRecordReplacements.find({lint.location.begin, lint.location.end});
            if (key != names.duplicateRecordReplacements.end())
                if (auto actual = view.exact(lint.location); actual && validRenameIdentifier(std::string(view.spelling(lint.location))))
                    add("Rename duplicate key to `" + key->second + "`", "duplicate-record-key", *reason,
                        *actual, key->second, false);
            break;
        }
        default:
            break;
        }
    }

    void typeError(const TypeError& error, const tua_doc::Index& annotations)
    {
        if (cancellation->requested() || error.moduleName != source.name)
            return;
        if (auto stub = missingStructuralMethods(source, module, error, view, annotations))
            if (const auto reason = diagnostic(error.location, "type", toString(error)))
                add("Implement missing record methods", "structural-method-stubs", *reason, stub->range,
                    std::move(stub->text), false);
        const auto suggestion = get<UnknownPropButFoundLikeProp>(error);
        if (!suggestion)
            return;
        const auto reason = diagnostic(error.location, "type", toString(error));
        if (!reason)
            return;
        const auto location = typoPropertyLocation(source, view, error.location, suggestion->key);
        const auto actual = location ? view.exact(*location) : std::nullopt;
        if (!actual)
            return;
        for (const auto& candidate : suggestion->candidates)
            if (validRenameIdentifier(candidate))
                add("Change '" + suggestion->key + "' to '" + candidate + "'", "property-typo", *reason,
                    *actual, candidate, false);
    }

    void documented(const Json& finding, const tua_doc::Index& annotations)
    {
        if (cancellation->requested() || actions.size() == maxCodeActions)
            return;
        const auto code = finding.at("code").get<std::string>();
        const auto location = readEditorSpan(finding.at("span"));
        const auto reason = diagnostic(location, "lint", finding.at("message").get<std::string>(), code.c_str());
        if (!reason)
            return;
        auto ancestry = findAstAncestryOfPosition(source, location.begin, true);
        if (code == "TuaDocumentMustUse")
        {
            for (auto node = ancestry.rbegin(); node != ancestry.rend(); ++node)
            {
                const auto* statement = (*node)->as<AstStatExpr>();
                if (!statement || !tua_source::ungroup(statement->expr)->is<AstExprCall>())
                    continue;
                const auto actual = view.exact(statement->location);
                if (!actual || actual->begin.line != readEditorSpan(reason->at("span")).begin.line)
                    return;
                std::string name = "result";
                for (unsigned suffix = 2; names.names.count(name) && suffix <= 512; ++suffix)
                    name = "result" + std::to_string(suffix);
                if (!names.names.count(name))
                    add("Capture the function result", "capture-result", *reason,
                        Location(actual->begin, actual->begin), "local " + name + " = ", false);
                return;
            }
            return;
        }
        for (auto node = ancestry.rbegin(); node != ancestry.rend(); ++node)
            if (const auto* property = (*node)->as<AstExprIndexName>(); property && property->indexLocation == location)
            {
                replaceDeprecated(*property, annotations, *reason);
                return;
            }
    }

    void replaceDeprecated(const AstExprIndexName& property, const tua_doc::Index& annotations, const Json& reason)
    {
        const auto* tags = annotations.forExpression(module, &property);
        if (!tags || !tags->deprecated || tags->deprecated->compare(0, 4, "use ") != 0)
            return;
        auto replacement = tags->deprecated->substr(4);
        const auto dot = replacement.rfind('.');
        if (dot != std::string::npos)
        {
            if (tua_source::fieldPath(property.expr) != replacement.substr(0, dot))
                return;
            replacement.erase(0, dot + 1);
        }
        if (!validRenameIdentifier(replacement) || replacement == property.index.value)
            return;
        const auto* receiver = module.astTypes.find(property.expr);
        const auto* original = module.astTypes.find(&property);
        if (!receiver || !original)
            return;
        const auto* replacementProperty = semanticProperty(*receiver, replacement);
        if (!replacementProperty || replacementProperty->deprecated || !replacementProperty->readTy)
            return;
        const auto candidate = follow(*replacementProperty->readTy);
        if (const auto* annotation = annotations.forProperty(*receiver, replacement); annotation && annotation->deprecated)
            return;
        const auto* from = get<FunctionType>(follow(*original));
        const auto* to = get<FunctionType>(candidate);
        if (!from || !to || to->isDeprecatedFunction || !from->generics.empty() || !to->generics.empty() ||
            !from->genericPacks.empty() || !to->genericPacks.empty() ||
            !samePack(from->argTypes, to->argTypes) || !samePack(from->retTypes, to->retTypes))
            return;
        if (auto actual = view.exact(property.indexLocation))
            add("Use '" + replacement + "'", "deprecated-replacement", reason, *actual, replacement, false);
    }

    static bool samePack(TypePackId first, TypePackId second)
    {
        // Use the checked function signature. Textually similar generics,
        // overloads and unresolved variadics are not evidence for an edit.
        auto a = flatten(first);
        auto b = flatten(second);
        if (a.second || b.second || a.first.size() != b.first.size())
            return false;
        return std::equal(a.first.begin(), a.first.end(), b.first.begin(), [](TypeId left, TypeId right) {
            left = follow(left);
            return left == follow(right) && !get<AnyType>(left) && !get<UnknownType>(left) && !get<ErrorType>(left);
        });
    }
};

inline Json codeActionDetails(Frontend& frontend, const Module& module, const SourceModule& source,
    const ModuleName& entry, Position position,
    const tua_domain_spike::ProjectionMapping& projection, const std::shared_ptr<FrontendCancellationToken>& cancellation,
    const Json& request, const Json& query, const Json& facts, bool typeErrorsEnabled,
    const tua_doc::Index& annotations, const Json* documentWarnings, const std::set<Position>* usedImports,
    bool includeLoveCallbacks, bool includeLocalAnnotations, bool authored)
{
    if (!source.parseErrors.empty())
        return {{"kind", "code-actions"}, {"actions", Json::array()}, {"omission", "Code edits require a complete authored syntax tree"}};
    const auto text = request.at("sources").at(entry).get<std::string>();
    const auto mapped = projection.modules.find(entry);
    const auto mapping = projection.applied && mapped != projection.modules.end() ? &mapped->second : nullptr;
    IndexedEditorSource view{text, mapping};
    const auto range = query.find("range");
    const bool collectRefactors = authored && range != query.end();
    CodeActionCollector collector{source, module, view, facts, cancellation, collectRefactors};
    const auto addLint = [&](const LintWarning& warning) {
        if (!usedImports || warning.code != LintWarning::Code_ImportUnused || !usedImports->count(warning.location.begin))
            collector.lint(warning);
    };
    for (const auto& warning : module.lintResult.warnings)
        addLint(warning);
    for (const auto& warning : module.lintResult.errors)
        addLint(warning);
    if (documentWarnings)
        for (const auto& warning : *documentWarnings)
            collector.documented(warning, annotations);
    if (typeErrorsEnabled)
        for (const auto& error : module.errors)
            collector.typeError(error, annotations);
    Json missing = typeErrorsEnabled ? missingTypeImports(frontend, module, source, view, facts, request, cancellation) : Json::array();
    Json details{{"kind", "code-actions"}, {"actions", std::move(collector.actions)}, {"missingTypes", std::move(missing)}};
    if (collectRefactors)
    {
        const auto selection = readEditorSpan(*range);
        const std::string newline = view.authored.text.find("\r\n") == std::string::npos ? "\n" : "\r\n";
        auto expressionEdits = extractExpressionActions(source, module, position, selection, view,
            collector.names.refactorBindings, collector.names.names, newline);
        auto inlineEdits = inlineLocalActions(module, collector.names.localDeclarations, view,
            selection, collector.names.refactorBindings, *cancellation);
        for (auto& action : inlineEdits)
        {
            if (expressionEdits.size() >= maxCodeActions)
                break;
            expressionEdits.push_back(std::move(action));
        }
        details["expressionRefactors"] = std::move(expressionEdits);
    }
    if (includeLoveCallbacks)
        details["missingLoveCallbacks"] = loveCallbackInsertions(source, view, *cancellation);
    if (includeLocalAnnotations)
    {
        details["localAnnotations"] = localAnnotationDetails(collector.names, module, view, query, *cancellation);
        details["namedTableAliases"] = namedTableTypeActions(collector.names.localDeclarations, module,
            view, query, *cancellation, maxCodeActions);
        if (includeLoveCallbacks && !collector.names.assetCalls.empty())
        {
            std::set<std::string_view> shadowed;
            for (const auto& [_, local] : collector.names.locals)
                shadowed.emplace(local->name.value);
            details["assetHelperRewrites"] = assetHelperRewrites(frontend, module,
                collector.names.assetCalls, shadowed, view, query, facts, *cancellation, maxCodeActions);
        }
    }
    return details;
}
} // namespace tua_editor
