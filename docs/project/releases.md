---
icon: lucide/package-check
---

# Releases And Compatibility

Tua coordinates the Rust crates, `tua` CLI, language server, and VS Code
extension under one version. Use matching extension and server versions,
especially when selecting a custom server binary.

## Published Channels

- [GitHub Releases](https://github.com/Kyonru/tua/releases) ship the
  standalone `tua` archives, platform VSIX packages, per-file checksums, and
  the combined `SHA256SUMS` manifest.
- [Visual Studio Marketplace](https://marketplace.visualstudio.com/items?itemName=SolenodonteLabs.tua)
  and [Open VSX](https://open-vsx.org/extension/SolenodonteLabs/tua) publish the same
  platform VSIX packages after the matching GitHub release is published.
- [GitHub Pages](https://kyonru.github.io/tua/) serves the public
  documentation site from the repository's `main` branch.

## Supported Release Artifacts

Tagged releases build these server and VSIX pairs:

| Platform | Rust target | VSIX target |
| --- | --- | --- |
| Linux x64 | `x86_64-unknown-linux-gnu` | `linux-x64` |
| Windows x64 | `x86_64-pc-windows-msvc` | `win32-x64` |
| macOS Intel | `x86_64-apple-darwin` | `darwin-x64` |
| macOS Apple silicon | `aarch64-apple-darwin` | `darwin-arm64` |

Every platform VSIX contains the matching `tua` server and uses it by default.
Standalone server archives include the executable, README, license, and
changelog. Tua does not download or execute an unverified server after
extension installation.

Release assets are checksummed and receive GitHub build-provenance attestations,
but are not platform code-signed today. Every archive and VSIX has an individual
`.sha256` file, and the release includes one `SHA256SUMS` manifest verified by
CI before publication.

## Bundled Luau analyzer {#luau-migration-distribution}

Each standalone CLI archive and its matching VSIX contain the same `tua`
executable with the Luau analyzer statically linked. The packages include
upstream notices and a platform-specific SBOM under `third-party/luau/`.
New projects created by `tua init` select Luau. Projects using the former
Tua 0.12.0 syntax need source conversion before upgrading.
[Archived migration guide](https://github.com/Kyonru/tua/blob/main/archive/luau-migration/migrate-to-luau.md)

## Verify A Download

!!! warning "Verify release artifacts before installing them"
    Release assets are checksummed and attested, but are not platform
    code-signed today. Compare the downloaded archive or VSIX against its entry
    in `SHA256SUMS` before running or installing it.

On Linux:

```bash
sha256sum --check SHA256SUMS
```

On macOS:

```bash
shasum -a 256 tua-1.0.0-darwin-arm64.vsix
```

Compare the printed value with the matching line in `SHA256SUMS`. On Windows,
use `Get-FileHash <file> -Algorithm SHA256` and compare the result.

With the GitHub CLI installed, substitute the filename you downloaded to
verify the release. For v1.0.0, use the original repository name recorded
in its attestation. For releases published after the rename, use `--repo Kyonru/tua`.

```bash
gh attestation verify tua-1.0.0-aarch64-apple-darwin.tar.gz \
  --repo Kyonru/tua-lang
```

Provenance complements the checksum manifest; it is not a substitute for
platform signing or for reviewing which tagged source was released.

## Compatibility Policy

The following policy takes effect with the stable 1.0.0 release. Prereleases
may still change behavior or APIs as documented in their changelogs.

| Area | Compatibility within 1.x |
| --- | --- |
| Language | Valid source and documented runtime behavior remain supported. Type checker fixes may identify previously missed errors. |
| Game helpers | Documented methods, argument types, return values and lifecycle behavior remain supported. New optional helpers and additive APIs may arrive in minor releases. |
| Project configuration | Existing documented `tua.toml` keys and meaning remain supported. New optional settings may be added. |
| Save files | The documented [Save](../features/save-contracts.md) envelope and contract behavior remain supported. Each game owns its data version and migrations. |
| Runtime targets | Emitted code targets Lua 5.1, LuaJIT and LÖVE 11.x as documented for each target. |
| Tool versions | Use the CLI, server and extension from the same release. Matching pairs are tested and distributed together. |

Patch releases fix defects while preserving documented behavior. Minor releases
may add functionality and deprecate APIs with migration guidance. Removing
supported APIs or intentionally breaking documented behavior requires a major
release. Generated Lua text, internal runtime implementation, diagnostic wording
and editor layout may evolve within 1.x.

Updating Tua does not migrate your game's save data. Use explicit versioned
contracts and migrations for changes to your own schema. Keep backups before
upgrading a shipped game and test loading representative older saves.

The [3D renderer](../features/experimental-3d/index.md), experimental completion features
and opt-in visual previews described in [editor settings](../tooling/lsp/settings.md)
remain experimental. Their APIs and behavior may change in minor releases.
Other features explicitly marked experimental in their guides follow the same
rule.

The VS Code extension requires VS Code 1.94 or newer. That baseline provides
the native inlay-hint maximum-length setting used by Tua's compact-hint toggle.

## Upgrade An Existing Project

1. Read the target release's changelog for syntax, configuration, or inference
   changes. Keep a version-control checkpoint before upgrading.
2. Update the extension and standalone CLI together when you use both. If
   `tua.server.path` selects a custom server, update that binary or return to
   the bundled server with **Tua: Select Server**.
3. Check the editor's language status and `tua --version` to confirm which
   binaries are active.
4. Run `tua check`, `tua fmt --check`, and `tua build` in your project. Review
   diagnostics before applying formatting or changing source.
5. Start the game and test the behavior you depend on. Static checks do not
   replace gameplay or platform testing.

To try or return to a particular editor version, install its platform VSIX
through **Extensions: Install from VSIX…**. Keep the CLI/server pair matched;
older versions may not understand source or configuration added by a newer one.

The documentation website follows `main` and can describe unreleased changes.
When a guide and your installed release differ, consult the changelog and the
`docs/` files at that release's Git tag.

## Maintainer Workflow {#release-process}

Release preparation, tagging, and publication are maintainer operations that
follow the trusted release workflow. See
[CHANGELOG.md](https://github.com/Kyonru/tua/blob/main/CHANGELOG.md) for
release-specific additions and migration notes.

`make release-version VERSION=<version>` runs the local release checks and
creates an annotated tag; it does not push or publish. If the workspace is
still on the previous version, it also moves the `[Unreleased]` notes into a
dated release section, synchronizes package versions, and commits those files.

If a candidate is already committed at the requested version, the helper
requires a dated changelog entry with a release summary, complete comparison
links, matching artifact examples, and an empty `[Unreleased]` section. It
then validates and tags the current commit without creating another one.
Review the changelog date and candidate commit before running the command.
