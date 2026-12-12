#include <Luau/Frontend.h>
#include <Luau/BuiltinDefinitions.h>
#include <Luau/FileResolver.h>
#include <Luau/ToString.h>
#include "../../analyzer/input_magic.hpp"

#include <fstream>
#include <iostream>
#include <map>
#include <sstream>

LUAU_FASTFLAG(LuauSolverV2)
using namespace Luau;

static std::string read(const char* path)
{
    std::ifstream file(path);
    if (!file)
        throw std::runtime_error("Missing inert fixture");
    std::stringstream data;
    data << file.rdbuf();
    return data.str();
}

struct Resolver final : FileResolver
{
    std::map<ModuleName, std::string> sources;
    std::optional<SourceCode> readSource(const ModuleName& name) override
    {
        const auto it = sources.find(name);
        return it == sources.end() ? std::nullopt : std::optional<SourceCode>{{it->second, SourceCode::Module}};
    }
    std::optional<ModuleInfo> resolveModule(const ModuleInfo*, AstExpr* expression, const TypeCheckLimits&) override
    {
        const auto name = tua_ecs_spike::literal(expression);
        if (name && sources.count(*name + ".luau"))
            return ModuleInfo{*name + ".luau"};
        return std::nullopt;
    }
};

static size_t check(Frontend& frontend, const FrontendOptions& options)
{
    auto result = frontend.check("main.luau", options);
    for (const auto& error : result.errors)
        std::cout << "diagnostic " << error.moduleName << ":" << error.location.begin.line + 1 << ":"
                  << error.location.begin.column + 1 << " " << toString(error) << "\n";
    const auto module = frontend.moduleResolver.getModule("main.luau");
    const auto source = frontend.getSourceModule("main.luau");
    std::cout << "restored=" << tua_input::restoreExpectedTypes(*source, *module) << "\n";


    struct Types final : AstVisitor
    {
        const Module& module;
        explicit Types(const Module& module): module(module) {}
        bool visit(AstExprLocal* expr) override
        {
            const std::string_view name = expr->local->name.value;
            if (name == "amount" || name == "x" || name == "y" || name == "rawX" || name == "rawY" || name == "device" || name == "pressed" || name == "pointerX" || name == "pointerY")
                if (const auto type = module.astTypes.find(expr))
                    std::cout << "local " << expr->location.begin.line + 1 << " " << name << ": " << toString(*type) << "\n";
            return true;
        }
        bool visit(AstExprConstantString* expr) override
        {
            const std::string value(expr->value.data, expr->value.size);
            if (value == "key:left" || value == "left")
                if (auto expected = module.astExpectedTypes.find(expr))
                {
                    if (value == "key:left")
                        std::cout << "source expected key:right=" << tua_input::contains(*expected, "key:right")
                                  << " button:a=" << tua_input::contains(*expected, "button:a") << " axis:leftx-="
                                  << tua_input::contains(*expected, "axis:leftx-") << "\n";
                    else
                        std::cout << "pair expected " << toString(*expected) << "\n";
                }
            return true;
        }
        bool visit(AstExprCall* expr) override
        {
            if (auto member = expr->func->as<AstExprIndexName>())
                if (member->index == "get" || member->index == "getRaw")
                    if (auto pack = module.astTypePacks.find(expr))
                        std::cout << "pack " << expr->location.begin.line + 1 << " " << toString(*pack) << "\n";
            if (auto signature = tua_input::editorReadSignature(module, *expr))
                if (auto variants = get<IntersectionType>(follow(*signature)))
                    std::cout << "read signature variants=" << variants->parts.size() << "\n";
            return true;
        }
        bool visit(AstExprIndexName* expr) override
        {
            const std::string_view name = expr->index.value;
            if (name == "confirm" || name == "move" || name == "deadzone" || name == "pointer")
                if (const auto type = module.astTypes.find(expr))
                    std::cout << "field " << expr->location.begin.line + 1 << " " << name << ": " << toString(*type) << "\n";
            return true;
        }
    } types(*module);
    source->root->visit(&types);
    std::cout << "errors=" << result.errors.size() << "\n";
    return result.errors.size();
}

int main(int argc, char** argv)
{
    if (argc < 3 || argc > 5)
        return 3;
    FFlag::LuauSolverV2.value = true;
    Resolver resolver;
    resolver.sources["main.luau"] = read(argv[2]);
    resolver.sources["baton.luau"] = "--!strict\nlocal function interface(): BatonRuntime error(\"analysis-only\") end\nreturn interface()\n";
    if (argc >= 4)
        resolver.sources["bindings.luau"] = read(argv[3]);
    NullConfigResolver config;
    config.defaultConfig.mode = Mode::Strict;
    FrontendOptions options;
    options.retainFullTypeGraphs = true;
    Frontend frontend(&resolver, &config, options);
    registerBuiltinGlobals(frontend, frontend.globals);
    unfreeze(frontend.globals.globalTypes);
    const auto definitions = frontend.loadDefinitionFile(frontend.globals, frontend.globals.globalScope,
        read(argv[1]), "@host", true);
    if (!definitions.success)
    {
        if (definitions.module)
            for (const auto& error : definitions.module->errors)
                std::cerr << toString(error) << "\n";
        return 3;
    }
    unfreeze(frontend.globals.globalTypes);
    tua_input::registerHooks(frontend.globals);
    freeze(frontend.globals.globalTypes);
    const auto first = check(frontend, options);
    if (argc == 5)
    {
        if (first)
            return 2;
        resolver.sources["bindings.luau"] = read(argv[4]);
        frontend.markDirty("bindings.luau");
        return check(frontend, options) ? 1 : 0;
    }
    return first ? 1 : 0;
}
