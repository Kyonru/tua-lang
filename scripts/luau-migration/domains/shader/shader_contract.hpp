#pragma once

// Trusted source-derived shader contracts over actual nominal upstream
// LÖVE types. GLSL parsing and asset IO stay in Tua core.
#include <Luau/Frontend.h>
#include "../../analyzer/ecs_magic.hpp"
#include "../../analyzer/love_magic.hpp"
#include "../../analyzer/asset_magic.hpp"
#include "../projection.hpp"
#include <cmath>
#include <tuple>
#include <Luau/Clone.h>
#include <Luau/Module.h>
#include <Luau/ToString.h>
#include <Luau/TypeUtils.h>
#include <nlohmann/json.hpp>

namespace tua_shader
{
using namespace Luau;
using Json = nlohmann::json;
using AssetIds = std::vector<std::string>;
inline constexpr const char* shaderTag = "tua/shader/asset:";

struct Uniform
{
    std::string type;
    std::optional<size_t> arrayLen;
    std::string arraySuffix;
    bool read = true;
};

struct InlineSite
{
    std::string module;
    unsigned line;
    unsigned column;
    std::string literal;
};

struct Asset
{
    std::string id;
    std::optional<std::map<std::string, Uniform>> uniforms;
    Json raw;
    std::optional<InlineSite> inlineSite;
    bool missingEntryPoint = false;
};

struct CheckedFacts
{
    Json diagnostics = Json::array();
    Json sends = Json::array();
    Json loaders = Json::array();
};

struct ShaderContracts;
inline CheckedFacts checkModule(ShaderContracts&, const SourceModule&, const Module&);

struct ShaderContracts
{
    // Persistent subclasses are owned by this session, not by any checked
    // module. Reset before the owning Frontend's global classes disappear.
    std::unique_ptr<TypeArena> types = std::make_unique<TypeArena>();
    TypeId shader = nullptr;
    TypeId data = nullptr, texture = nullptr, transform = nullptr;
    TypeId stringFormat = nullptr, toStringFunction = nullptr;
    std::map<std::string, Asset> assets;
    std::map<std::string, const Asset*> byId;
    std::map<std::tuple<std::string, unsigned, unsigned>, const Asset*> inlineSites;
    Json priorMetadata = nullptr;
    const tua_domain_spike::ProjectionMapping* projection = nullptr;
    std::map<std::string, CheckedFacts> retained;
    std::map<AssetIds, TypeId> handles;
    std::map<AssetIds, std::optional<std::map<std::string, Uniform>>> combinedModels;
    std::map<std::string, std::set<std::string>> moduleAssets, moduleLiterals;
    size_t calls = 0;
    size_t created = 0;

    ~ShaderContracts() { unfreeze(*types); }

    void reset()
    {
        unfreeze(*types);
        handles.clear();
        combinedModels.clear();
        types = std::make_unique<TypeArena>();
        assets.clear();
        byId.clear();
        inlineSites.clear();
        moduleAssets.clear();
        moduleLiterals.clear();
        retained.clear();
        priorMetadata = nullptr;
        projection = nullptr;
        shader = data = texture = transform = stringFormat = toStringFunction = nullptr;
        calls = created = 0;
    }

    void attach(Frontend& frontend);

    void beginModule(const ModuleName& module)
    {
        moduleAssets.erase(module);
        moduleLiterals.erase(module);
        retained.erase(module);
    }

    void capture(const SourceModule& source, const Module& module)
    {
        if (shader)
            retained[source.name] = checkModule(*this, source, module);
    }

    Json sends(const ModuleName& entry) const
    {
        auto found = retained.find(entry);
        return found == retained.end() ? Json::array() : found->second.sends;
    }

    Json loaders(const ModuleName& entry) const
    {
        auto found = retained.find(entry);
        return found == retained.end() ? Json::array() : found->second.loaders;
    }

    Json diagnosticsFor(const std::set<std::string>& modules) const
    {
        Json result = Json::array();
        for (const auto& module : modules)
            if (auto found = retained.find(module); found != retained.end())
                for (const auto& diagnostic : found->second.diagnostics)
                    result.push_back(diagnostic);
        return result;
    }

    Position original(const std::string& module, Position position) const
    {
        if (projection && projection->applied)
            if (auto found = projection->modules.find(module); found != projection->modules.end())
            {
                const auto& source = found->second;
                return tua_domain_spike::positionAt(source.original,
                    source.toOriginal(tua_domain_spike::offset(source.projected, position), false));
            }
        return position;
    }

    const Asset* lookup(const ModuleName& module, const AstExprConstantString& expression)
    {
        std::string literal(expression.value.data, expression.value.size);
        if (expression.quoteStyle == AstExprConstantString::QuotedRaw)
        {
            const auto position = original(module, expression.location.begin);
            if (auto site = inlineSites.find({module, position.line, position.column}); site != inlineSites.end())
                if (site->second->inlineSite->literal == literal)
                    return site->second;
        }
        // Never use an inline contract by a coincidentally equal file name.
        auto found = assets.find(literal);
        return found != assets.end() && !found->second.inlineSite ? &found->second : nullptr;
    }

