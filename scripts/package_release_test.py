import tempfile
import tarfile
import unittest
import zipfile
from pathlib import Path

from package_release import changelog_notes, create_server_archive, sha256, write_checksum


def formatter_fixture(root: Path) -> None:
    (root / "vendor").mkdir()
    (root / "vendor/FORMATTER.md").write_text("Formatter notices")
    for package in ("tua-full-moon", "tua-stylua"):
        folder = root / "vendor" / package
        (folder / "src").mkdir(parents=True)
        for name in ("Cargo.toml", "LICENSE.md", "src/lib.rs"):
            (folder / name).write_text(f"{package}: {name}")


class PackageReleaseTests(unittest.TestCase):
    def test_checksum_files_use_portable_lf_line_endings(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            artifact = Path(temp) / "artifact.vsix"
            artifact.write_bytes(b"extension")

            checksum = write_checksum(artifact)

            self.assertEqual(
                checksum.read_bytes(),
                f"{sha256(artifact)}  artifact.vsix\n".encode("utf-8"),
            )

    def test_archives_are_deterministic_and_include_release_metadata(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            formatter_fixture(root)
            for name in ("README.md", "LICENSE", "CHANGELOG.md"):
                (root / name).write_text(name, encoding="utf-8")
            binary = root / "tua.exe"
            binary.write_bytes(b"server")

            first = create_server_archive(
                root, binary, "1.2.3", "x86_64-pc-windows-msvc", root / "first"
            )
            second = create_server_archive(
                root, binary, "1.2.3", "x86_64-pc-windows-msvc", root / "second"
            )

            self.assertEqual(sha256(first), sha256(second))
            self.assertTrue(first.with_name(f"{first.name}.sha256").is_file())
            with zipfile.ZipFile(first) as archive:
                self.assertEqual(
                    sorted(name for name in archive.namelist() if "/third-party/" not in name),
                    [
                        "tua-1.2.3-x86_64-pc-windows-msvc/CHANGELOG.md",
                        "tua-1.2.3-x86_64-pc-windows-msvc/LICENSE",
                        "tua-1.2.3-x86_64-pc-windows-msvc/README.md",
                        "tua-1.2.3-x86_64-pc-windows-msvc/tua.exe",
                    ],
                )

    def test_formatter_sources_are_required_and_packaged(self) -> None:
        from formatter_sources import formatter_source_entries
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            with self.assertRaises(FileNotFoundError):
                formatter_source_entries(root)
            formatter_fixture(root)
            entries = formatter_source_entries(root)
            self.assertEqual(len(entries), 7)
            self.assertIn(("third-party/formatter/tua-stylua/src/lib.rs", b"tua-stylua: src/lib.rs", 0o644), entries)

    def test_tar_archives_are_deterministic_and_executable(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            formatter_fixture(root)
            for name in ("README.md", "LICENSE", "CHANGELOG.md"):
                (root / name).write_text(name, encoding="utf-8")
            binary = root / "tua"
            binary.write_bytes(b"server")

            first = create_server_archive(
                root, binary, "1.2.3", "aarch64-apple-darwin", root / "first"
            )
            second = create_server_archive(
                root, binary, "1.2.3", "aarch64-apple-darwin", root / "second"
            )

            self.assertEqual(sha256(first), sha256(second))
            with tarfile.open(first, "r:gz") as archive:
                executable = archive.getmember("tua-1.2.3-aarch64-apple-darwin/tua")
                self.assertEqual(executable.mode, 0o755)
                self.assertEqual(executable.mtime, 0)

    def test_release_notes_are_extracted_by_exact_version(self) -> None:
        changelog = """# Changelog

## [Unreleased]

Future work.

## [1.2.3] - 2026-07-16

### Added

- Release behavior.

## [1.2.2] - 2026-07-01

- Previous behavior.
"""

        notes = changelog_notes(changelog, "1.2.3")

        self.assertIn("# Tua 1.2.3", notes)
        self.assertIn("Release behavior", notes)
        self.assertNotIn("Previous behavior", notes)

    def test_release_summary_excludes_details_and_links_tagged_changelog(self) -> None:
        notes = changelog_notes(
            "## [1.2.3] - 2026-07-16\n\n### Release summary\n\nOverview.\n\n"
            "#### Highlights\n\n- Main change.\n\n#### Upgrade notes\n\n- Migration.\n\n"
            "### Fixed\n\n- Detailed fix.\n\n## [1.2.2] - 2026-07-01\nPrevious.\n",
            "1.2.3",
        )
        self.assertIn("Overview.", notes)
        self.assertIn("## Highlights", notes)
        self.assertIn("## Upgrade notes", notes)
        self.assertIn("blob/v1.2.3/CHANGELOG.md", notes)
        self.assertIn("SHA256SUMS", notes)
        self.assertNotIn("Detailed fix", notes)
        self.assertNotIn("Previous.", notes)

    def test_summary_heading_without_body_is_rejected(self) -> None:
        with self.assertRaisesRegex(ValueError, "summary.*empty"):
            changelog_notes("## [1.2.3] - 2026-07-16\n\n### Release summary\n", "1.2.3")

    def test_empty_release_summary_is_rejected(self) -> None:
        with self.assertRaisesRegex(ValueError, "summary.*empty"):
            changelog_notes(
                "## [1.2.3] - 2026-07-16\n\n### Release summary\n\n### Fixed\n- Detail.\n",
                "1.2.3",
            )


class NativePreviewTests(unittest.TestCase):
    def test_native_notice_inventory_is_complete_and_detects_corruption(self) -> None:
        import hashlib
        import json
        from smoke_release import verify_native_notices

        names = ["LUAU-LICENSE.txt", "LUAU-LSP-LICENSE.md", "JSON-PACKAGE-LICENSE.txt",
                 "NLOHMANN-NOTICES.txt", "APACHE-2.0.txt", "compiled-components.cdx.json", "cargo-lock"]
        files = {name: name.encode() for name in names}
        files["compiled-components.cdx.json"] = json.dumps({
            "bomFormat": "CycloneDX", "components": [{"name": "fixture"}],
            "dependencies": [{"ref": "fixture"}],
        }).encode()
        manifest = {
            "schemaVersion": 1, "runtimeDependency": False,
            "notices": {name: hashlib.sha256(data).hexdigest() for name, data in files.items()},
        }
        files["components.json"] = json.dumps(manifest).encode()
        read = lambda name: files[name.removeprefix("extension/third-party/luau/")]
        self.assertEqual(verify_native_notices(read, "extension/"), files)
        files["LUAU-LICENSE.txt"] = b"altered"
        with self.assertRaisesRegex(ValueError, "notice mismatch"):
            verify_native_notices(read, "extension/")

    def test_pinned_preparation_is_offline_by_default_and_never_replaces_mismatch(self) -> None:
        from unittest.mock import patch
        from native_distribution import qualified_archives, PINS

        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            with patch("urllib.request.urlopen") as network:
                with self.assertRaisesRegex(ValueError, "Missing pinned archive"):
                    qualified_archives(root)
                network.assert_not_called()
                bad = root / PINS["luau"]["archive"]
                bad.write_bytes(b"not the pinned archive")
                with self.assertRaisesRegex(ValueError, "differs from pin"):
                    qualified_archives(root, fetch=True)
                network.assert_not_called()
                self.assertEqual(bad.read_bytes(), b"not the pinned archive")


if __name__ == "__main__":
    unittest.main()
