#!/usr/bin/env python3
"""Production ABI: retained native localization contracts and explicit use graph."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from verify_delta import Session, delta  # noqa: E402
from verify_editor_intelligence import initial  # noqa: E402


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    fixture = HERE / "fixtures"
    defs = (ROOT / "vendor/runtime/tuai18n.contract.d.luau").read_text()
    sources = {
        "entry.tua": "return 1\n",
        "main.tua": (fixture / "main.luau").read_text(),
        "translate": (fixture / "translate.luau").read_text(),
        "ordinary": "return { n = 3 }\n",
        "wrapper.tua": (fixture / "wrapper.luau").read_text(),
        "wrapped.tua": 'local read = require("wrapper")\nreturn read("menu.greeting", "fr")\n',
        "unrelated.luau": "return 4\n",
    }
    edges = [{"from":"main.tua", "literal":"translate", "to":"translate"},
             {"from":"main.tua", "literal":"ordinary", "to":"ordinary"},
             {"from":"wrapped.tua", "literal":"wrapper", "to":"wrapper.tua"}]
    query = {"id":"uses","line":0,"column":0,"complete":False,"operation":"i18n-uses"}
    request = initial(sources, "entry.tua", [query], definitions=defs, edges=edges)
    request["nativeDomains"] = ["game"]
    request["i18nCatalog"] = json.loads((fixture / "catalog.json").read_text())
    evidence = {}
    with Session(args.library) as session:
        evidence["cold"] = cold = session(request)
        assert cold["status"] == "checked" and not cold["diagnostics"], cold
        assert set(cold["i18nUses"]) == {"main.tua", "translate", "wrapped.tua"}, cold
        assert "unrelated.luau" not in cold["metrics"]["checkedModules"]
        evidence["warm"] = warm = session(delta(1,1) | {"entry":"entry.tua","queries":[query]})
        assert warm["status"] == "checked" and warm["i18nUses"] == cold["i18nUses"] and not warm["metrics"]["checkedModules"], warm
        evidence["edited"] = edited = session(delta(2,1) | {"entry":"main.tua","queries":[query],
            "i18nCatalog":json.loads((fixture / "catalog-edited.json").read_text())})
        assert edited["status"] == "checked" and not edited["metrics"]["frontendRebuilt"], edited
        assert set(edited["metrics"]["i18nCatalogDirtyModules"]) == {"main.tua", "translate", "wrapped.tua"}
        assert not ({"entry.tua","ordinary","unrelated.luau"} & set(edited["metrics"]["checkedModules"])), edited
        assert len([d for d in edited["diagnostics"] if "I18nLines" in d["message"]]) == 2, edited
        assert edited["metrics"]["receivedSources"] == 0
    args.evidence.parent.mkdir(parents=True, exist_ok=True)
    args.evidence.write_text(json.dumps(evidence, indent=2) + "\n")
    print("Production native localization use graph and dirty catalog delta PASS")


if __name__ == "__main__":
    main()
