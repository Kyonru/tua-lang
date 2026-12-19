"""Check both the configured and rendered documentation navigation."""

from html.parser import HTMLParser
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


def check_nav(entries, pages):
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
        doc = ROOT / "docs" / source
        text = doc.read_text(encoding="utf-8")
        metadata = re.match(r"\A---\n(.*?)\n---\n", text, re.DOTALL)
        assert metadata and re.search(r"^icon:\s*\S+", metadata[1], re.MULTILINE), (
            f"{source} needs a navigation icon"
        )
        pages.append((name, page_url(source), is_group))
        if is_group:
            check_nav(value[1:], pages)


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


def main():
    config = tomllib.loads((ROOT / "zensical.toml").read_text(encoding="utf-8"))
    pages = []
    check_nav(config["project"]["nav"], pages)

    # The homepage includes the complete sidebar, including collapsed branches.
    rendered = NavLinks()
    rendered.feed((ROOT / "site/index.html").read_text(encoding="utf-8"))
    for name, url, is_group in pages:
        assert (name, url, True) in rendered.links, (
            f"{name} must link to /{url} with its icon"
        )
        if is_group:
            assert name in rendered.toggles, f"{name} needs a separate expansion toggle"
    groups = sum(is_group for _, _, is_group in pages)
    print(f"Verified {len(pages)} navigation icons and {groups} clickable section overviews")


if __name__ == "__main__":
    main()
