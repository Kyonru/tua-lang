"""Generate a local preview configuration from the public documentation config."""

from pathlib import Path
import tomllib


ROOT = Path(__file__).resolve().parent.parent
PUBLIC_CONFIG = ROOT / "zensical.toml"
PLANS_NAV = ROOT / "docs_support/plans-nav.toml"
PREVIEW_CONFIG = ROOT / ".zensical-preview.toml"
NAV_MARKER = "  # Local preview navigation is inserted here."


def main():
    public_text = PUBLIC_CONFIG.read_text(encoding="utf-8")
    plans_text = PLANS_NAV.read_text(encoding="utf-8")
    public = tomllib.loads(public_text)["project"]
    plans = tomllib.loads(plans_text)["nav"]

    # Keep the public settings and the preview-only navigation in one place each.
    assert public_text.count(NAV_MARKER) == 1
    assert plans_text.startswith("nav = [\n") and plans_text.endswith("]\n")
    plans_entries = plans_text.removeprefix("nav = [\n").removesuffix("]\n").rstrip()
    preview_text = public_text.replace(NAV_MARKER, plans_entries)
    preview_text = preview_text.replace(
        "[project]\n", '[project]\nsite_dir = "target/docs-preview/site"\n', 1
    )
    preview = tomllib.loads(preview_text)["project"]
    assert preview["nav"] == public["nav"] + plans
    assert preview["draft_docs"] == public["draft_docs"]
    PREVIEW_CONFIG.write_text(preview_text, encoding="utf-8")


if __name__ == "__main__":
    main()
