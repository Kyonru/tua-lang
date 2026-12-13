---
icon: lucide/package
---

# Installation

!!! tip "Recommended setup"
    Use Tua through the VS Code extension. Published extension packages include
    the matching Tua language server, so normal editor installation does not
    require Rust, Cargo, Node.js, or a separate server setup.

## Recommended: VS Code Extension

Install Tua from one of these channels:

- [Visual Studio Marketplace](https://marketplace.visualstudio.com/items?itemName=SolenodonteLabs.tua)
- [Open VSX](https://open-vsx.org/extension/SolenodonteLabs/tua)
- [GitHub release VSIX packages](https://github.com/Kyonru/tua-lang/releases)

The extension requires VS Code 1.94 or newer. Each published platform package
contains the matching `tua` server binary and uses it automatically without
downloading another executable during activation.

### Start A Project

1. Install the extension and open a project folder in VS Code.
2. Run **Tua: Initialize Tua Project** from the command palette.
3. Open `src/main.tua` and use normal completion, hover, diagnostics, inlay
   hints, navigation, and formatting.
4. If LOVE 11.x is installed, run **Tua: Run LOVE Project** to build and launch
   the project from a visible VS Code task.

For an existing project, open the folder containing `tua.toml`. The extension
starts the bundled server and discovers the project configuration
automatically.

Run **Tua: Set Up Tua** to see optional companion extensions for debugging,
shader highlighting, and file icons. Opening setup installs nothing. The flame
hot-reload action is included with Tua and needs LÖVE, not another extension.

To connect a coding agent, follow [External API and MCP](external-api-bridge.md).
Supported editor agents can discover Tua's analysis server and build/run/debug
tools. For terminal agents, run **Tua: Set Up Agent Tools** to register a client
and obtain a stable CLI path. Installing the extension does not add `tua` to
your shell's `PATH`.

For source-mapped LOVE breakpoints, stepping, variables, and watches, continue
with [Debugging](debugging.md) after installing the Tua extension.

### Install A VSIX Manually

Download the VSIX matching your operating system and architecture from
[GitHub Releases](https://github.com/Kyonru/tua-lang/releases). In VS Code, open
the Extensions view, choose **Install from VSIX...**, and select the downloaded
file.

Release assets include individual checksums and a `SHA256SUMS` manifest. See
[Releases And Compatibility](releases.md) for verification commands and the
support policy.

### Select Another Server

The bundled server is the default for published VSIX builds. To use a local or
development binary instead, run **Tua: Select Server** or set
`tua.server.path`. Unbundled development installs fall back to `tua` on
`PATH`.

## Standalone CLI Release

Tagged releases also provide standalone `tua` server/CLI archives for Linux
x64, Windows x64, macOS Intel, and macOS Apple silicon. Choose the archive for
your operating system and architecture from
[GitHub Releases](https://github.com/Kyonru/tua-lang/releases), verify its
checksum, and place the `tua` executable on `PATH`.

Use the standalone CLI when you want Tua in a terminal, build script, or editor
other than VS Code.

After installation, run `tua --version` and `tua --help` to confirm the terminal
finds the intended executable. Then create a project:

```bash
mkdir my-game
cd my-game
tua init
tua check
tua build
```

The fresh project uses standard Luau with `language = "luau"` in `tua.toml`.
Run `love build` if LOVE is installed. The extension and CLI use the same
project format. See [Quickstart](quickstart.md) for a first program and
[CLI](cli.md) for the command reference.

## Build The CLI From Source

Building Tua with Luau support from source requires Rust, Cargo, Python
3.12+, CMake, Ninja, and a matching C++17 toolchain. Prepare the pinned
analyzer archives once as a separate development dependency step:

```sh
D="$PWD/internal/luau-deps"
python3 scripts/luau-migration/analyzer/prepare_deps.py --deps "$D" --fetch
python3 scripts/luau-migration/analyzer/build_native.py --deps "$D" \
  --native-out "$D/native" --native-work "$D/build"
export TUA_LUAU_SPIKE_NATIVE="$D/native/static"
cargo build --release --locked --offline -p tua-cli --features luau-migration-spike
```

The explicit `--fetch` is only a development-time archive download. For
offline development, supply the exact pinned archives instead; the
preparation and build scripts verify hashes. The release binary contains
the native analyzer statically, so running the CLI or installing the
matching VSIX requires no network fetch, C++ toolchain, shared Luau
library, or extra analyzer installation.

Use `target/release/tua` for the CLI or select it as the VS Code server.
An ordinary Cargo build without the native feature supports legacy
projects during the transition. Use the native build above for fresh
projects and follow the [migration guide](luau-migration.md) to adopt
Luau in an existing project.

Repository contributors should use the setup and verification workflows in
[CONTRIBUTING.md](https://github.com/Kyonru/tua-lang/blob/main/CONTRIBUTING.md).
