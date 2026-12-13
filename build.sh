#!/usr/bin/env bash
set -euo pipefail

OFFLINE="${1:-}"

if [[ "$OFFLINE" != "offline" ]]; then
  npm --prefix ui ci --no-audit --no-fund
fi
npm --prefix ui run build

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n1)"
VERSION="${VERSION:-0.7.1}"
ARCH="$(uname -m)"

cargo test --workspace

if [[ "$ARCH" == "arm64" ]] && rustup target list --installed | grep -q aarch64-apple-darwin; then
  TAURI_TARGET="aarch64-apple-darwin"
  npx --yes @tauri-apps/cli@2 build --bundles app --target "$TAURI_TARGET"
  APP_SRC="target/${TAURI_TARGET}/release/bundle/macos/ThaiW3Setup.app"
else
  npx --yes @tauri-apps/cli@2 build --bundles app
  APP_SRC="target/release/bundle/macos/ThaiW3Setup.app"
fi

STAGE="dist/ThaiW3Setup-macos"
rm -rf dist/ThaiW3Setup.app "$STAGE"
mkdir -p "$STAGE"
cp -R "$APP_SRC" dist/ThaiW3Setup.app

# Ad-hoc sign the full .app bundle so codesign --verify --deep --strict passes
codesign --force --deep -s - dist/ThaiW3Setup.app
codesign --verify --deep --strict dist/ThaiW3Setup.app

cp -R dist/ThaiW3Setup.app "$STAGE/ThaiW3Setup.app"
codesign --verify --deep --strict "$STAGE/ThaiW3Setup.app"
if [[ -f README.md ]]; then
  cp README.md "$STAGE/"
fi
if [[ -f LICENSE ]]; then
  cp LICENSE "$STAGE/LICENSE.txt"
fi
if [[ -f NOTICE ]]; then
  cp NOTICE "$STAGE/NOTICE.txt"
fi
if [[ -d LICENSES ]]; then
  cp -R LICENSES "$STAGE/LICENSES"
fi
if [[ -f packaging/first-run-macos.txt ]]; then
  cp packaging/first-run-macos.txt "$STAGE/อ่านก่อนเปิดครั้งแรก.txt"
fi

ZIP_NAME="ThaiW3Setup-macos-${ARCH}-${VERSION}.zip"
rm -f "dist/${ZIP_NAME}" "dist/${ZIP_NAME}.sha256"
ditto -c -k --keepParent "$STAGE" "dist/${ZIP_NAME}"
(cd dist && shasum -a 256 "${ZIP_NAME}" > "${ZIP_NAME}.sha256")
rm -rf "$STAGE"

echo "Built dist/${ZIP_NAME}"
