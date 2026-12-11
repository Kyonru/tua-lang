#include "../../analyzer/sprite_preview.hpp"
#include "../../analyzer/love_magic.hpp"
#include <Luau/AstQuery.h>
#include <Luau/Parser.h>
#include <Luau/Autocomplete.h>
#include <Luau/ToString.h>

#include <fstream>
#include <iostream>
#include <sstream>

LUAU_FASTFLAG(LuauSolverV2)

namespace
{
using namespace Luau;
using tua_sprite::Json;
struct Resolver final : FileResolver
{
    std::map<ModuleName, std::string> sources;
    std::map<std::pair<ModuleName, std::string>, ModuleName> edges;

    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        auto source = sources.find(name);
        return source == sources.end() ? std::nullopt : std::optional<SourceCode>{{source->second, SourceCode::Module}};
    }

    std::optional<ModuleInfo> resolveModule(const ModuleInfo* context, AstExpr* expr, const TypeCheckLimits&) override
    {
        if (!context)
            return std::nullopt;
        const auto literal = tua_input::literal(expr);
        if (!literal)
            return std::nullopt;
        const auto edge = edges.find({context->name, *literal});
        return edge == edges.end() ? std::nullopt : std::optional<ModuleInfo>{{edge->second}};
    }
};

struct Engine
{
    Resolver resolver;
    NullConfigResolver configs;
    Frontend frontend;
    std::string definitions;

    explicit Engine(std::string definitions)
        : frontend(&resolver, &configs, FrontendOptions{}), definitions(std::move(definitions))
    {
        configs.defaultConfig.mode = Mode::Strict;
        registerBuiltinGlobals(frontend, frontend.globals);
        unfreeze(frontend.globals.globalTypes);
        tua_love::registerCatalogTypes(frontend.globals, frontend.builtinTypes);
        const auto loaded = frontend.loadDefinitionFile(frontend.globals, frontend.globals.globalScope, this->definitions, "@host", true);
        if (!loaded.success)
        {
            for (const auto& error : loaded.parseResult.errors) std::cerr << error.what() << "\n";
            if (loaded.module) for (const auto& error : loaded.module->errors) std::cerr << toString(error) << "\n";
            throw std::runtime_error("Sprite host definition rejected");
        }
        unfreeze(frontend.globals.globalTypes);
        tua_sprite::registerHooks(frontend.globals, frontend.builtinTypes);
        freeze(frontend.globals.globalTypes);
    }

    Json analyze(const Json& request)
    {
        Resolver next;
        for (const auto& [name, text] : request.at("sources").items())
        {
            // This harness is only for bounded inert fixtures; never accept
            // authored type functions which could execute during checking.
            const auto source = text.get<std::string>();
            if (source.size() > 16384 || next.sources.size() >= 32)
                throw std::runtime_error("Fixture size limit");
            Allocator allocator;
            AstNameTable names(allocator);
            const auto parsed = Parser::parse(source.data(), source.size(), names, allocator);
            struct Safe : AstVisitor
            {
                bool safe = true;
                bool visit(AstStatTypeFunction*) override { safe = false; return false; }
            } safe;
            parsed.root->visit(&safe);
            if (!safe.safe)
                throw std::runtime_error("Fixture type functions disabled");
            next.sources.emplace(name, source);
        }
        for (const auto& edge : request.at("edges"))
            next.edges[{edge.at("from"), edge.at("literal")}] = edge.at("to");
        std::set<ModuleName> changed;
        for (const auto& [name, source] : next.sources)
            if (!resolver.sources.count(name) || resolver.sources.at(name) != source)
                changed.insert(name);
        for (const auto& [name, _] : resolver.sources)
            if (!next.sources.count(name))
                changed.insert(name);
        for (const auto& [edge, target] : next.edges)
            if (!resolver.edges.count(edge) || resolver.edges.at(edge) != target)
                changed.insert(edge.first);
        for (const auto& [edge, _] : resolver.edges)
            if (!next.edges.count(edge))
                changed.insert(edge.first);
        resolver.sources = std::move(next.sources);
        resolver.edges = std::move(next.edges);
        for (const auto& name : changed)
            frontend.markDirty(name);
        Json result{{"diagnostics", Json::array()}, {"queries", Json::array()}, {"checked", Json::array()}, {"facts", Json::object()}, {"nameUses", Json::object()}, {"previews", Json::object()}, {"images", Json::object()}};
        FrontendOptions options;
        options.retainFullTypeGraphs = true;
        options.customModuleCheck = [&](const SourceModule& source, const Module& module) {
            result["checked"].push_back(source.name);
            tua_sprite::restoreExpectedTypes(source, const_cast<Module&>(module));
        };
        const ModuleName entry = request.at("entry");
        const auto checked = frontend.check(entry, options);
        for (const auto& error : checked.errors)
            result["diagnostics"].push_back({{"module", error.moduleName}, {"span", tua_sprite::span(error.location)}, {"message", toString(error)}});
        for (const auto& [name, _] : resolver.sources)
            if (const auto module = frontend.moduleResolver.getModule(name); module && !frontend.isDirty(name))
            {
                const auto source = frontend.getSourceModule(name);
                result["facts"][name] = tua_sprite::constructionFacts(*source, *module);
                result["nameUses"][name] = tua_sprite::nameUses(*source, *module);
                result["previews"][name] = tua_sprite::previewFacts(*source, *module);
                result["images"][name] = tua_sprite::imageLoaders(result["previews"][name]);
            }
        const auto module = frontend.moduleResolver.getModule(entry);
        const auto source = frontend.getSourceModule(entry);
        for (const auto& query : request.at("queries"))
        {
            Position position(query.at("line"), query.at("column"));
            Json answer{{"id", query.at("id")}, {"type", ""}};
            if (auto type = findTypeAtPosition(*module, *source, position))
                answer["type"] = toString(*type);
            if (query.value("complete", false))
            {
                answer["completion"] = Json::array();
                for (const auto& [name, _] : autocomplete(frontend, entry, position, {}).entryMap)
                    answer["completion"].push_back(name);
            }
            if (const auto expression = findExprAtPosition(*source, position))
            {
                if (const auto expected = module->astExpectedTypes.find(expression))
                    answer["expected"] = toString(*expected);
                if (auto member = expression->as<AstExprIndexName>())
                    if (auto owner = module->astTypes.find(member->expr))
                        if (auto table = get<TableType>(follow(*owner)))
                            if (auto property = table->props.find(member->index.value); property != table->props.end() && property->second.location)
                                answer["origin"] = {{"module", table->definitionModuleName}, {"span", tua_sprite::span(*property->second.location)}};
            }
            result["queries"].push_back(std::move(answer));
        }
        return result;
    }
};
}

int main(int argc, char** argv)
{
    if (argc != 2)
        return 2;
    std::ifstream file(argv[1]);
    std::stringstream definitions;
    definitions << file.rdbuf();
    FFlag::LuauSolverV2.value = true;
    Engine engine(definitions.str());
    std::string line;
    while (std::getline(std::cin, line))
    {
        try { std::cout << engine.analyze(Json::parse(line)).dump() << '\n'; }
        catch (const std::exception& error) { std::cout << Json{{"error", error.what()}}.dump() << '\n'; }
    }
}
