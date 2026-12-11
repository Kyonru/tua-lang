#!/usr/bin/env python3
"""Stock Lua localization fallback, runtime closure, and adopted CLI contracts."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

CONFIG = '''language = "luau"
source = "src"
out = "build"
main = "main.tua"
target = "lua51"

[i18n]
enabled = true
default_locale = "en"
fallback_locale = "en"

[[i18n.catalogs]]
locale = "en"
path = "locales/en.lua"

[[i18n.catalogs]]
locale = "fr"
path = "locales/fr.lua"
'''
ENGLISH = '''return {
  en = {
    menu = {
      greeting = "Hello %{name}!",
      lines = { "First", "Second" },
      mixed = "English",
      only = "Fallback",
    },
    hud = {
      coins = {
        one = "%{count} coin",
        other = "%{count} coins",
      },
    },
  },
}
'''
FRENCH = '''return {
  fr = {
    menu = {
      greeting = "Bonjour %{name}!",
      lines = { "Premier", "Deuxième" },
      mixed = { "Français" },
    },
    hud = {
      coins = {
        one = "%{count} pièce",
        other = "%{count} pièces",
      },
    },
  },
}
'''
MAIN = '''local explicit = require("tuai18n")
assert(explicit == I18n)
local greeting: string = I18n.t("menu.greeting", { name = "Ada" }, "fr-CA")
assert(greeting == "Bonjour Ada!")
assert(I18n.getLocale() == "en")
I18n.setLocale("fr")
local lines = I18n.t("menu.lines")
local first: string = lines[1]
assert(first == "Premier" and #lines == 2)
local coins: string = I18n.t("hud.coins", { count = 3 })
assert(coins == "3 pièces")
local fallback: string = I18n.t("menu.only")
assert(fallback == "Fallback")
local mixed: I18nTranslation = I18n.t("menu.mixed")
assert(type(mixed) == "table" and mixed[1] == "Français")
local function lookup(key: I18nKey): I18nTranslation
  return I18n.t(key)
end
assert(lookup("menu.only") == "Fallback")
local missing: string = "menu." .. "missing"
assert(I18n.t(missing) == nil)
local locales = I18n.getLocales()
assert(locales[1] == "en" and locales[2] == "fr")
assert(I18n.dialogue("scene.missing", "Welcome %{name}", { name = "Ada" }, "fr") == "Welcome Ada")
print("localized stock runtime passed")
'''


def command(binary, directory, *args, success=True):
    result = subprocess.run([str(binary), *args], cwd=directory, text=True, capture_output=True, timeout=60)
    assert (result.returncode == 0) == success, (args, result.stdout, result.stderr)
    return {"stdout": result.stdout, "stderr": result.stderr, "status": result.returncode}


def write_project(project, main=MAIN):
    (project / "src/locales").mkdir(parents=True)
    (project / "tua.toml").write_text(CONFIG)
    (project / "src/main.tua").write_text(main)
    (project / "src/locales/en.lua").write_text(ENGLISH)
    (project / "src/locales/fr.lua").write_text(FRENCH)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tua", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--puc51", type=Path, required=True)
    parser.add_argument("--luajit", type=Path, required=True)
    parser.add_argument("--stylua", type=Path)
    args = parser.parse_args()
    binary = args.tua.resolve()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    game = out / "game"
    write_project(game)
    report = {"check": command(binary, game, "check"),
              "format": command(binary, game, "fmt"),
              "formatCheck": command(binary, game, "fmt", "--check"),
              "build": command(binary, game, "build")}
    report["plainLuaFormat"] = command(binary, game, "fmt", "--check", "src/locales/en.lua", "src/locales/fr.lua")
    if args.stylua:
        report["standaloneStyLua"] = command(args.stylua.resolve(), game, "--check", "src/locales")
    runtime = game / "build"
    assert (runtime / "tuai18n.lua").is_file()
    assert (runtime / "tuai18n_config.lua").is_file()
    assert (runtime / "smiti18n/init.lua").is_file()
    assert (runtime / "tuadialogue/text.lua").is_file()
    report["puc51"] = command(args.puc51.resolve(), runtime, "main.lua")
    report["luajit"] = command(args.luajit.resolve(), runtime, "main.lua")
    assert "localized stock runtime passed" in report["puc51"]["stdout"]
    assert "localized stock runtime passed" in report["luajit"]["stdout"]
    first = {str(path.relative_to(runtime)): hashlib.sha256(path.read_bytes()).hexdigest()
             for path in runtime.rglob("*.lua")}
    report["cachedBuild"] = command(binary, game, "build")
    second = {str(path.relative_to(runtime)): hashlib.sha256(path.read_bytes()).hexdigest()
              for path in runtime.rglob("*.lua")}
    assert first == second

    plain = out / "unused"
    write_project(plain, "return 1\n")
    report["unused"] = command(binary, plain, "build")
    for module in ("tuai18n.lua", "tuai18n_config.lua", "tuadialogue/text.lua", "smiti18n/init.lua"):
        assert not (plain / "build" / module).exists(), module

    collision = out / "collision"
    write_project(collision)
    authored = collision / "src/tuai18n_config.lua"
    authored.write_text("return { untouched = true }\n")
    report["collision"] = command(binary, collision, "build", success=False)
    assert authored.read_text() == "return { untouched = true }\n"
    assert not (collision / "build/tuai18n_config.lua").exists()

    negative = out / "negative"
    write_project(negative, '''local wrong: string = I18n.t("menu.lines")
local missing = I18n.t("made.up")
local arguments = I18n.t("menu.greeting", {})
local plural = I18n.t("hud.coins", { count = "bad" })
I18n.setLocale("zz")
return wrong, missing, arguments, plural
''')
    report["negative"] = command(binary, negative, "check", success=False)
    negative_text = report["negative"]["stdout"] + report["negative"]["stderr"]
    for text in ("I18nLines", "unknown i18n key", "needs argument", "numeric count", "no configured catalog"):
        assert text in negative_text, (text, negative_text)
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("Adopted I18n stock Lua runtime, inference, fallback, unused and collision controls PASS")


if __name__ == "__main__":
    main()
