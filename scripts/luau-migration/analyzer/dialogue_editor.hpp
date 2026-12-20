#pragma once

// Explicit DSL editor fact query. Only the checked imported module interface
// and its actual source-owned registry/character origins are observed. This
// is not a second language resolver, and no authored Lua runs.
#include "dialogue_document.hpp"

namespace tua_dialogue
{
class RegistryFacts
{
    Frontend& frontend;
    const Module& module;
    std::shared_ptr<FrontendCancellationToken> cancellation;
    size_t budget = 131072;
    TypeArena scratch;
    std::map<ModuleName, std::map<std::pair<Position, Position>, AstExprTable*>> literalTables;

    bool step()
    {
        if (cancellation && cancellation->requested())
            return false;
        if (!budget--)
            throw std::runtime_error("Dialogue registry editor facts exceed their static bound");
        return true;
    }

    std::optional<TypeId> nonnil(TypeId value, bool& optional)
    {
        value = follow(value);
        if (auto alternatives = get<UnionType>(value))
        {
            std::vector<TypeId> values;
            for (auto item : alternatives->options)
            {
                item = follow(item);
                if (isNil(item))
                    optional = true;
                else
                    values.push_back(item);
            }
            if (values.empty())
                return std::nullopt;
            if (values.size() == 1)
                return values.front();
            return scratch.addType(UnionType{std::move(values)});
        }
        if (isNil(value))
        {
            optional = true;
            return std::nullopt;
        }
        return value;
    }

    void fields(TypeId type, const std::string& prefix, Json& output, size_t depth = 0, bool optional = false,
        std::optional<Identity> declared = std::nullopt)
    {
        if (depth >= 32 || !step())
            return;
        auto payload = nonnil(type, optional);
        if (!payload)
            return;
        if (!prefix.empty())
        {
            if (output.size() >= 8192)
                throw std::runtime_error("Dialogue registry field count exceeds bound");
            auto kind = category(*payload);
            Json item = {{"path", prefix}, {"type", label(*payload)}, {"optional", optional},
                {"scalar", kind != Scalar::Nil && kind != Scalar::Invalid}};
            if (declared)
                item["origin"] = origin(*declared);
            output.push_back(std::move(item));
        }
        if (auto record = get<TableType>(follow(*payload)))
            for (const auto& [name, property] : record->props)
                if (property.readTy)
                    fields(*property.readTy, prefix.empty() ? name : prefix + "." + name, output, depth + 1, optional, declaration(*record, &property));
    }

    Json registryFields(TypeId registry, const char* tag)
    {
        const auto payloads = tua_dialogue::payloads(registry, tag);
        const auto source = get<TableType>(follow(registry));
        const auto owner = source && source->instantiatedTypeParams.size() == 1
            ? get<TableType>(follow(source->instantiatedTypeParams.front())) : nullptr;
        Json output = Json::object();
        for (const auto& [name, type] : payloads)
        {
            Json list = Json::array();
            fields(type, "", list);
            output[name] = {{"type", label(type)}, {"fields", std::move(list)}};
            if (owner)
                if (auto actual = owner->props.find(name); actual != owner->props.end())
                    if (auto at = declaration(*owner, &actual->second))
                        output[name]["origin"] = origin(*at);
        }
        return output;
    }

    Json origin(const Identity& identity)
    {
        return {{"module", identity.module}, {"span", documentSpan(identity.site)}};
    }

    std::optional<Identity> declaration(const TableType& record, const Property* property = nullptr)
    {
        if (record.definitionModuleName.empty())
            return std::nullopt;
        auto owner = frontend.getSourceModule(record.definitionModuleName);
        if (!owner)
            return std::nullopt;
        auto location = property && property->location ? *property->location : record.definitionLocation;
        if (location.begin == location.end)
            return std::nullopt;
        return Identity{record.definitionModuleName, location};
    }

    AstExprTable* authoredLiteral(const TableType& record)
    {
        if (record.definitionModuleName.empty())
            return nullptr;
        auto found = literalTables.find(record.definitionModuleName);
        if (found == literalTables.end())
        {
            if (literalTables.size() >= 128)
                throw std::runtime_error("Dialogue character origin module count exceeds bound");
            auto& index = literalTables[record.definitionModuleName];
            if (const auto owner = frontend.moduleResolver.getModule(record.definitionModuleName))
                for (const auto& [expression, _] : owner->astTypes)
                {
                    if (!step())
                        return nullptr;
                    if (auto table = expression->as<AstExprTable>())
                        index.emplace(std::pair{table->location.begin, table->location.end}, const_cast<AstExprTable*>(table));
                }
            found = literalTables.find(record.definitionModuleName);
        }
        const auto value = found->second.find({record.definitionLocation.begin, record.definitionLocation.end});
        return value == found->second.end() ? nullptr : value->second;
    }

