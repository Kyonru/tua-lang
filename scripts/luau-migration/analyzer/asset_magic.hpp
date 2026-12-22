// Actual host constructor identity for non-shader asset operations. This
// attaches metadata only: ordinary upstream argument/return checking owns
// the complete LÖVE signature, including overload and generic resolution.
#pragma once

#include "ecs_magic.hpp"
#include <Luau/AstQuery.h>
#include <Luau/AutocompleteTypes.h>
#include <Luau/Frontend.h>
#include <nlohmann/json.hpp>

#include <algorithm>
#include <cctype>
#include <set>
#include <string>
#include <vector>

namespace tua_assets
{
using namespace Luau;
using Json = nlohmann::json;

inline const AstExpr* staticExpression(const AstExpr* expression)
{
    while (expression)
    {
        if (auto group = expression->as<AstExprGroup>())
            expression = group->expr;
        else if (auto assertion = expression->as<AstExprTypeAssertion>())
            expression = assertion->expr;
        else
            break;
    }
    return expression;
}

inline Json span(const Location& location)
{
    return {{"start", {location.begin.line, location.begin.column}},
        {"end", {location.end.line, location.end.column}}};
}

struct Loader final : tua_ecs_spike::NewSolverMagic
{
    std::string kind;
    bool soundMode;

    Loader(std::string kind, bool soundMode = false)
        : kind(std::move(kind))
        , soundMode(soundMode)
    {
    }

