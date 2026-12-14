#!/usr/bin/env python3
"""Production native boundary for checked generated dialogue-role modules."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parents[1] / "analyzer"))
from verify_delta import Session, delta  # noqa: E402
from verify_editor_intelligence import initial  # noqa: E402

MAIN = '''local registry = require("factory")
local document = require("scene")
local player = registry.context.new(document, {
  allowed = true,
  player = { coins = 5 },
}, {
  handlers = {
    purchase = function(payload, request)
      local item: string = payload.item
      local id: string = request.actionId
      return item == "shell"
    end,
  },
})
local facts = player:getContext()
local allowed: boolean = facts.allowed
local checkpoint = player:checkpoint()
local visits: number = checkpoint.locals.visits
return allowed, visits
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    fixture = HERE / "fixtures"
    definitions = (ROOT / "vendor/runtime/tuasave.contract.d.luau").read_text() + "\n" + (ROOT / "vendor/runtime/tuadialogue.contract.d.luau").read_text()
    sources = {
        "main.tua": MAIN,
        "scene.tdialogue": (fixture / "projected.luau").read_text(),
        "factory.luau": (fixture / "factory.luau").read_text(),
        "ordinary.tua": "return 3\n",
    }
    edges = [{"from":"main.tua","literal":"factory","to":"factory.luau"},
             {"from":"main.tua","literal":"scene","to":"scene.tdialogue"},
             {"from":"scene.tdialogue","literal":"factory","to":"factory.luau"}]
    request = initial(sources, "main.tua", [], definitions=definitions, edges=edges)
    request["sourceChanges"]["scene.tdialogue"]["role"] = "dialogue-interface"
    request["nativeDomains"] = ["game"]
    evidence = {}
    with Session(args.library) as session:
        evidence["cold"] = cold = session(request)
        assert cold["status"] == "checked" and not cold["diagnostics"], cold
        assert set(cold["metrics"]["checkedModules"]) == {"factory.luau", "scene.tdialogue", "main.tua"}
        evidence["document"] = document = session(delta(1,1) | {"entry":"scene.tdialogue","queries":[]})
        assert document["status"] == "checked" and not document["metrics"]["checkedModules"] and not document["diagnostics"], document
        schemas = document["dialogueContracts"]
        assert schemas["events"]["notice"]["fields"][0]["type"] == "number"
        assert schemas["actions"]["purchase"]["fields"][0]["type"] == "string"
        assert schemas["origins"]["context"]["module"] == "factory.luau"
        evidence["edit"] = edited = session(delta(2,1) | {"entry":"scene.tdialogue","queries":[],
            "sourceChanges":{"factory.luau":{"version":20,"text":(fixture / "factory-edited.luau").read_text()}}})
        assert edited["status"] == "checked" and not edited["metrics"]["frontendRebuilt"], edited
        assert set(edited["metrics"]["checkedModules"]) == {"factory.luau", "scene.tdialogue"}
        assert len([d for d in edited["diagnostics"] if d["code"] == "TL5012"]) == 5, edited
        assert edited["dialogueContracts"]["events"]["notice"]["fields"][0]["type"] == "string"
        evidence["warmEdit"] = warm = session(delta(2,2) | {"entry":"scene.tdialogue","queries":[]})
        assert warm["dialogueContracts"] == edited["dialogueContracts"] and not warm["metrics"]["checkedModules"] and warm["diagnostics"] == edited["diagnostics"]
    args.evidence.parent.mkdir(parents=True, exist_ok=True)
    args.evidence.write_text(json.dumps(evidence, ensure_ascii=False, indent=2) + "\n")
    print("Production Dialogue source-role checking, retained contracts and overlay PASS")


if __name__ == "__main__":
    main()
