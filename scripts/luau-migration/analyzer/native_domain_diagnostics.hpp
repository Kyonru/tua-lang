#pragma once

#include <Luau/Error.h>

#include <optional>
#include <string>
#include <string_view>
#include <utility>

namespace tua_domain_diagnostics
{
// Keep domain findings in the same upstream error stream so source
// attribution, dependency checks and cancellations retain their normal
// behavior. The native boundary removes this private marker before transport.
inline constexpr std::string_view prefix = "\x1f" "tua-domain:";

inline Luau::GenericError error(std::string_view code, const std::string& message)
{
    std::string tagged(prefix);
    tagged.append(code);
    tagged.push_back(' ');
    tagged += message;
    return Luau::GenericError{std::move(tagged)};
}

struct Finding
{
    std::string_view code;
    std::string_view message;
};

inline std::optional<Finding> finding(const Luau::TypeError& error)
{
    const auto generic = Luau::get<Luau::GenericError>(error);
    if (!generic || generic->message.compare(0, prefix.size(), prefix) != 0)
        return std::nullopt;
    const std::string_view text(generic->message);
    const auto split = text.find(' ', prefix.size());
    if (split == std::string_view::npos)
        return std::nullopt;
    return Finding{text.substr(prefix.size(), split - prefix.size()), text.substr(split + 1)};
}
} // namespace tua_domain_diagnostics
