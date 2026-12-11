#pragma once

#include <nlohmann/json.hpp>

#include <cstddef>
#include <string>

namespace tua_luau_lowering
{
// Owned, parse/compile-only result. No AST pointers, filesystem activity or
// project code execution cross this boundary. Target requirements are
// deliberately unresolved until the shared checked host/module facts qualify
// them. Rejected plans contain no operations.
nlohmann::json planOperations(const std::string& source);
}

// Native library export. The returned string is owned by the C++ adapter
// and must be released with tua_luau_spike_free.
extern "C" char* tua_luau_lowering_plan(const char* source, std::size_t length);
