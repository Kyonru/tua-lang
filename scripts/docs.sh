#!/usr/bin/env bash

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VENV_DIR="${TUA_DOCS_VENV_DIR:-.venv/docs}"
VENV_BIN="${VENV_DIR}/bin"
PYTHON_BIN="${PYTHON:-python3}"

if ! command -v "$PYTHON_BIN" >/dev/null 2>&1; then
  echo "Missing Python 3. Install python3 (or set PYTHON=/path/to/python3) and try again."
  exit 1
fi

if [ ! -d "$VENV_BIN" ]; then
  "$PYTHON_BIN" -m venv "$VENV_DIR"
fi

# shellcheck disable=SC1091
source "$VENV_BIN/activate"

ZENSICAL_VERSION="0.1.0"
if ! command -v zensical >/dev/null 2>&1 || [ "$(zensical --version)" != "$ZENSICAL_VERSION" ]; then
  python -m pip install --disable-pip-version-check "zensical==${ZENSICAL_VERSION}"
fi

export PYTHONPATH="${ROOT_DIR}${PYTHONPATH:+:$PYTHONPATH}"

if [ "$#" -eq 0 ]; then
  set -- serve
fi

if [ "$1" = serve ]; then
  python scripts/docs-preview-config.py
  shift
  set -- serve --config-file .zensical-preview.toml "$@"
fi

exec zensical "$@"
