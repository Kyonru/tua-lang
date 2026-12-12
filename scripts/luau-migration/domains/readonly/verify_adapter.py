#!/usr/bin/env python3
"""Actual shared production session for erased deep borrowed views."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from verify_delta import Session, delta
from verify_editor_intelligence import initial


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    fixture = HERE / "fixtures"
    read = lambda name: (fixture / (name + ".luau")).read_text()
    sources = {
        "main.luau": read("import"),
        "factory.luau": read("factory"),
        "ordinary.luau": "return 2\n",
    }
    edges = [{"from": "main.luau", "literal": "factory", "to": "factory.luau"}]
    request = initial(sources, "main.luau", [], edges=edges)
    evidence = {}
    with Session(args.library) as session:
        evidence["cold"] = cold = session(request)
        assert cold["status"] == "checked" and not cold["diagnostics"], cold
        assert set(cold["metrics"]["checkedModules"]) == {"main.luau", "factory.luau"}
        evidence["warm"] = warm = session(delta(1,1) | {"entry": "main.luau", "queries": []})
        assert warm["status"] == "checked" and not warm["diagnostics"] and not warm["metrics"]["checkedModules"], warm
        evidence["edit"] = edit = session(delta(2,1) | {"entry": "main.luau", "queries": [],
            "sourceChanges": {"main.luau": {"version": 20, "text": read("import-negative")}}})
        assert edit["status"] == "checked" and not edit["metrics"]["frontendRebuilt"], edit
        assert edit["metrics"]["checkedModules"] == ["main.luau"], edit
        messages = [item["message"] for item in edit["diagnostics"]]
        assert len(messages) == 3 and any("read-only" in item for item in messages) and any("Read-only view" in item for item in messages), edit
        assert all(item["module"] == "main.luau" for item in edit["diagnostics"]), edit
        evidence["warmEdit"] = warm_edit = session(delta(2,2) | {"entry": "main.luau", "queries": []})
        assert warm_edit["diagnostics"] == edit["diagnostics"] and not warm_edit["metrics"]["checkedModules"], warm_edit
    for name, wanted in (("generic", 0), ("generic-leak", 2), ("generic-wrapper", 0), ("generic-wrapper-negative", 6), ("owner-write", 0), ("owner-write-negative", 2), ("assign", 3), ("deep-negative", 17), ("alias-negative", 1), ("library", 0), ("library-shadow", 0), ("library-negative", 8)):
        with Session(args.library) as session:
            # table.clear is intentionally unavailable on the stock
            # production target. The isolated upstream test covers it.
            authored = read(name).replace("table.clear(view)\n", "")
            result = session(initial({"main.luau": authored}, "main.luau", []))
            assert result["status"] == "checked" and len(result["diagnostics"]) == wanted, result
            evidence[name] = result
    with Session(args.library) as session:
        sources = {"main.luau": read("generic-wrapper-import"),
                   "generic-wrapper-factory.luau": read("generic-wrapper-factory")}
        edges = [{"from": "main.luau", "literal": "generic-wrapper-factory",
                  "to": "generic-wrapper-factory.luau"}]
        evidence["genericImport"] = cold = session(initial(sources, "main.luau", [], edges=edges))
        assert cold["status"] == "checked" and not cold["diagnostics"], cold
        evidence["genericImportEdit"] = edit = session(delta(2, 1) | {
            "entry": "main.luau", "queries": [],
            "sourceChanges": {"main.luau": {"version": 20, "text": read("generic-wrapper-import-negative")}}})
        assert edit["status"] == "checked" and len(edit["diagnostics"]) == 2, edit
        assert edit["metrics"]["checkedModules"] == ["main.luau"] and not edit["metrics"]["frontendRebuilt"], edit
        evidence["genericImportWarm"] = warm = session(delta(2, 2) | {"entry": "main.luau", "queries": []})
        assert warm["diagnostics"] == edit["diagnostics"] and not warm["metrics"]["checkedModules"], warm
    args.evidence.parent.mkdir(parents=True, exist_ok=True)
    args.evidence.write_text(json.dumps(evidence, indent=2, ensure_ascii=False) + "\n")
    print("Production native readonly borrowed views, generic flow, mutation and warm overlay PASS")


if __name__ == "__main__":
    main()
