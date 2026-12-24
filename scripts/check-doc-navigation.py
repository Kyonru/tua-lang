"""Check both the configured and rendered documentation navigation."""

import argparse
from html.parser import HTMLParser
import json
from pathlib import Path, PurePosixPath
import re
import tomllib
from urllib.parse import unquote, urljoin, urlsplit


ROOT = Path(__file__).resolve().parent.parent


def page_url(source):
    path = PurePosixPath(source)
    if path.name in ("index.md", "README.md"):
        return "" if path.parent == PurePosixPath(".") else path.parent.as_posix()
    return path.with_suffix("").as_posix()


def check_nav(entries, pages, sources, folder=PurePosixPath(".")):
    for entry in entries:
        name, value = next(iter(entry.items()))
        is_group = isinstance(value, list)
        if is_group:
            overview = value[0] if value else {}
            assert set(overview) == {"Overview"}, (
                f"{name} must begin with an Overview page"
            )
            source = overview["Overview"]
            assert isinstance(source, str), f"{name} overview must be a page"
        else:
            source = value
        path = PurePosixPath(source)
        if is_group:
            assert path.name == "index.md" and path.parent != folder, (
                f"{name} needs an index.md in its own subfolder of {folder}"
            )
            assert path.parent.parent == folder, f"{source} must be one folder below {folder}"
        else:
            assert path.parent == folder, f"{source} must be in {folder}"
        assert source not in sources, f"Duplicate navigation entry for {source}"
        sources.add(source)
        doc = ROOT / "docs" / source
        text = doc.read_text(encoding="utf-8")
        metadata = re.match(r"\A---\n(.*?)\n---\n", text, re.DOTALL)
        assert metadata and re.search(r"^icon:\s*\S+", metadata[1], re.MULTILINE), (
            f"{source} needs a navigation icon"
        )
        pages.append((name, page_url(source), is_group))
        if is_group:
            check_nav(value[1:], pages, sources, path.parent)


class NavLinks(HTMLParser):
    def __init__(self):
        super().__init__()
        self.current = None
        self.links = set()
        self.toggles = set()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "a" and "md-nav__link" in attrs.get("class", "").split():
            self.current = {
                "href": attrs.get("href", ""),
                "text": [],
                "icon": False,
            }
        elif tag == "svg" and self.current is not None:
            self.current["icon"] = True
        elif tag == "label" and attrs.get("aria-label", "").startswith("Toggle "):
            self.toggles.add(attrs["aria-label"].removeprefix("Toggle "))

    def handle_data(self, data):
        if self.current is not None:
            self.current["text"].append(data)

    def handle_endtag(self, tag):
        if tag != "a" or self.current is None:
            return
        link = self.current
        self.current = None
        name = " ".join("".join(link["text"]).split())
        url = unquote(urlsplit(urljoin("https://docs.invalid/", link["href"])).path)
        self.links.add((name, url.strip("/"), link["icon"]))


def check_rendered_nav(pages, site):
    # The homepage includes the complete sidebar, including collapsed branches.
    rendered = NavLinks()
    rendered.feed((site / "index.html").read_text(encoding="utf-8"))
    for name, url, is_group in pages:
        assert (name, url, True) in rendered.links, (
            f"{name} must link to /{url} with its icon"
        )
        if is_group:
            assert name in rendered.toggles, f"{name} needs a separate expansion toggle"
    groups = sum(is_group for _, _, is_group in pages)
    print(f"Verified {len(pages)} navigation icons and {groups} clickable section overviews")
    return rendered


def is_plan_url(url):
    path = urlsplit(url).path.strip("/")
    return path == "plans" or path.startswith("plans/")


def check_example_links():
    # Resolve source links against the checkout so moved examples are caught
    # before GitHub Pages publishes links to main.
    pattern = re.compile(
        r"https://github\.com/Kyonru/tua-lang/(?:blob|tree)/main/"
        r"(examples(?:/[^\s)#?>]*)?)(?=[\s)#?>]|$)"
    )
    count = 0
    for doc in (ROOT / "docs").rglob("*.md"):
        for match in pattern.finditer(doc.read_text(encoding="utf-8")):
            relative = unquote(match.group(1))
            assert (ROOT / relative).exists(), f"{doc.relative_to(ROOT)} links to missing {relative}"
            count += 1
    print(f"Verified {count} documentation links to example source paths")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--preview", action="store_true", help="Check the local preview output")
    args = parser.parse_args()

    config = tomllib.loads((ROOT / "zensical.toml").read_text(encoding="utf-8"))
    plans_config = tomllib.loads((ROOT / "docs_support/plans-nav.toml").read_text(encoding="utf-8"))
    pages = []
    plans = []
    sources = set()
    check_nav(config["project"]["nav"], pages, sources)
    check_nav(plans_config["nav"], plans, sources)
    docs = ROOT / "docs"
    missing = {path.relative_to(docs).as_posix() for path in docs.rglob("*.md")} - sources
    assert not missing, f"Pages missing from navigation: {sorted(missing)}"
    check_example_links()
    plan_urls = {url for _, url, _ in plans}
    plan_sources = (ROOT / "docs/plans").rglob("*.md")
    assert plan_urls == {
        page_url(path.relative_to(ROOT / "docs").as_posix()) for path in plan_sources
    }, "Every plan needs a preview navigation entry"

    if args.preview:
        site = ROOT / "target/docs-preview/site"
        check_rendered_nav(pages + plans, site)
        for url in plan_urls:
            assert (site / url / "index.html").is_file(), f"Missing preview route: {url}"
        search = json.loads((site / "search.json").read_text(encoding="utf-8"))
        indexed = {item["location"].split("#", 1)[0].rstrip("/") for item in search["items"]}
        assert plan_urls <= indexed, "Preview search must include all plans"
        print(f"Verified {len(plan_urls)} preview-only plan routes and search entries")
        return

    site = ROOT / "site"
    rendered = check_rendered_nav(pages, site)
    assert all(not is_plan_url(url) for _, url, _ in rendered.links), "Plans in public navigation"
    assert not any(path.is_file() for path in (site / "plans").rglob("*")), "Public plan routes"
    search = json.loads((site / "search.json").read_text(encoding="utf-8"))
    assert all(not is_plan_url(item["location"]) for item in search["items"]), "Plans in public search"
    sitemap = (site / "sitemap.xml").read_text(encoding="utf-8")
    assert "/plans/" not in sitemap, "Plans in public sitemap"
    print(f"Verified all {len(plan_urls)} plans are excluded from the published site")


if __name__ == "__main__":
    main()
