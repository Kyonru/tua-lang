#pragma once

#include <Luau/Ast.h>

#include <algorithm>
#include <cctype>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace tua_luacats
{
using namespace Luau;

// Convert representable upstream type syntax to LuaCATS.
struct Type
{
    using Rendered = std::optional<std::string>;

    static std::string join(const std::vector<std::string>& parts, const char* separator)
    {
        std::string result;
        for (const auto& part : parts)
        {
            if (!result.empty())
                result += separator;
            result += part;
        }
        return result;
    }

    static std::string quoteLiteral(std::string_view value)
    {
        std::string result = "\"";
        for (unsigned char byte : value)
        {
            if (byte == '\"' || byte == '\\')
                result += std::string("\\") + char(byte);
            else if (byte >= 32 && byte <= 126)
                result += char(byte);
            else
            {
                result += '\\';
                result += char('0' + byte / 100);
                result += char('0' + (byte / 10) % 10);
                result += char('0' + byte % 10);
            }
        }
        return result + "\"";
    }

    static Rendered pack(AstTypePack* value, size_t depth)
    {
        if (!value || depth > 64)
            return std::nullopt;
        if (auto explicitPack = value->as<AstTypePackExplicit>())
        {
            std::vector<std::string> parts;
            for (AstType* type : explicitPack->typeList.types)
            {
                auto rendered = ty(type, depth + 1);
                if (!rendered)
                    return std::nullopt;
                parts.push_back(*rendered);
            }
            if (explicitPack->typeList.tailType)
            {
                auto tail = pack(explicitPack->typeList.tailType, depth + 1);
                if (!tail)
                    return std::nullopt;
                parts.push_back(*tail);
            }
            return join(parts, ", ");
        }
        // A generic or open return pack is not a LuaCATS homogeneous vararg.
        return std::nullopt;
    }

    static Rendered ty(AstType* value, size_t depth = 0)
    {
        if (!value || depth > 64)
            return std::nullopt;
        if (auto ref = value->as<AstTypeReference>())
        {
            std::string name;
            if (ref->prefix)
                name = std::string(ref->prefix->value) + ".";
            name += ref->name.value;
            std::vector<std::string> parameters;
            for (const auto& parameter : ref->parameters)
            {
                if (!parameter.type)
                    return std::nullopt;
                auto translated = ty(parameter.type, depth + 1);
                if (!translated)
                    return std::nullopt;
                parameters.push_back(*translated);
            }
            if (!parameters.empty())
                name += "<" + join(parameters, ", ") + ">";
            return name;
        }
        if (auto literal = value->as<AstTypeSingletonString>())
            return quoteLiteral({literal->value.data, literal->value.size});
        if (auto literal = value->as<AstTypeSingletonBool>())
            return literal->value ? "true" : "false";
        if (auto group = value->as<AstTypeGroup>())
        {
            if (auto inner = ty(group->type, depth + 1))
                return "(" + *inner + ")";
            return std::nullopt;
        }
        if (auto table = value->as<AstTypeTable>())
        {
            std::vector<std::string> fields;
            for (const auto& property : table->props)
            {
                if (property.access != AstTableAccess::ReadWrite)
                    return std::nullopt;
                auto type = ty(property.type, depth + 1);
                if (!type)
                    return std::nullopt;
                const std::string name = property.name.value;
                bool identifier = !name.empty() && std::all_of(name.begin(),name.end(), [](unsigned char c) {
                    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_';
                }) && !std::isdigit(static_cast<unsigned char>(name.front()));
                fields.push_back((identifier ? name : "[" + quoteLiteral(name) + "]") + ": " + *type);
            }
            if (auto indexer = table->indexer)
            {
                if (indexer->access != AstTableAccess::ReadWrite)
                    return std::nullopt;
                auto key = ty(indexer->indexType, depth + 1);
                auto type = ty(indexer->resultType, depth + 1);
                if (!key || !type)
                    return std::nullopt;
                if (fields.empty())
                    return "table<" + *key + ", " + *type + ">";
                fields.push_back("[" + *key + "]: " + *type);
            }
            return "{ " + join(fields, ", ") + " }";
        }
        const auto composite = [&](const auto& parts, const char* separator)->Rendered {
            std::vector<std::string> values;
            for (auto part : parts)
            {
                auto translated = ty(part, depth + 1);
                if (!translated)
                    return std::nullopt;
                values.push_back(*translated);
            }
            return "(" + join(values, separator) + ")";
        };
        if (auto unionType = value->as<AstTypeUnion>())
            return composite(unionType->types, " | ");
        if (auto intersection = value->as<AstTypeIntersection>())
            return composite(intersection->types, " & ");
        if (auto fn = value->as<AstTypeFunction>())
        {
            if (fn->genericPacks.size || fn->attributes.size)
                return std::nullopt;
            std::vector<std::string> generic, args;
            for (auto parameter : fn->generics)
            {
                if (parameter->defaultValue)
                    return std::nullopt;
                generic.push_back(parameter->name.value);
            }
            for (size_t i = 0; i < fn->argTypes.types.size; ++i)
            {
                auto arg = ty(fn->argTypes.types.data[i], depth + 1);
                if (!arg)
                    return std::nullopt;
                std::string name = i < fn->argNames.size && fn->argNames.data[i]
                    ? fn->argNames.data[i]->first.value : "arg" + std::to_string(i + 1);
                args.push_back(name + ": " + *arg);
            }
            if (fn->argTypes.tailType)
            {
                const auto variadic = fn->argTypes.tailType->as<AstTypePackVariadic>();
                if (!variadic)
                    return std::nullopt;
                auto arg = ty(variadic->variadicType, depth + 1);
                if (!arg)
                    return std::nullopt;
                args.push_back("...: " + *arg);
            }
            const auto returns = pack(fn->returnTypes, depth + 1);
            if (!returns)
                return std::nullopt;
            return "fun" + (generic.empty() ? std::string{} : "<" + join(generic, ", ") + ">")
                + "(" + join(args, ", ") + ")" + (returns->empty() ? std::string{} : ": " + *returns);
        }
        // typeof(expr), user type functions, and other representations
        // without a faithful LuaCATS syntax are preserved verbatim below.
        return std::nullopt;
    }
};
}