    std::set<std::string> synchronize(const Json& input, const tua_domain_spike::ProjectionMapping& mapping)
    {
        projection = &mapping;
        const Json metadata = input.is_null() ? Json::object() : input;
        calls = created = 0;
        if (priorMetadata == metadata)
            return {};
        if (!metadata.is_object() || metadata.size() > 1024)
            throw std::runtime_error("Invalid shader metadata bound");
        std::map<std::string, Asset> next;
        std::set<std::string> changed, changedLiterals;
        size_t uniforms = 0;
        for (const auto& [literal, item] : metadata.items())
        {
            Asset asset;
            asset.id = item.at("id").get<std::string>();
            asset.raw = item;
            asset.missingEntryPoint = item.value("missingEntryPoint", false);
            if (item.contains("inlineSite") && !item.at("inlineSite").is_null())
            {
                const auto& site = item.at("inlineSite");
                asset.inlineSite = InlineSite{site.at("module"), site.at("span").at("start").at(0),
                    site.at("span").at("start").at(1), site.at("literal")};
                if (asset.inlineSite->literal.size() > 1024 * 1024 || asset.inlineSite->module.size() > 4096)
                    throw std::runtime_error("Invalid inline shader metadata bound");
            }
            if (asset.id.empty() || asset.id.size() > 4096 || literal.size() > 4096)
                throw std::runtime_error("Invalid shader metadata identity");
            if (!item.at("uniforms").is_null())
            {
                asset.uniforms.emplace();
                for (const auto& value : item.at("uniforms"))
                {
                    if (++uniforms > 16384)
                        throw std::runtime_error("Shader uniform metadata exceeds bound");
                    Uniform uniform;
                    const auto name = value.at("name").get<std::string>();
                    uniform.type = value.at("glslType").get<std::string>();
                    uniform.arraySuffix = value.at("arraySuffix").get<std::string>();
                    uniform.read = value.at("read").get<bool>();
                    if (!value.at("arrayLen").is_null())
                        uniform.arrayLen = value.at("arrayLen").get<size_t>();
                    if (!asset.uniforms->emplace(name, std::move(uniform)).second)
                        throw std::runtime_error("Duplicate shader uniform metadata");
                }
            }
            if (auto old = assets.find(literal); old == assets.end() || old->second.raw != asset.raw)
            {
                changedLiterals.insert(literal);
                changed.insert(asset.id);
                if (old != assets.end())
                    changed.insert(old->second.id);
            }
            next.emplace(literal, std::move(asset));
        }
        for (const auto& [literal, asset] : assets)
            if (!next.count(literal))
            {
                changed.insert(asset.id);
                changedLiterals.insert(literal);
            }
        assets = std::move(next);
        combinedModels.clear();
        byId.clear();
        inlineSites.clear();
        for (const auto& [_, asset] : assets)
        {
            auto [existing, inserted] = byId.emplace(asset.id, &asset);
            if (!inserted && existing->second->raw.at("uniforms") != asset.raw.at("uniforms"))
                throw std::runtime_error("Conflicting metadata for one shader asset identity");
            if (asset.inlineSite)
            {
                const auto& site = *asset.inlineSite;
                if (!inlineSites.emplace(std::make_tuple(site.module, site.line, site.column), &asset).second)
                    throw std::runtime_error("Duplicate inline shader source site");
            }
        }
        priorMetadata = metadata;
        std::set<std::string> dirty;
        for (const auto& [module, ids] : moduleAssets)
            if (std::any_of(ids.begin(), ids.end(), [&](const auto& id) { return changed.count(id); }))
                dirty.insert(module);
        for (const auto& [module, literals] : moduleLiterals)
            if (std::any_of(literals.begin(), literals.end(), [&](const auto& literal) { return changedLiterals.count(literal); }))
                dirty.insert(module);
        calls = created = 0;
        return dirty;
    }

    TypeId handle(const AssetIds& sources)
    {
        if (auto found = handles.find(sources); found != handles.end())
            return found->second;
        if (handles.size() >= 2048 || !shader)
            throw std::runtime_error("Shader nominal identity arena exceeds bound");
        Tags tags;
        for (const auto& source : sources)
            tags.push_back(std::string(shaderTag) + source);
        // Same display name, actual nominal parent. No synthetic runtime
        // property or structural table pretending to be a LÖVE userdata.
        TypeId specialized = types->addType(ExternType{
            "Shader", {}, shader, std::nullopt, std::move(tags), nullptr, "@tua-shader", std::nullopt
        });
        persist(specialized);
        handles[sources] = specialized;
        ++created;
        return specialized;
    }

    std::optional<AssetIds> identifier(TypeId type) const
    {
        type = follow(type);
        if (const auto* externallyTyped = get<ExternType>(type))
        {
            AssetIds result;
            for (const auto& tag : externallyTyped->tags)
                if (tag.rfind(shaderTag, 0) == 0)
                    result.push_back(tag.substr(std::char_traits<char>::length(shaderTag)));
            if (!result.empty())
                return result;
        }
        // Unknown/dynamic/mixed shader handles retain their declared
        // ordinary Shader boundary. No uniform names are invented.
        return std::nullopt;
    }

    void used(const std::string& module, const AssetIds& ids)
    {
        auto& uses = moduleAssets[module];
        uses.insert(ids.begin(), ids.end());
    }

    std::optional<std::map<std::string, Uniform>> buildModel(const AssetIds& ids) const
    {
        std::map<std::string, Uniform> merged;
        for (const auto& id : ids)
        {
            const auto found = byId.find(id);
            if (found == byId.end() || !found->second->uniforms)
                return std::nullopt;
            for (const auto& [name, uniform] : *found->second->uniforms)
                if (auto [at, inserted] = merged.emplace(name, uniform); !inserted)
                {
                    if (at->second.type != uniform.type || at->second.arraySuffix != uniform.arraySuffix)
                        return std::nullopt; // inconsistent stages; actual GLSL validator diagnoses
                    at->second.read |= uniform.read;
                }
        }
        return merged;
    }

    const std::map<std::string, Uniform>* model(const AssetIds& ids)
    {
        auto found = combinedModels.find(ids);
        if (found == combinedModels.end())
            found = combinedModels.emplace(ids, buildModel(ids)).first;
        return found->second ? &*found->second : nullptr;
    }
};

struct LoaderMarker
{
    virtual ~LoaderMarker() = default;
    virtual size_t firstPath() const = 0;
    virtual bool helper() const { return false; }
    virtual bool scanner() const { return false; }
};

struct Constructor final : tua_ecs_spike::NewSolverMagic, LoaderMarker
{
    ShaderContracts& state;
    size_t maxArguments;
    explicit Constructor(ShaderContracts& state, size_t maxArguments = 2) : state(state), maxArguments(maxArguments) {}
    size_t firstPath() const override { return 0; }
    bool helper() const override { return maxArguments == 1; }

