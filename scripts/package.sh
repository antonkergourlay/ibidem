#!/usr/bin/env bash
# Builds the macOS (universal .dmg) and Windows (NSIS .exe installer, cross-compiled with
# cargo-xwin) deliverables from macOS, then copies them to ./release/. The macOS build also
# exports the Claude Desktop bundle (.mcpb) with `--export-mcpb`; the Windows bundle needs the
# Windows executable to run, so it is only built by the release workflow. The Linux packages
# (.AppImage, .deb) and the Linux bundle cannot be built on macOS: the release workflow
# (.github/workflows/release.yml) builds them on an Ubuntu runner.
# Usage: scripts/package.sh [mac|win|linux|all]   (default: all; linux only prints a note)
set -euo pipefail
cd "$(dirname "$0")/.."

export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:/opt/homebrew/opt/llvm/bin:$PATH"
TARGET="${1:-all}"
mkdir -p release

if [[ "$TARGET" == "mac" || "$TARGET" == "all" ]]; then
  echo "▶ Building universal macOS app (.app)"
  npm run tauri build -- --target universal-apple-darwin --bundles app
  APP="src-tauri/target/universal-apple-darwin/release/bundle/macos/Mbox Viewer.app"
  VERSION="$(node -p "require('./src-tauri/tauri.conf.json').version")"
  DMG="release/Mbox Viewer_${VERSION}_universal.dmg"
  # Tauri's DMG bundler drives the Finder through AppleScript (fails outside an interactive
  # session): the image is built with hdiutil instead, undecorated, with an /Applications link.
  echo "▶ Creating DMG: $DMG"
  STAGE="$(mktemp -d)"
  cp -R "$APP" "$STAGE/"
  ln -s /Applications "$STAGE/Applications"
  rm -f "$DMG"
  hdiutil create -volname "Mbox Viewer" -srcfolder "$STAGE" -ov -format UDZO -fs HFS+ "$DMG" >/dev/null
  hdiutil verify "$DMG" >/dev/null
  rm -rf "$STAGE"
  MCPB="release/Mbox Viewer_${VERSION}_macos.mcpb"
  echo "▶ Exporting the Claude Desktop bundle: $MCPB"
  rm -f "$MCPB"
  "src-tauri/target/universal-apple-darwin/release/mbox-viewer" --export-mcpb "$MCPB"
fi

if [[ "$TARGET" == "win" || "$TARGET" == "all" ]]; then
  echo "▶ Building Windows x64 (NSIS installer) with cargo-xwin"
  command -v cargo-xwin >/dev/null || { echo "cargo-xwin not found: cargo install cargo-xwin"; exit 1; }
  command -v makensis >/dev/null || { echo "NSIS not found: brew install nsis"; exit 1; }
  npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
  VERSION="$(node -p "require('./src-tauri/tauri.conf.json').version")"
  cp -f "src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/Mbox Viewer_${VERSION}_x64-setup.exe" release/
  echo "Note: Windows Claude Desktop bundle (.mcpb) skipped: the Windows executable cannot run on"
  echo "      macOS to export it. The release workflow builds Mbox Viewer_${VERSION}_windows.mcpb."
fi

if [[ "$TARGET" == "all" || "$TARGET" == "linux" ]]; then
  VERSION="$(node -p "require('./src-tauri/tauri.conf.json').version")"
  echo "Note: the Linux packages (.AppImage, .deb) and Mbox Viewer_${VERSION}_linux.mcpb are not"
  echo "      built on macOS. The release workflow builds them on ubuntu-22.04 (push a tag, or"
  echo "      start it from the Actions tab to get them as workflow artifacts)."
fi

# Checksums of the local files only, for a local check. The release workflow attaches the
# SHA256SUMS.txt of every release asset (all platforms, with the asset names), so do not upload
# this one to a release.
(cd release && shasum -a 256 *.dmg *.exe *.mcpb > SHA256SUMS.txt 2>/dev/null || true)
echo "✔ Deliverables:"
ls -la release/
