// Optional metadata projection from the very same pinned authored AST that
// owns type erasure. The runtime and semantic graph never consume these
// comments. Forms with no faithful LuaCATS representation are preserved as
// explicit Luau documentation rather than weakened to an invented type.
struct LuaCatsAnnotations final : AstVisitor, private tua_luacats::Type
{
    Source& source;
    Json operations = Json::array();

    explicit LuaCatsAnnotations(Source& source): source(source) {}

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
