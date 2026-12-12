// Included in the pinned native syntax-operation extractor's private
// namespace, after Source/Operation/Piece. These independently validated
// checked Vec2 recipes are optional optimization inputs, not type facts
// inferred by this parse-only stage.
namespace tua_vector_operations
{
inline Position position(const Json& value)
{
    if (!value.is_array() || value.size() != 2 || !value[0].is_number_unsigned() || !value[1].is_number_unsigned()
        || value[0].get<uint64_t>() > UINT32_MAX || value[1].get<uint64_t>() > UINT32_MAX)
        throw std::runtime_error("Invalid checked Vec2 source position");
    return Position{value[0].get<unsigned>(), value[1].get<unsigned>()};
}
inline Range range(Source& source, const Json& value)
{
    return source.bytes(Location{position(value.at("start")), position(value.at("end"))});
}
inline bool same(Range a, Range b) { return a.begin == b.begin && a.end == b.end; }
inline bool commentFree(Source& source, Range interval)
{
    auto token = std::lower_bound(source.tokens.begin(), source.tokens.end(), interval.begin,
        [](const Token& token, size_t at){return token.range.end <= at;});
    for (;token != source.tokens.end() && token->range.begin < interval.end;++token)
        if (token->type == Lexeme::Comment || token->type == Lexeme::BlockComment) return false;
    return true;
}
inline bool pureLiteral(const Operation& operation)
{
    return (operation.kind == "number-literal" || operation.kind == "string-escape")
        && operation.parts.size() == 1 && !operation.parts.front().copy;
}
inline bool factoryName(std::string_view name)
{
    constexpr std::string_view prefix = "__tua_vecfusion_";
    return name.size() > prefix.size() && name.size() <= 128 && name.substr(0,prefix.size()) == prefix
        && std::all_of(name.begin(),name.end(),[](unsigned char c){return std::isalnum(c) || c == '_';});
}

inline void adopt(Source& source, std::vector<Operation>& operations, std::vector<Piece>& prelude, const Json& facts)
{
    if (facts.is_null()) return;
    const auto& candidates = facts.at("operations");
    if (!candidates.is_array() || candidates.size() > 4096)
        throw std::runtime_error("Invalid checked Vec2 recipe count");
    if (candidates.empty()) return;
    const auto constructor = facts.at("constructor").get<std::string>();
    if (!factoryName(constructor) || source.names.count(constructor))
        throw std::runtime_error("Checked Vec2 constructor name conflicts with actual source");
    // Keep the optional optimization bounded independently of the ordinary
    // native syntax path, including worst-case dense annotated files.
    if (operations.size() > 4000000 / candidates.size()) return;
    std::vector<bool> removed(operations.size());
    std::vector<Operation> accepted;
    size_t cursor = 0, totalParts = 0;
    for (const auto& candidate : candidates)
    {
        const auto interval = range(source,candidate.at("span"));
        if (interval.begin < cursor || interval.begin >= interval.end)
            throw std::runtime_error("Out-of-order checked Vec2 recipes");
        cursor = interval.end;
        const auto& segments = candidate.at("segments");
        if (!segments.is_array() || segments.empty() || (totalParts += segments.size()) > 32768)
            throw std::runtime_error("Invalid checked Vec2 recipe segments");
        Operation fused{interval,"vector-fusion",{}, {}};
        for (const auto& segment : segments)
        {
            if (segment.contains("copy"))
            {
                const auto fragment = range(source,segment.at("copy"));
                if (!contains(interval,fragment) || fragment.begin >= fragment.end)
                    throw std::runtime_error("Invalid checked Vec2 source copy");
                fused.parts.push_back(copy(fragment));
            }
            else
            {
                const auto anchor = range(source,segment.at("anchor"));
                const auto text = segment.at("text").get<std::string>();
                if (!contains(interval,anchor) || anchor.begin >= anchor.end || text.empty() || text.size() > 1024)
                    throw std::runtime_error("Invalid checked Vec2 generated segment");
                fused.parts.push_back(gen(text,anchor,"vector-fusion"));
            }
        }
        if (!commentFree(source,interval)) continue;
        std::vector<size_t> replace;
        bool qualified = true;
        for (size_t i=0;i<operations.size() && qualified;++i)
        {
            if (removed[i]) continue;
            const auto& native = operations[i];
            if (!overlaps(interval,native.range)) continue;
            if (same(interval,native.range))
            {
                // Whole checked compound recipe replaces the ordinary
                // compound syntax operation, not any separately owned
                // copied child literal/identifier operations.
                if (native.kind == "compound-assignment" || native.kind == "cast") replace.push_back(i);
                else qualified = false;
                continue;
            }
            if (contains(native.range,interval))
            {
                // An outer continue/if/etc recipe must copy this complete
                // authored interval exactly once, never a split/duplicate.
                size_t copies=0;
                for (const auto& part:native.parts)
                    if (part.copy && overlaps(part.range,interval))
                    {
                        if (!contains(part.range,interval)) {qualified=false;break;}
                        ++copies;
                    }
                if (copies!=1) qualified=false;
                continue;
            }
            if (!contains(interval,native.range)) {qualified=false;continue;}
            size_t copies=0;
            bool split=false;
            for (const auto& part:fused.parts)
                if (part.copy && overlaps(part.range,native.range))
                {
                    if (!contains(part.range,native.range)) split=true;
                    else ++copies;
                }
            // The checked optimization intentionally erases comment-free
            // annotations and assertions around replaced scalar/vector
            // arithmetic. A cast copied as a whole source read remains a
            // normal nested syntax operation.
            if ((!copies || split) && (native.kind=="erase-type" || native.kind=="cast"))
            {
                if (!commentFree(source,native.range)) qualified=false;
                else replace.push_back(i);
                continue;
            }
            if (split || !copies) {qualified=false;continue;}
            const bool identifierRename = native.kind=="continue-local" && native.parts.size()==1 && !native.parts.front().copy;
            if (copies > 1 && !identifierRename && !pureLiteral(native)) qualified=false;
        }
        if (!qualified) continue; // ordinary syntax recipe remains exact
        for (size_t i:replace) removed[i]=true;
        accepted.push_back(std::move(fused));
    }
    if (accepted.empty()) return;
    std::vector<Operation> composed;
    composed.reserve(operations.size()+accepted.size());
    for (size_t i=0;i<operations.size();++i)
        if (!removed[i]) composed.push_back(std::move(operations[i]));
    for (auto& fused:accepted) composed.push_back(std::move(fused));
    operations=std::move(composed);
    prelude.push_back(gen("local "+constructor+" = require(\"brinevector\")\n",{0,0},"vector-fusion",false));
}
} // namespace tua_vector_operations
