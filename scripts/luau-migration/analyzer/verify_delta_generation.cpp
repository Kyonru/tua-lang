// Deterministic test of cancellation precisely between accepted input
// publication and analyzer invocation. No project code or solver is run.
#include "session_delta.hpp"
#include <cassert>
#include <iostream>

using namespace tua_luau_boundary;

static Json request(uint64_t revision, Json base)
{
    return {{"version", 2u}, {"revision", revision}, {"baseRevision", std::move(base)},
        {"entry", "main.tua"}, {"sourceChanges", Json::object()},
        {"removedSources", Json::array()}, {"edgeChanges", Json::array()},
        {"queries", Json::array()}};
}

int main()
{
    DeltaSession state;
    auto first = request(1, nullptr);
    first["sourceChanges"]["main.tua"] = {{"version", 1u}, {"text", "return 7\n"}};
    first["definitions"] = "";
    first["strictness"] = "strict";
    first["moduleStrictness"] = Json::object();
    first["nativeDomains"] = Json::array();
    first["domainProjection"] = "";
    auto encoded = first.dump();
    uint64_t prepared = 0;
    auto analyze = [&](const DeltaSession& accepted, const Json&) {
        prepared = accepted.contentGeneration;
        return Json{{"status", "checked"}};
    };
    auto result = applyDelta(state, encoded.data(), encoded.size(), [] { return false; }, analyze);
    assert(result.at("status") == "checked");
    assert(state.contentGeneration == 1 && prepared == 1);

    auto edit = request(2, 1u);
    edit["sourceChanges"]["main.tua"] = {{"version", 2u}, {"text", "return 9\n"}};
    encoded = edit.dump();
    unsigned cancellationPolls = 0;
    result = applyDelta(state, encoded.data(), encoded.size(),
        [&] { return ++cancellationPolls == 3; }, analyze);
    assert(result.at("status") == "cancelled" && result.at("acceptedRevision") == 2u);
    assert(state.contentGeneration == 2 && prepared == 1);
    assert(*state.sources.at("main.tua").text == "return 9\n");

    // No new bytes on the retry, but it cannot match the previously
    // prepared generation from before cancellation.
    encoded = request(2, 2u).dump();
    result = applyDelta(state, encoded.data(), encoded.size(), [] { return false; },
        [&](const DeltaSession& accepted, const Json&) {
            assert(accepted.contentGeneration != prepared);
            return analyze(accepted, Json::object());
        });
    assert(result.at("status") == "checked" && prepared == 2);
    std::cout << "PASS cancellation after publication cannot reuse old prepared generation\n";
}