    bool infer(const MagicFunctionCallContext& context) override
    {
        if (context.callSite->self || context.callSite->args.size < 1 || context.callSite->args.size > maxArguments)
            return false;
        AssetIds ids;
        for (size_t i = 0; i < context.callSite->args.size; ++i)
        {
            const auto* argument = tua_assets::staticExpression(context.callSite->args.data[i]);
            // Stock LOVE 11.5 accepts an explicit nil second argument as
            // the omitted stage. Keep the exact first-stage asset identity.
            if (i == 1 && maxArguments == 2 && argument->is<AstExprConstantNil>())
                continue;
            const auto* literal = argument->as<AstExprConstantString>();
            if (!literal)
                return false;
            const auto& module = context.solver->module->name;
            std::string value(literal->value.data, literal->value.size);
            if (value.size() <= 4096)
                state.moduleLiterals[module].insert(value);
            const auto* asset = state.lookup(module, *literal);
            if (!asset)
                return false;
            ids.push_back(asset->id);
        }
        state.used(context.solver->module->name, ids);
        tua_ecs_spike::bindResult(context, state.handle(ids));
        return true;
    }


};

struct ScannerLoad final : tua_ecs_spike::NewSolverMagic, LoaderMarker
{
    ShaderContracts& state;
    explicit ScannerLoad(ShaderContracts& state) : state(state) {}
    size_t firstPath() const override { return 1; }
    bool scanner() const override { return true; }
    bool infer(const MagicFunctionCallContext& context) override
    {
        if (!context.callSite->self || context.callSite->args.size != 2)
            return false;
        auto literal = tua_assets::staticExpression(context.callSite->args.data[1])->as<AstExprConstantString>();
        if (!literal)
            return false;
        const auto& module = context.solver->module->name;
        std::string value(literal->value.data, literal->value.size);
        if (value.size() <= 4096)
            state.moduleLiterals[module].insert(value);
        auto asset = state.lookup(module, *literal);
        if (!asset)
            return false;
        AssetIds ids{asset->id};
        state.used(module, ids);
        tua_ecs_spike::bindResult(context, state.handle(ids));
        return true;
    }
};

struct SendMarker final : tua_ecs_spike::NewSolverMagic
{
    bool color;
    explicit SendMarker(bool color) : color(color) {}
    bool infer(const MagicFunctionCallContext&) override { return false; }
};

inline std::optional<TypeId> member(TypeId type, const std::string& name)
{
    const auto* table = get<TableType>(follow(type));
    if (!table)
        return std::nullopt;
    auto found = table->props.find(name);
    if (found == table->props.end() || !found->second.readTy)
        return std::nullopt;
    return follow(*found->second.readTy);
}

inline bool exactPack(TypePackId left, TypePackId right)
{
    const auto [a, aTail] = flatten(left);
    const auto [b, bTail] = flatten(right);
    if (a.size() != b.size() || bool(aTail) != bool(bTail))
        return false;
    for (size_t i = 0; i < a.size(); ++i)
        if (follow(a[i]) != follow(b[i]))
            return false;
    if (!aTail)
        return true;
    const auto* x = get<VariadicTypePack>(follow(*aTail));
    const auto* y = get<VariadicTypePack>(follow(*bTail));
    return x && y && x->hidden == y->hidden && follow(x->ty) == follow(y->ty);
}

inline bool exactOverload(TypeId left, TypeId right)
{
    const auto* a = get<FunctionType>(follow(left));
    const auto* b = get<FunctionType>(follow(right));
    return a && b && a->hasSelf == b->hasSelf && a->generics.empty() && b->generics.empty() &&
        a->genericPacks.empty() && b->genericPacks.empty() && exactPack(a->argTypes, b->argTypes) &&
        exactPack(a->retTypes, b->retTypes);
}

inline void ShaderContracts::attach(Frontend& frontend)
{
    auto& state = *this;
    auto& globals = frontend.globals;
    auto type = [&](const char* name) {
        auto alias = globals.globalScope->lookupType(name);
        if (!alias || !get<ExternType>(follow(alias->type)))
            throw std::runtime_error(std::string("Missing real LÖVE class ") + name);
        return follow(alias->type);
    };
    state.shader = type("Shader");
    state.data = type("Data");
    state.texture = type("Texture");
    state.transform = type("Transform");
    auto love = tua_ecs_spike::lookupHostBinding(globals, "love");
    auto graphics = love ? member(*love, "graphics") : std::nullopt;
    auto original = graphics ? member(*graphics, "newShader") : std::nullopt;
    if (!original)
        throw std::runtime_error("Missing actual LOVE newShader definition");
    auto& arena = globals.globalTypes;
    const auto optionalString = [&](TypeId type) {
        type = follow(type);
        if (auto options = get<UnionType>(type))
        {
            bool string = false, nil = false;
            for (TypeId option : options)
            {
                string |= follow(option) == frontend.builtinTypes->stringType;
                nil |= follow(option) == frontend.builtinTypes->nilType;
            }
            return options->options.size() == 2 && string && nil;
        }
        return false;
    };
    TypeId fn = nullptr;
    if (const auto* single = get<FunctionType>(*original))
    {
        const auto [head, tail] = flatten(single->argTypes);
        const auto [result, resultTail] = flatten(single->retTypes);
        if (head.size() != 2 || tail || resultTail || result.size() != 1 ||
            follow(result.front()) != state.shader || follow(head[0]) != frontend.builtinTypes->stringType ||
            !optionalString(head[1]))
            throw std::runtime_error("Unexpected generated newShader monomorphic shape");
        fn = *original;
    }
    else
    {
        const auto* overloads = get<IntersectionType>(*original);
        if (!overloads || overloads->parts.size() != 2)
            throw std::runtime_error("Unexpected generated newShader catalog overloads");
        std::set<size_t> arities;
        for (TypeId overload : overloads)
        {
            const auto* function = get<FunctionType>(follow(overload));
            if (!function)
                throw std::runtime_error("Unexpected newShader nonfunction overload");
            auto [head, tail] = flatten(function->argTypes);
            auto [result, resultTail] = flatten(function->retTypes);
            if (tail || resultTail || result.size() != 1 || follow(result.front()) != state.shader ||
                !std::all_of(head.begin(), head.end(), [&](TypeId t) { return follow(t) == frontend.builtinTypes->stringType; }))
                throw std::runtime_error("newShader catalog type shape changed");
            arities.insert(head.size());
        }
        if (arities != std::set<size_t>{1, 2})
            throw std::runtime_error("newShader catalog arities changed");
        // Actual stock LOVE accepts one string, two strings, or an
        // explicitly omitted (nil) second stage; this is an exact ordinary
        // contract, not a permissive overload fallback.
        TypeId optional = arena.addType(UnionType{{frontend.builtinTypes->stringType, frontend.builtinTypes->nilType}});
        fn = arena.addType(FunctionType{
            arena.addTypePack({frontend.builtinTypes->stringType, optional}),
            arena.addTypePack({state.shader})
        });
        persist(fn);
        getMutable<TableType>(*graphics)->props.at("newShader") = Property::rw(fn);
    }
    attachMagicFunction(fn, std::make_shared<Constructor>(state));
    if (auto helper = tua_ecs_spike::lookupHostBinding(globals, "shader"))
    {
        const auto* actual = get<FunctionType>(follow(*helper));
        if (actual)
        {
            auto [args, tail] = flatten(actual->argTypes);
            auto [returns, rest] = flatten(actual->retTypes);
            if (args.size() == 1 && !tail && follow(args.front()) == frontend.builtinTypes->stringType &&
                returns.size() == 1 && !rest && follow(returns.front()) == state.shader)
                attachMagicFunction(follow(*helper), std::make_shared<Constructor>(state, 1));
        }
    }
    if (auto scanner = globals.globalScope->lookupType("ShaderScanInstance"))
    {
        auto install = [&](TypeId instance) {
            auto load = member(instance, "load_shader");
            const auto* function = load ? get<FunctionType>(*load) : nullptr;
            if (!function)
                return;
            auto [args, tail] = flatten(function->argTypes);
            auto [returns, rest] = flatten(function->retTypes);
            if (args.size() == 3 && !tail && follow(args[1]) == frontend.builtinTypes->stringType &&
                follow(args[2]) == frontend.builtinTypes->stringType && returns.size() == 1 && !rest &&
                follow(returns.front()) == state.shader)
                attachMagicFunction(*load, std::make_shared<ScannerLoad>(state));
        };
        install(scanner->type);
        if (auto scannerModule = tua_ecs_spike::lookupHostBinding(globals, "ShaderScan"))
            if (auto constructor = member(*scannerModule, "new"))
                if (get<FunctionType>(*constructor))
                    install(tua_ecs_spike::requiredReturn(*constructor));
    }
    if (auto string = tua_ecs_spike::lookupHostBinding(globals, "string"))
        stringFormat = member(*string, "format").value_or(nullptr);
    toStringFunction = tua_ecs_spike::lookupHostBinding(globals, "tostring").value_or(nullptr);
    auto previous = frontend.prepareModuleScope;
    frontend.prepareModuleScope = [this, previous](const ModuleName& module, const ScopePtr& scope, bool autocomplete) {
        if (previous)
            previous(module, scope, autocomplete);
        beginModule(module);
    };
    for (const char* name : {"send", "sendColor"})
    {
        auto* shader = getMutable<ExternType>(state.shader);
        auto found = shader->props.find(name);
        if (found == shader->props.end() || !found->second.readTy)
            throw std::runtime_error("Missing real shader method");
        auto method = follow(*found->second.readTy);
        auto marker = std::make_shared<SendMarker>(std::string_view(name) == "sendColor");
        if (auto intersection = get<IntersectionType>(method))
        {
            // The catalog documents vector and matrix forms separately,
            // but their actual ordinary Lua signatures are identical. Do
            // not make upstream overload resolution ambiguous for dynamic
            // string names. Only remove proven exact monomorphic duplicates.
            std::vector<TypeId> unique;
            for (TypeId overload : intersection)
            {
                overload = follow(overload);
                auto function = get<FunctionType>(overload);
                if (!function || !function->generics.empty() || !function->genericPacks.empty())
                    throw std::runtime_error("Unexpected polymorphic shader method overload");
                if (std::none_of(unique.begin(), unique.end(), [&](TypeId previous) {
                    return exactOverload(previous, overload);
                }))
                {
                    unique.push_back(overload);
                    attachMagicFunction(overload, marker);
                }
            }
            if (unique.size() != intersection->parts.size())
            {
                TypeId replacement = unique.size() == 1 ? unique.front() : arena.addType(IntersectionType{std::move(unique)});
                persist(replacement);
                auto& property = found->second;
                if (property.writeTy && follow(*property.writeTy) == method)
                    property.writeTy = replacement;
                property.readTy = replacement;
            }
        }
        else if (get<FunctionType>(method))
            attachMagicFunction(method, marker);
        else
            throw std::runtime_error("Unexpected shader send method type");
    }
}

inline const SendMarker* sendMarker(TypeId type)
{
    type = follow(type);
    if (const auto* fn = get<FunctionType>(type))
        return fn->magic ? dynamic_cast<SendMarker*>(fn->magic.get()) : nullptr;
    if (auto overload = get<IntersectionType>(type))
    {
        const SendMarker* marker = nullptr;
        for (TypeId part : overload)
        {
            auto next = sendMarker(part);
            if (!next || (marker && marker->color != next->color))
                return nullptr;
            marker = next;
        }
        return marker;
    }
    return nullptr;
}

enum class Shape { Number, Boolean, Vector, BooleanVector, Matrix, Texture, Unknown };
struct ShapeInfo
{
    Shape kind = Shape::Unknown;
    size_t size = 0;
};

inline ShapeInfo shape(const std::string& type)
{
    if (type == "number" || type == "float" || type == "int" || type == "uint")
        return {Shape::Number, 0};
    if (type == "bool")
        return {Shape::Boolean, 0};
    for (size_t n = 2; n <= 4; ++n)
    {
        const auto size = std::to_string(n);
        if (type == "vec" + size || type == "ivec" + size || type == "uvec" + size)
            return {Shape::Vector, n};
        if (type == "bvec" + size)
            return {Shape::BooleanVector, n};
        if (type == "mat" + size)
            return {Shape::Matrix, n};
    }
    if (type == "Image" || type == "ArrayImage" || type == "CubeImage" || type == "VolumeImage" ||
        type == "sampler2D" || type == "sampler2DArray" || type == "samplerCube" || type == "sampler3D")
        return {Shape::Texture, 0};
    return {};
}

inline bool subclass(TypeId type, TypeId parent)
{
    auto actual = get<ExternType>(follow(type));
    auto expected = get<ExternType>(follow(parent));
    return actual && expected && isSubclass(actual, expected);
}

inline bool dynamicData(TypeId actual, const ShaderContracts& state, size_t depth = 0)
{
    if (depth > 32)
        return true;
    actual = follow(actual);
    if (get<AnyType>(actual) || get<UnknownType>(actual) || get<ErrorType>(actual) || subclass(actual, state.data))
        return true;
    if (auto unionType = get<UnionType>(actual))
        return std::any_of(unionType->options.begin(), unionType->options.end(), [&](TypeId member) {
            return dynamicData(member, state, depth + 1);
        });
    return false;
}

inline bool rejected(TypeId actual, ShapeInfo expected, const ShaderContracts& state, size_t depth = 0)
{
    if (depth > 32 || expected.kind == Shape::Unknown || dynamicData(actual, state))
        return false;
    actual = follow(actual);
    if (get<NeverType>(actual) || get<FreeType>(actual) || get<GenericType>(actual) ||
        get<BlockedType>(actual) || get<TypeFunctionInstanceType>(actual))
        return false;
    if (auto unionType = get<UnionType>(actual))
        return std::all_of(unionType->options.begin(), unionType->options.end(), [&](TypeId member) {
            return rejected(member, expected, state, depth + 1);
        });
    if (auto primitive = get<PrimitiveType>(actual))
    {
        if (primitive->type == PrimitiveType::Number || primitive->type == PrimitiveType::String)
            return expected.kind != Shape::Number && !(primitive->type == PrimitiveType::String && expected.kind == Shape::Matrix);
        if (primitive->type == PrimitiveType::Boolean)
            return expected.kind != Shape::Boolean;
        if (primitive->type == PrimitiveType::Table)
            return expected.kind != Shape::Vector && expected.kind != Shape::BooleanVector && expected.kind != Shape::Matrix;
        return true;
    }
    if (auto singleton = get<SingletonType>(actual))
        return get<BooleanSingleton>(singleton) ? expected.kind != Shape::Boolean : expected.kind != Shape::Number;
    if (get<ExternType>(actual))
        return !(expected.kind == Shape::Texture && subclass(actual, state.texture)) &&
            !(expected.kind == Shape::Matrix && expected.size == 4 && subclass(actual, state.transform));
    if (auto table = get<TableType>(actual))
    {
        if (expected.kind == Shape::Number || expected.kind == Shape::Boolean || expected.kind == Shape::Texture)
            return true;
        if (!table->indexer)
            return false; // runtime layout not provable
        const auto item = table->indexer->indexResultType;
        if (expected.kind == Shape::Matrix)
            return rejected(item, {Shape::Number, 0}, state, depth + 1) &&
                rejected(item, {Shape::Vector, expected.size}, state, depth + 1);
        return rejected(item, {expected.kind == Shape::BooleanVector ? Shape::Boolean : Shape::Number, 0}, state, depth + 1);
    }
    if (get<MetatableType>(actual) || get<IntersectionType>(actual))
        return false; // dynamic layout/conservative intersection boundary
    return get<FunctionType>(actual) != nullptr;
}

inline std::optional<TypeId> checkedValue(const Module& module, const AstExpr* expr)
{
    if (auto pack = module.astTypePacks.find(expr))
        if (auto type = first(*pack))
            return type;
    if (auto type = module.astTypes.find(expr))
        return *type;
    return std::nullopt;
}

inline bool rejected(const Module& module, const AstExpr* expr, ShapeInfo expected, const ShaderContracts& state, size_t depth = 0)
{
    if (depth > 32)
        return false;
    if (auto group = expr->as<AstExprGroup>())
        return rejected(module, group->expr, expected, state, depth + 1);
    if (auto table = expr->as<AstExprTable>())
    {
        if (expected.kind == Shape::Number || expected.kind == Shape::Boolean || expected.kind == Shape::Texture)
            return true;
        std::vector<const AstExpr*> values;
        for (const auto& item : table->items)
        {
            if (item.kind != AstExprTable::Item::List)
                return false;
            values.push_back(item.value);
        }
        if (!values.empty() && (values.back()->is<AstExprCall>() || values.back()->is<AstExprVarargs>()))
            return false;
        if (expected.kind == Shape::Vector || expected.kind == Shape::BooleanVector)
        {
            if (values.size() < expected.size)
                return true;
            for (size_t i = 0; i < expected.size; ++i)
                if (rejected(module, values[i], {expected.kind == Shape::BooleanVector ? Shape::Boolean : Shape::Number, 0}, state, depth + 1))
                    return true;
            return false;
        }
        if (expected.kind == Shape::Matrix)
        {
            const bool rows = !values.empty() && values.front()->is<AstExprTable>();
            const size_t required = rows ? expected.size : expected.size * expected.size;
            if (values.size() < required)
                return true;
            for (size_t i = 0; i < required; ++i)
                if (rejected(module, values[i], rows ? ShapeInfo{Shape::Vector, expected.size} : ShapeInfo{Shape::Number, 0}, state, depth + 1))
                    return true;
            return false;
        }
    }
    if (auto actual = checkedValue(module, expr))
        return rejected(*actual, expected, state, depth + 1);
    return false;
}

inline Json span(Location location)
{
    return {{"start", {location.begin.line, location.begin.column}}, {"end", {location.end.line, location.end.column}}};
}

struct UniformReference
{
    std::optional<std::string> exact;
    std::string prefix, suffix;
    const AstLocal* variable = nullptr;
};

inline const AstExpr* ungroup(const AstExpr* expression)
{
    return tua_assets::staticExpression(expression);
}

inline std::optional<std::string> knownString(const Module& module, const AstExpr* expression)
{
    if (auto literal = tua_ecs_spike::literal(expression))
        return literal;
    if (auto type = checkedValue(module, expression))
        if (auto singleton = get<StringSingleton>(get<SingletonType>(follow(*type))))
            return singleton->value;
    return std::nullopt;
}

inline bool validMatrixLayout(std::string_view layout)
{
    return layout == "row" || layout == "column";
}

inline bool resolvedFunction(const Module& module, const AstExprCall& call, TypeId expected)
{
    auto actual = module.astOriginalCallTypes.find(call.func);
    return actual && expected && follow(*actual) == follow(expected);
}

inline const AstLocal* variable(const Module& module, const AstExpr* expression, const ShaderContracts& state)
{
    expression = ungroup(expression);
    if (auto local = expression->as<AstExprLocal>())
        return local->local;
    if (auto call = expression->as<AstExprCall>(); call && call->args.size == 1 &&
        resolvedFunction(module, *call, state.toStringFunction))
        if (auto local = ungroup(call->args.data[0])->as<AstExprLocal>())
            return local->local;
    return nullptr;
}

inline bool concatParts(const AstExpr* expression, std::vector<const AstExpr*>& parts, size_t depth = 0)
{
    if (depth > 64 || parts.size() >= 64)
        return false;
    expression = ungroup(expression);
    if (auto binary = expression->as<AstExprBinary>(); binary && binary->op == AstExprBinary::Concat)
        return concatParts(binary->left, parts, depth + 1) && concatParts(binary->right, parts, depth + 1);
    parts.push_back(expression);
    return true;
}

inline std::optional<UniformReference> reference(const Module& module, const AstExpr* expression, const ShaderContracts& state)
{
    expression = ungroup(expression);
    if (auto literal = tua_ecs_spike::literal(expression))
        return UniformReference{*literal, {}, {}, nullptr};
    if (auto call = expression->as<AstExprCall>(); call && call->args.size == 2 &&
        resolvedFunction(module, *call, state.stringFormat))
    {
        auto format = tua_ecs_spike::literal(ungroup(call->args.data[0]));
        if (!format)
            return std::nullopt;
        auto at = format->find('%');
        if (at != std::string::npos && at + 1 < format->size() &&
            ((*format)[at + 1] == 'd' || (*format)[at + 1] == 'i') &&
            format->find('%', at + 1) == std::string::npos)
            return UniformReference{std::nullopt, format->substr(0, at), format->substr(at + 2),
                variable(module, call->args.data[1], state)};
        return std::nullopt;
    }
    auto binary = expression->as<AstExprBinary>();
    if (!binary || binary->op != AstExprBinary::Concat)
        return std::nullopt;
    std::vector<const AstExpr*> parts;
    if (!concatParts(binary, parts))
        return std::nullopt;
    UniformReference result;
    bool seen = false;
    for (auto part : parts)
    {
        if (auto literal = tua_ecs_spike::literal(part))
            (seen ? result.suffix : result.prefix) += *literal;
        else if (seen)
            return std::nullopt;
        else
        {
            seen = true;
            result.variable = variable(module, part, state);
        }
    }
    if (!seen || (result.prefix.empty() && result.suffix.empty()))
        return std::nullopt;
    return result;
}

inline std::optional<long long> wholeNumber(const AstExpr* expression)
{
    expression = ungroup(expression);
    bool negative = false;
    if (auto unary = expression->as<AstExprUnary>(); unary && unary->op == AstExprUnary::Minus)
    {
        negative = true;
        expression = ungroup(unary->expr);
    }
    auto number = expression->as<AstExprConstantNumber>();
    if (!number || !std::isfinite(number->value) || std::trunc(number->value) != number->value ||
        std::abs(number->value) > 1000000)
        return std::nullopt;
    return static_cast<long long>(negative ? -number->value : number->value);
}

// Bounded, shared post-check domain rule. This consumes actual checked
// upstream receiver/operand TypeIds and literal AST spans; no ordinary
// expression inference or alternate type checker.
inline CheckedFacts checkModule(ShaderContracts& state, const SourceModule& source, const Module& module)
{
    struct Visitor : AstVisitor
    {
        ShaderContracts& state;
        const Module& module;
        CheckedFacts facts;
        std::map<const AstLocal*, std::vector<long long>> loopValues;
        std::map<const AstLocal*, std::set<std::string>> uniformGuards;
        Visitor(ShaderContracts& state, const Module& module) : state(state), module(module) {}

        void issue(Location location, const std::string& code, const std::string& message)
        {
            facts.diagnostics.push_back({{"module", module.name}, {"span", span(location)}, {"origin", "asset"}, {"code", code}, {"message", message},
                {"severity", code == "TL2014" ? "warning" : "error"}});
        }

        bool visit(AstStatFor* loop) override
        {
            loop->from->visit(this);
            loop->to->visit(this);
            if (loop->step)
                loop->step->visit(this);
            const auto from = wholeNumber(loop->from);
            const auto to = wholeNumber(loop->to);
            const auto step = loop->step ? wholeNumber(loop->step) : std::optional<long long>{1};
            if (from && to && step && *step)
            {
                std::vector<long long> values;
                for (long long value = *from; *step > 0 ? value <= *to : value >= *to; value += *step)
                {
                    if (values.size() >= 64)
                    {
                        values.clear();
                        break;
                    }
                    values.push_back(value);
                }
                if (!values.empty())
                    loopValues.emplace(loop->var, std::move(values));
            }
            loop->body->visit(this);
            loopValues.erase(loop->var);
            return false;
        }

        bool visit(AstStatIf* branch) override
        {
            // A direct positive check proves availability only for this
            // binding and name, and only while executing its then branch.
            const auto* call = ungroup(branch->condition)->as<AstExprCall>();
            if (!call || !call->self || call->args.size != 1)
                return true;
            const auto* method = call->func->as<AstExprIndexName>();
            if (!method || method->index != "hasUniform")
                return true;
            const auto* receiver = ungroup(method->expr)->as<AstExprLocal>();
            auto type = module.astTypes.find(method->expr);
            auto name = tua_ecs_spike::literal(ungroup(call->args.data[0]));
            if (!receiver || !type || !state.identifier(*type) || !name)
                return true;

            branch->condition->visit(this);
            auto binding = receiver->local;
            bool added = uniformGuards[binding].insert(*name).second;
            branch->thenbody->visit(this);
            if (auto guard = uniformGuards.find(binding); added && guard != uniformGuards.end())
            {
                guard->second.erase(*name);
                if (guard->second.empty())
                    uniformGuards.erase(guard);
            }
            if (branch->elsebody)
                branch->elsebody->visit(this);
            return false;
        }

        bool visit(AstExprFunction* function) override
        {
            if (uniformGuards.empty())
                return true;
            // A closure may run after the guarded block has finished.
            decltype(uniformGuards) outer;
            outer.swap(uniformGuards);
            function->body->visit(this);
            outer.swap(uniformGuards);
            return false;
        }

        void invalidate(AstExpr* target)
        {
            if (auto local = target->as<AstExprLocal>())
            {
                loopValues.erase(local->local);
                uniformGuards.erase(local->local);
            }
        }

        bool visit(AstStatAssign* assign) override
        {
            for (auto target : assign->vars)
                invalidate(target);
            return true;
        }

        bool visit(AstStatCompoundAssign* assign) override
        {
            invalidate(assign->var);
            return true;
        }

        void loader(AstExprCall& call, const LoaderMarker& marker)
        {
            AssetIds ids;
            Json literals = Json::array();
            const Asset* only = nullptr;
            for (size_t i = marker.firstPath(); i < call.args.size; ++i)
            {
                const auto* literal = tua_assets::staticExpression(call.args.data[i])->as<AstExprConstantString>();
                if (!literal)
                    continue;
                std::string value(literal->value.data, literal->value.size);
                if (value.size() > 1024 * 1024)
                    continue;
                // A Lua string can contain arbitrary bytes. Never send an
                // invalid JSON UTF-8 literal across the owned boundary.
                Json encoded = value;
                try { (void)encoded.dump(); }
                catch (const Json::type_error&)
                {
                    issue(literal->location, "TL2004", "Shader source/path is not valid UTF-8");
                    continue;
                }
                literals.push_back({{"literal", std::move(value)}, {"span", span(literal->location)},
                    {"raw", literal->quoteStyle == AstExprConstantString::QuotedRaw}});
                if (const auto* asset = state.lookup(module.name, *literal))
                {
                    ids.push_back(asset->id);
                    only = asset;
                }
            }
            if (literals.empty())
                return;
            facts.loaders.push_back({{"assets", ids}, {"span", span(call.location)}, {"literals", std::move(literals)},
                {"helper", marker.helper()}, {"scanner", marker.scanner()}});
            const bool oneStage = call.args.size == marker.firstPath() + 1 ||
                (!marker.scanner() && !marker.helper() && call.args.size == 2 && tua_assets::staticExpression(call.args.data[1])->is<AstExprConstantNil>());
            if (ids.size() == 1 && oneStage && only && only->missingEntryPoint)
                issue(call.args.data[marker.firstPath()]->location, "TL2017", "Shader source defines neither effect nor position");
        }

        void checkLayoutWithoutUniform(const AstExprCall& call)
        {
            if (call.args.size < 3)
                return;
            const auto* value = ungroup(call.args.data[1]);
            const auto layout = knownString(module, value);
            if (!layout || validMatrixLayout(*layout))
                return;
            const auto payload = checkedValue(module, ungroup(call.args.data[2]));
            if (!payload)
                return;
            const auto ty = follow(*payload);
            const auto* primitive = get<PrimitiveType>(ty);
            if (getTableType(ty) || (primitive && primitive->type == PrimitiveType::Table) || subclass(ty, state.transform))
                issue(value->location, "TL2015", "Expected 'row' or 'column' shader matrix layout");
        }

        bool visit(AstExprCall* call) override
        {
            if (auto resolved = module.astOriginalCallTypes.find(call->func))
                if (auto function = get<FunctionType>(follow(*resolved)); function && function->magic)
                    if (auto marker = dynamic_cast<LoaderMarker*>(function->magic.get()))
                        loader(*call, *marker);
            auto method = call->func->as<AstExprIndexName>();
            if (!call->self || !method)
                return true;
            auto original = module.astOriginalCallTypes.find(call->func);
            const auto* marker = original ? sendMarker(*original) : nullptr;
            if (!marker)
                return true;
            auto receiver = module.astTypes.find(method->expr);
            auto ids = receiver ? state.identifier(*receiver) : std::nullopt;
            if (!ids)
            {
                if (!marker->color)
                    checkLayoutWithoutUniform(*call);
                return true;
            }
            state.used(module.name, *ids);
            const Location location = call->args.size ? tua_assets::staticExpression(call->args.data[0])->location : call->argLocation;
            auto uniformRef = call->args.size ? reference(module, call->args.data[0], state) : std::nullopt;
            if (uniformRef)
            {
                try
                {
                    (void)Json::array({uniformRef->exact.value_or(""), uniformRef->prefix, uniformRef->suffix}).dump();
                }
                catch (const Json::type_error&)
                {
                    issue(location, "TL2013", "Shader uniform name is not valid UTF-8");
                    uniformRef.reset();
                }
            }
            Json fact{{"assets", *ids}, {"name", uniformRef && uniformRef->exact ? Json(*uniformRef->exact) : Json(nullptr)},
                {"span", span(location)}, {"color", marker->color}};
            if (uniformRef && !uniformRef->exact)
            {
                fact["prefix"] = uniformRef->prefix;
                fact["suffix"] = uniformRef->suffix;
            }
            facts.sends.push_back(std::move(fact));
            const auto* uniformModel = state.model(*ids);
            if (!uniformRef || !uniformModel)
            {
                if (!marker->color)
                    checkLayoutWithoutUniform(*call);
                return true;
            }
            ++state.calls;
            std::vector<std::string> candidates;
            if (uniformRef->exact)
                candidates.push_back(*uniformRef->exact);
            else if (auto loop = loopValues.find(uniformRef->variable); loop != loopValues.end())
            {
                for (auto value : loop->second)
                    candidates.push_back(uniformRef->prefix + std::to_string(value) + uniformRef->suffix);
            }
            else
            {
                for (const auto& [name, _] : *uniformModel)
                    if (name.size() > uniformRef->prefix.size() + uniformRef->suffix.size() &&
                        name.compare(0, uniformRef->prefix.size(), uniformRef->prefix) == 0 &&
                        name.compare(name.size() - uniformRef->suffix.size(), uniformRef->suffix.size(), uniformRef->suffix) == 0)
                        candidates.push_back(name);
                if (candidates.empty())
                {
                    issue(location, "TL2013", "Shader has no uniform matching '" + uniformRef->prefix + "…" + uniformRef->suffix + "'");
                    return true;
                }
            }
            const auto* local = ungroup(method->expr)->as<AstExprLocal>();
            auto guard = local ? uniformGuards.find(local->local) : uniformGuards.end();
            bool guarded = guard != uniformGuards.end() && uniformRef->exact && guard->second.count(*uniformRef->exact);
            const Uniform* uniform = nullptr;
            std::string name;
            bool different = false;
            for (const auto& candidate : candidates)
            {
                auto found = uniformModel->find(candidate);
                if (found == uniformModel->end())
                {
                    issue(location, "TL2013", "Shader has no uniform '" + candidate + "'");
                    different = true;
                    continue;
                }
                if (!found->second.read && !guarded)
                    issue(location, "TL2014", "Shader uniform '" + candidate + "' is unread");
                if (!uniform)
                {
                    uniform = &found->second;
                    name = candidate;
                }
                else if (uniform->type != found->second.type || uniform->arraySuffix != found->second.arraySuffix)
                    different = true;
            }
            if (!uniform || different)
                return true; // mixed pattern contracts cannot prove a value mismatch
            auto expected = shape(uniform->type);
            if (marker->color)
            {
                if (uniform->type != "vec3" && uniform->type != "vec4")
                {
                    issue(location, "TL2015", "sendColor requires vec3 or vec4 uniform '" + name + "'");
                    return true;
                }
                expected = {Shape::Vector, uniform->type == "vec4" ? 4u : 3u};
            }
            size_t begin = 1;
            if (call->args.size > begin)
            {
                const auto* value = ungroup(call->args.data[begin]);
                const auto actual = checkedValue(module, value);
                if (expected.kind == Shape::Matrix)
                {
                    const auto layout = knownString(module, value);
                    if (layout && !validMatrixLayout(*layout))
                    {
                        issue(value->location, "TL2015", "Expected 'row' or 'column' matrix layout for shader uniform '" + name + "'");
                        return true;
                    }
                    if (layout || (actual && isString(*actual)))
                    {
                        ++begin;
                        if (begin == call->args.size)
                        {
                            issue(value->location, "TL2015", "Missing matrix value for shader uniform '" + name + "'");
                            return true;
                        }
                    }
                }
                if (begin < call->args.size)
                    if (auto payload = checkedValue(module, ungroup(call->args.data[begin])); payload && dynamicData(*payload, state))
                        return true;
            }
            const auto count = uniform->arraySuffix.empty() ? std::optional<size_t>{1} : uniform->arrayLen;
            if (!count)
                return true;
            for (size_t i = begin; i < call->args.size && i - begin < *count; ++i)
                if (rejected(module, call->args.data[i], expected, state))
                    issue(call->args.data[i]->location, "TL2015", "Invalid value for shader uniform '" + name + "' (" + uniform->type + ")");
            return true;
        }
        bool visit(AstType*) override { return false; }
    } visitor{state, module};
    source.root->visit(&visitor);
    return std::move(visitor.facts);
}
} // namespace tua_shader