    bool infer(const MagicFunctionCallContext&) override
    {
        return false;
    }
};

inline std::optional<TypeId> member(TypeId owner, const char* name)
{
    const auto* table = get<TableType>(follow(owner));
    if (!table)
        return std::nullopt;
    auto it = table->props.find(name);
    if (it == table->props.end() || !it->second.readTy)
        return std::nullopt;
    return follow(*it->second.readTy);
}

inline void attach(TypeId type, const char* kind, bool soundMode = false)
{
    type = follow(type);
    if (const auto* intersection = get<IntersectionType>(type))
    {
        for (TypeId part : intersection->parts)
            attach(part, kind, soundMode);
        return;
    }
    const auto* fn = get<FunctionType>(type);
    if (!fn)
        throw std::runtime_error("Expected trusted asset constructor function");
    if (fn->magic)
        throw std::runtime_error("Conflicting trusted asset constructor hook");
    attachMagicFunction(type, std::make_shared<Loader>(kind, soundMode));
}

// Marks the generated `Assets.new` so string completion in its first argument
// can list the accepted directories.
inline constexpr const char* directoryTag = "tua/assets/directory";

inline void registerHooks(GlobalTypes& globals)
{
    if (auto assets = tua_ecs_spike::lookupHostBinding(globals, "Assets"))
        if (auto constructor = member(*assets, "new"); constructor && get<FunctionType>(*constructor))
            attachTag(*constructor, directoryTag);
    // Real generated stock constructors and implicit wrapper signatures are
    // the only admission points. A shadowed/user-authored newImage or
    // image has no marker, even if its spelling/return type is identical.
    auto love = tua_ecs_spike::lookupHostBinding(globals, "love");
    if (!love)
        return;
    struct Stock
    {
        const char* module;
        const char* method;
        const char* kind;
        bool soundMode;
    };
    constexpr Stock stock[] = {
        {"graphics", "newImage", "image", false},
        {"graphics", "newImageFont", "imageFont", false},
        {"graphics", "newFont", "font", false},
        {"image", "newImageData", "imageData", false},
        {"audio", "newSource", "sound", true},
        {"sound", "newSoundData", "soundData", false},
        {"graphics", "newVideo", "video", false},
        {"video", "newVideoStream", "videoStream", false},
    };
    for (const auto& item : stock)
        if (auto owner = member(*love, item.module))
            if (auto fn = member(*owner, item.method))
                attach(*fn, item.kind, item.soundMode);
    // These definitions are generated using AssetLoaderKind. Shaders have
    // their own native type-contract hook, and non-path constructors such
    // as canvas/quad are deliberately not admitted here.
    for (const char* kind : {"image", "sound", "music", "font", "imageData"})
        if (auto fn = tua_ecs_spike::lookupHostBinding(globals, kind))
            attach(*fn, kind);
}

inline const Loader* marker(TypeId type)
{
    type = follow(type);
    if (const auto* fn = get<FunctionType>(type))
        return fn->magic ? dynamic_cast<const Loader*>(fn->magic.get()) : nullptr;
    if (const auto* intersection = get<IntersectionType>(type))
    {
        // An unresolved overload is still a qualifying loader only if every
        // alternative belongs to the same genuine constructor contract.
        const Loader* first = nullptr;
        for (TypeId part : intersection->parts)
        {
            const Loader* next = marker(part);
            if (!next || (first && (first->kind != next->kind || first->soundMode != next->soundMode)))
                return nullptr;
            first = next;
        }
        return first;
    }
    return nullptr;
}

// Directory aliases are emitted only by core's captured asset catalog. The
// upstream checked receiver must retain that trusted table identity; spelling
// alone cannot turn an authored table into an asset reference.
inline std::optional<std::string> resourceDirectory(TypeId type, const std::string& key, unsigned depth = 0)
{
    if (depth >= 16)
        return std::nullopt;
    type = follow(type);
    if (const auto* table = get<TableType>(type))
    {
        if (table->name && table->name->rfind("TuaAssetDirectory_", 0) == 0 &&
            table->definitionModuleName == "@host" && table->props.count(key))
            return *table->name;
    }
    else if (const auto* intersection = get<IntersectionType>(type))
        for (TypeId part : intersection->parts)
            if (auto directory = resourceDirectory(part, key, depth + 1))
                return directory;
    return std::nullopt;
}

// The trusted directory table inside a checked view or directory type.
inline const TableType* resourceTable(TypeId type, unsigned depth = 0)
{
    if (depth >= 16)
        return nullptr;
    type = follow(type);
    if (const auto* table = get<TableType>(type))
        return table->name && table->name->rfind("TuaAssetDirectory_", 0) == 0 && table->definitionModuleName == "@host"
            ? table
            : nullptr;
    if (const auto* intersection = get<IntersectionType>(type))
        for (TypeId part : intersection->parts)
            if (const auto* table = resourceTable(part, depth + 1))
                return table;
    return nullptr;
}

// Reverse core's alias spelling: `_s` is a slash, `__` an underscore and
// `_xHH` any other byte.
inline std::string resourcePath(const std::string& alias)
{
    const std::string prefix = "TuaAssetDirectory_";
    auto hex = [](char digit) -> int {
        if (digit >= '0' && digit <= '9')
            return digit - '0';
        if (digit >= 'a' && digit <= 'f')
            return digit - 'a' + 10;
        if (digit >= 'A' && digit <= 'F')
            return digit - 'A' + 10;
        return -1;
    };
    std::string path;
    for (size_t i = prefix.size(); i < alias.size(); ++i)
    {
        if (alias[i] == '_' && i + 1 < alias.size() && alias[i + 1] == '_')
        {
            path.push_back('_');
            ++i;
        }
        else if (alias[i] == '_' && i + 1 < alias.size() && alias[i + 1] == 's')
        {
            path.push_back('/');
            ++i;
        }
        else if (alias[i] == '_' && i + 3 < alias.size() && alias[i + 1] == 'x' && hex(alias[i + 2]) >= 0 &&
                 hex(alias[i + 3]) >= 0)
        {
            path.push_back(char(hex(alias[i + 2]) * 16 + hex(alias[i + 3])));
            i += 3;
        }
        else
            path.push_back(alias[i]);
    }
    return path;
}

// How a member is written in source: `.name` or `["name"]`.
inline std::string memberAccess(const std::string& key)
{
    static const std::set<std::string> keywords = {"and", "break", "do", "else", "elseif", "end", "false", "for",
        "function", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while"};
    const bool identifier = !key.empty() && !std::isdigit(static_cast<unsigned char>(key[0])) &&
                            std::all_of(key.begin(), key.end(), [](char c) {
                                return std::isalnum(static_cast<unsigned char>(c)) || c == '_';
                            }) &&
                            !keywords.count(key);
    if (identifier)
        return "`." + key + "`";
    std::string escaped;
    for (char c : key)
    {
        if (c == '"' || c == '\\')
            escaped.push_back('\\');
        escaped.push_back(c);
    }
    return "`[\"" + escaped + "\"]`";
}

inline std::string listed(const std::vector<std::string>& items, const std::string& last)
{
    std::string text;
    for (size_t i = 0; i < items.size(); ++i)
    {
        if (i > 0)
            text += i + 1 == items.size() ? " " + last + " " : ", ";
        text += items[i];
    }
    return text;
}

// Up to eight items, then how many more: "a, b, c and 4 more".
inline std::string sampled(const std::vector<std::string>& items)
{
    if (items.size() <= 8)
        return listed(items, "and");
    std::string text;
    for (size_t i = 0; i < 8; ++i)
        text += (i > 0 ? ", " : "") + items[i];
    return text + " and " + std::to_string(items.size() - 8) + " more";
}

inline constexpr const char* resourceCode = "TL5013";

// Replace upstream's dump of the whole directory type with the member names a
// user can write instead.
inline std::optional<std::string> unknownMemberMessage(const UnknownProperty& error)
{
    const auto* table = resourceTable(error.table);
    if (!table)
        return std::nullopt;
    const auto& key = error.key;
    const auto path = resourcePath(*table->name);
    const std::string where = path.empty() ? "the source root" : "`" + path + "`";
    std::vector<std::string> files;
    std::vector<std::string> sameLetters;
    std::vector<std::string> members;
    for (const auto& [name, property] : table->props)
    {
        (void)property;
        const bool stemMatches = name.size() > key.size() + 1 && name.compare(0, key.size(), key) == 0 &&
                                 name[key.size()] == '.' && name.find('.', key.size() + 1) == std::string::npos;
        if (stemMatches)
            files.push_back(memberAccess(name));
        if (name.size() == key.size() && std::equal(name.begin(), name.end(), key.begin(), [](char a, char b) {
                return std::tolower(static_cast<unsigned char>(a)) == std::tolower(static_cast<unsigned char>(b));
            }))
            sameLetters.push_back(memberAccess(name));
        members.push_back(memberAccess(name));
    }
    if (table->props.count(key + "/"))
        return "Use " + memberAccess(key + "/") + " for the folder `" + key + "` in " + where +
               ". A folder named like a manager method keeps a trailing slash.";
    if (!files.empty())
        return "Use the full filename for `" + key + "` in " + where + ": " + listed(files, "or") +
               ". A short name is used only when it is unique and is not also a folder, filename or manager method.";
    if (!sameLetters.empty())
        return "No asset or folder `" + key + "` in " + where + ". Did you mean " + listed(sameLetters, "or") + "?";
    std::string message = "No asset or folder `" + key + "` in " + where + ".";
    if (!members.empty())
        message += " It has " + sampled(members) + ".";
    return message + " Only image, font, sound, shader and video files become members.";
}

// The directories in the generated `TuaAssetTrees` type, sorted.
inline std::optional<std::vector<std::string>> treeDirectories(const GlobalTypes& globals)
{
    const auto trees = globals.globalScope->lookupType("TuaAssetTrees");
    const auto* table = trees ? get<TableType>(follow(trees->type)) : nullptr;
    if (!table)
        return std::nullopt;
    std::vector<std::string> directories;
    for (const auto& [name, property] : table->props)
    {
        (void)property;
        directories.push_back(name);
    }
    std::sort(directories.begin(), directories.end());
    return directories;
}

// String completion for the tagged `Assets.new` argument.
inline std::optional<AutocompleteEntryMap> directoryCompletions(const GlobalTypes& globals, const std::string& tag)
{
    if (tag != directoryTag)
        return std::nullopt;
    const auto directories = treeDirectories(globals);
    if (!directories)
        return std::nullopt;
    AutocompleteEntryMap entries;
    for (const auto& directory : *directories)
    {
        AutocompleteEntry entry{AutocompleteEntryKind::String};
        entry.typeCorrect = TypeCorrectKind::Correct;
        entries.emplace(directory, std::move(entry));
    }
    return entries;
}

// The directories `Assets.new` accepts, when a mismatch's wanted type is
// exactly the generated `TuaAssetTrees` keys. Anything else is not ours.
inline std::optional<std::vector<std::string>> assetDirectories(Frontend& frontend, TypeId wanted)
{
    auto directories = treeDirectories(frontend.globals);
    if (!directories)
        return std::nullopt;
    std::vector<std::string> offered;
    auto add = [&](TypeId option) {
        const auto* singleton = get<SingletonType>(follow(option));
        const auto* text = singleton ? get<StringSingleton>(singleton) : nullptr;
        if (text)
            offered.push_back(text->value);
        return text != nullptr;
    };
    wanted = follow(wanted);
    if (const auto* options = get<UnionType>(wanted))
    {
        for (TypeId option : options->options)
            if (!add(option))
                return std::nullopt;
    }
    else if (!add(wanted))
        return std::nullopt;
    std::sort(offered.begin(), offered.end());
    if (offered != *directories)
        return std::nullopt;
    return directories;
}

inline std::string normalizedDirectory(std::string directory)
{
    while (directory.rfind("./", 0) == 0)
        directory.erase(0, 2);
    while (directory.size() > 1 && directory.back() == '/')
        directory.pop_back();
    return directory.empty() ? "." : directory;
}

// Replace the list of every accepted directory for an `Assets.new` argument
// with the likely fix, or with `Assets.open` for a directory chosen at runtime.
inline std::optional<std::string> constructorMessage(Frontend& frontend, const TypeError& error)
{
    const auto* mismatch = get<TypeMismatch>(error);
    if (!mismatch)
        return std::nullopt;
    const auto directories = assetDirectories(frontend, mismatch->wantedType);
    const auto source = frontend.getSourceModule(error.moduleName);
    if (!directories || !source)
        return std::nullopt;
    const auto ancestry = findAstAncestryOfPosition(*source, error.location.begin, true);
    for (auto node = ancestry.rbegin(); node != ancestry.rend(); ++node)
    {
        const auto* call = (*node)->as<AstExprCall>();
        if (!call || call->args.size == 0)
            continue;
        const auto* index = call->func->as<AstExprIndexName>();
        const auto* global = index ? index->expr->as<AstExprGlobal>() : nullptr;
        if (!global || global->name != "Assets" || index->index != "new" || call->args.data[0]->location != error.location)
            return std::nullopt;
        const auto* literal = staticExpression(call->args.data[0])->as<AstExprConstantString>();
        // Suggest a real folder before the source root.
        const auto example = directories->size() > 1 && directories->front() == "." ? (*directories)[1]
                                                                                   : directories->front();
        if (!literal)
            return "`Assets.new` needs a literal directory, such as `Assets.new(\"" + example +
                   "\")`, so the compiler can type its files. Use `Assets.open(directory)` for a directory chosen at runtime.";
        const std::string written(literal->value.data, literal->value.size);
        const auto normalized = normalizedDirectory(written);
        if (normalized != written && std::binary_search(directories->begin(), directories->end(), normalized))
            return "Write the directory as `\"" + normalized +
                   "\"`. `Assets.new` takes a path relative to the source root, without `./` or a trailing slash.";
        std::vector<std::string> quoted;
        for (const auto& directory : *directories)
            quoted.push_back("`\"" + directory + "\"`");
        return "No asset directory `" + written + "` under the source root. Directories with assets: " + sampled(quoted) +
               ". Use `Assets.open(directory)` for a directory without supported files or one chosen at runtime.";
    }
    return std::nullopt;
}

// A clearer domain message for an upstream error about typed resources.
inline std::optional<std::string> resourceFinding(Frontend& frontend, const TypeError& error)
{
    if (const auto* property = get<UnknownProperty>(error))
        return unknownMemberMessage(*property);
    return constructorMessage(frontend, error);
}

inline Json capture(const SourceModule& source, const Module& module)
{
    struct Visitor final : AstVisitor
    {
        const Module& module;
        Json facts = Json::array();
        explicit Visitor(const Module& module)
            : module(module)
        {
        }

        bool visit(AstType*) override { return false; } // erased type expressions are not runtime references
        void resourceMember(AstExpr* receiver, const std::string& key, const Location& location, const Location& expression)
        {
            const auto type = module.astTypes.find(receiver);
            if (!type || key.empty() || key.size() > 4096)
                return;
            auto directory = resourceDirectory(*type, key);
            if (!directory || facts.size() >= 131072)
                return;
            // Core resolves the exact file and loader kind using the same
            // catalog that produced the directory's type declaration.
            facts.push_back({{"kind", "image"}, {"literal", nullptr}, {"span", span(location)},
                {"callSpan", span(expression)}, {"invalidUtf8", false},
                {"resourceMember", {{"directory", *directory}, {"key", key}}}});
        }

        bool visit(AstExprIndexName* index) override
        {
            resourceMember(index->expr, index->index.value, index->indexLocation, index->location);
            return true;
        }

        bool visit(AstExprIndexExpr* index) override
        {
            if (const auto* key = staticExpression(index->index)->as<AstExprConstantString>())
                resourceMember(index->expr, std::string(key->value.data, key->value.size), key->location, index->location);
            return true;
        }

        bool visit(AstExprCall* call) override
        {
            if (call->self)
                return true;
            const auto original = module.astOriginalCallTypes.find(call->func);
            const Loader* loader = original ? marker(*original) : nullptr;
            if (!loader)
                return true;
            AstExpr* argument = call->args.size ? call->args.data[0] : nullptr;
            const auto* value = staticExpression(argument);
            const auto* path = value ? value->as<AstExprConstantString>() : nullptr;
            if (value && !path && !value->is<AstExprError>())
                return true; // actual non-string constructor overload
            Json literal = nullptr;
            bool invalidUtf8 = false;
            if (path)
            {
                if (path->value.size > 1024 * 1024)
                    throw std::runtime_error("Asset path literal exceeds owned fact bound");
                literal = std::string(path->value.data, path->value.size);
                try
                {
                    (void)literal.dump();
                }
                catch (const Json::type_error&)
                {
                    // Keep the exact diagnostic site but never place binary
                    // Lua bytes in a JSON string or corrupt the authored path.
                    literal = nullptr;
                    invalidUtf8 = true;
                }
            }
            std::string kind = loader->kind;
            if (loader->soundMode && call->args.size > 1)
                if (const auto* mode = staticExpression(call->args.data[1])->as<AstExprConstantString>())
                    if (std::string_view(mode->value.data, mode->value.size) == "stream")
                        kind = "music";
            if (facts.size() >= 131072)
                throw std::runtime_error("Asset loader fact limit exceeded");
            facts.push_back({{"kind", kind}, {"literal", std::move(literal)},
                {"span", span(path ? path->location : argument ? argument->location : call->argLocation)},
                {"callSpan", span(call->location)}, {"invalidUtf8", invalidUtf8}});
            return true;
        }
    };
    Visitor visitor(module);
    source.root->visit(&visitor);
    return std::move(visitor.facts);
}
} // namespace tua_assets