    std::optional<std::string> literalField(TypeId type, const char* name)
    {
        auto member = property(type, name);
        const auto record = get<TableType>(follow(type));
        if (!member || !record)
            return std::nullopt;
        if (const auto singleton = get<SingletonType>(follow(*member)))
            if (const auto value = get<StringSingleton>(singleton))
                return value->value;
        // Only a source-owned literal initializer is previewed; a computed
        // string remains unknown instead of executing the module.
        if (auto source = authoredLiteral(*record))
            return fieldString(source, name);
        return std::nullopt;
    }

    bool requiredString(TypeId record, const char* name)
    {
        auto value = property(record, name);
        return value && !isOptional(follow(*value)) && category(*value) == Scalar::String;
    }

    bool optionalString(TypeId record, const char* name)
    {
        auto value = property(record, name);
        return !value || isNil(follow(*value)) || category(*value) == Scalar::String;
    }

    bool isCharacter(TypeId type)
    {
        const auto record = get<TableType>(follow(type));
        return record && requiredString(type, "name") && optionalString(type, "nameKey") && optionalString(type, "portrait") && optionalString(type, "font");
    }

    bool isExpression(TypeId type)
    {
        const auto record = get<TableType>(follow(type));
        return record && !record->indexer && requiredString(type, "portrait") && optionalString(type, "animation") &&
            std::all_of(record->props.begin(), record->props.end(), [](const auto& entry) {
                return entry.first == "portrait" || entry.first == "animation";
            });
    }

    Json character(TypeId type, const TableType& owner, const Property& declared)
    {
        Json result = {{"type", label(type)}, {"expressions", Json::object()}};
        if (auto at = declaration(owner, &declared))
            result["origin"] = origin(*at);
        else if (auto record = get<TableType>(follow(type)); record)
            if (auto at = declaration(*record))
                result["origin"] = origin(*at);
        for (const auto key : {"name", "nameKey", "portrait", "color", "font"})
            if (auto value = literalField(type, key))
                result[key] = *value;
        if (auto record = get<TableType>(follow(type)))
            if (auto table = authoredLiteral(*record))
            {
                if (auto value = field(table, "color"))
                {
                    if (tua_ecs_spike::literal(unwrapGroup(value)))
                        result["colorOrigin"] = origin(Identity{record->definitionModuleName, unwrapGroup(value)->location});
                }
                else
                    result["colorTableOrigin"] = origin(Identity{record->definitionModuleName, table->location});
            }
        if (auto speech = property(type, "speech"))
        {
            Json profile = {{"compatible", validSpeechProfile(*speech)}};
            if (profile["compatible"] == true)
                for (const auto key : {"sampleSet", "cadence"})
                    if (auto value = literalField(*speech, key))
                        profile[key] = *value;
            result["speechProfile"] = std::move(profile);
        }
        if (auto expressions = property(type, "expressions"))
            if (auto table = get<TableType>(follow(*expressions)); table && !table->indexer)
                for (const auto& [name, item] : table->props)
                {
                    if (!step())
                        break;
                    if (!item.readTy || !isExpression(*item.readTy))
                        continue;
                    Json expression = {{"type", label(*item.readTy)}};
                    if (auto at = declaration(*table, &item))
                        expression["origin"] = origin(*at);
                    else if (auto value = get<TableType>(follow(*item.readTy)); value)
                        if (auto at = declaration(*value))
                            expression["origin"] = origin(*at);
                    for (const auto key : {"portrait", "animation"})
                        if (auto value = literalField(*item.readTy, key))
                            expression[key] = *value;
                    result["expressions"][name] = std::move(expression);
                }
        return result;
    }

public:
    RegistryFacts(Frontend& frontend, const Module& module,
        std::shared_ptr<FrontendCancellationToken> cancellation = {})
        : frontend(frontend), module(module), cancellation(std::move(cancellation)) {}

    Json capture()
    {
        Json result = {
            {"contextFields", Json::array()}, {"events", Json::object()}, {"actions", Json::object()},
            {"origins", Json::object()}, {"characters", Json::object()},
        };
        if (!module.returnType)
            return result;
        const auto [returns, _] = flatten(module.returnType);
        if (returns.empty())
            return result;
        auto source = follow(returns.front());
        const auto record = get<TableType>(source);
        if (!record)
            return result;
        if (auto at = identity(source, kContext); at && record->instantiatedTypeParams.size() == 4)
        {
            result["origins"]["context"] = origin(*at);
            fields(record->instantiatedTypeParams[0], "context", result["contextFields"]);
            fields(record->instantiatedTypeParams[1], "locals", result["contextFields"]);
        }
        else if (auto at = identity(source, kEvents))
        {
            result["origins"]["events"] = origin(*at);
            result["events"] = registryFields(source, kEvents);
        }
        else if (auto at = identity(source, kActions))
        {
            result["origins"]["actions"] = origin(*at);
            result["actions"] = registryFields(source, kActions);
        }
        else if (!record->indexer)
        {
            if (record->props.size() > kMaxNames)
                throw std::runtime_error("Dialogue character export count exceeds its static qualification bound");
            for (const auto& [name, member] : record->props)
                if (step() && member.readTy && isCharacter(*member.readTy))
                    result["characters"][name] = character(*member.readTy, *record, member);
        }
        return result;
    }
};
}
