// Optional metadata projection from the very same pinned authored AST that
// owns type erasure. The runtime and semantic graph never consume these
// comments. Forms with no faithful LuaCATS representation are preserved as
// explicit Luau documentation rather than weakened to an invented type.
struct LuaCatsAnnotations final : AstVisitor
{
    Source& source;
    Json operations = Json::array();

    explicit LuaCatsAnnotations(Source& source): source(source) {}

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

    Rendered pack(AstTypePack* value, size_t depth)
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

    Rendered ty(AstType* value, size_t depth = 0)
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

    std::string original(const char* label, AstNode* node)
    {
        const auto authored = source.bytes(node->location);
        std::string text(source.slice(authored));
        // Source text is documentation only: quote every line so even a
        // multiline original type cannot introduce executable Lua.
        std::string result = std::string("-- Luau ") + label + ": ";
        for (char c : text)
        {
            if (c == '\r')
                continue;
            result += c;
            if (c == '\n')
                result += "-- ";
        }
        return result;
    }

    void insert(Position position, Range anchor, const std::vector<std::string>& lines)
    {
        if (lines.empty())
            return;
        const size_t at = source.offset(position);
        std::string indent;
        const auto lineStart = source.lines.at(position.line);
        auto prefix = source.text.substr(lineStart, at - lineStart);
        if (std::all_of(prefix.begin(), prefix.end(), [](char c){ return c == ' ' || c == '\t'; }))
            indent = prefix;
        std::string text;
        for (const auto& line : lines)
            text += line + "\n" + indent;
        const Range point{at, at};
        operations.push_back({{"kind", "luacats-annotation"}, {"range", rangeJson(point)}, {"span", source.span(point)},
            {"segments", Json::array({{{"text", text}, {"kind", "luacats-annotation"},
                {"anchor", rangeJson(anchor)}, {"span", source.span(anchor)}}})}});
    }

    bool visit(AstStatTypeAlias* node) override
    {
        auto type = ty(node->type);
        std::vector<std::string> generics;
        bool faithful = node->genericPacks.size == 0;
        for (auto generic : node->generics)
        {
            faithful &= !generic->defaultValue;
            generics.push_back(generic->name.value);
        }
        const auto name = std::string(node->name.value) + (generics.empty() ? std::string{} : "<" + join(generics,", ") + ">");
        insert(node->location.begin, source.bytes(node->location), {type && faithful
            ? "---@alias " + name + " " + *type : original("type alias", node)});
        return false;
    }

    bool visit(AstStatLocal* node) override
    {
        std::vector<std::string> types;
        bool annotated = false, faithful = true;
        for (auto local : node->vars)
        {
            annotated |= local->annotation != nullptr;
            auto translated = ty(local->annotation);
            if (!translated)
                faithful = false;
            else
                types.push_back(*translated);
        }
        if (annotated)
        {
            std::vector<std::string> lines;
            if (faithful)
                lines.push_back("---@type " + join(types, ", "));
            else
                for (auto local : node->vars)
                    if (local->annotation)
                        lines.push_back(original((std::string("local ") + local->name.value).c_str(), local->annotation));
            insert(node->location.begin, source.bytes(node->location), lines);
        }
        return true;
    }

    void function(AstExprFunction* fn, Position position)
    {
        std::vector<std::string> lines, generics;
        for (auto generic : fn->generics)
        {
            if (!generic->defaultValue)
                generics.push_back(generic->name.value);
            else
                lines.push_back(original("generic", generic));
        }
        if (!generics.empty())
            lines.push_back("---@generic " + join(generics, ", "));
        for (auto generic : fn->genericPacks)
            lines.push_back(original("generic pack", generic));
        for (auto arg : fn->args)
            if (arg->annotation)
            {
                auto type = ty(arg->annotation);
                lines.push_back(type ? "---@param " + std::string(arg->name.value) + " " + *type
                    : original((std::string("parameter ") + arg->name.value).c_str(), arg->annotation));
            }
        if (fn->varargAnnotation)
        {
            const auto variadic = fn->varargAnnotation->as<AstTypePackVariadic>();
            auto type = variadic ? ty(variadic->variadicType) : Rendered{};
            lines.push_back(type ? "---@param ... " + *type : original("vararg", fn->varargAnnotation));
        }
        if (fn->returnAnnotation)
        {
            auto type = pack(fn->returnAnnotation, 0);
            if (!type)
                lines.push_back(original("return type", fn->returnAnnotation));
            else if (!type->empty())
                lines.push_back("---@return " + *type);
        }
        insert(position, source.bytes(fn->location), lines);
    }

    bool visit(AstStatLocalFunction* node) override
    {
        function(node->func, node->location.begin);
        node->func->body->visit(this);
        return false;
    }
    bool visit(AstStatFunction* node) override
    {
        function(node->func, node->location.begin);
        node->func->body->visit(this);
        return false;
    }
    bool visit(AstExprFunction* node) override
    {
        function(node, node->location.begin);
        node->body->visit(this);
        return false;
    }
    bool visit(AstType*) override { return false; }
    bool visit(AstTypePack*) override { return false; }
};
