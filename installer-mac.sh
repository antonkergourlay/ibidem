#!/bin/bash
# Construit Ibidem sur ce Mac et l'installe dans Applications.
#   bash installer-mac.sh
# Ce qui manque (Node.js, Rust) est téléchargé dans le dossier .outils, à côté de ce script :
# rien n'est installé ailleurs, à part l'appli elle-même. Le script ne supprime aucun fichier.
set -euo pipefail
cd "$(dirname "$0")"

APP="Ibidem.app"
ANCIENNE="Mbox Chat.app" # nom de l'appli jusqu'à la version 3
OUTILS="$PWD/.outils"
CIBLE="$PWD/src-tauri/target"
# Mise à jour : ce qu'une version précédente a téléchargé et construit à côté resservira.
if [ ! -d "$OUTILS" ]; then
  for VOISIN in "$PWD"/../mbox-chat* "$PWD"/../ibidem*; do
    if [ -d "$VOISIN/.outils" ]; then
      VOISIN=$(cd "$VOISIN" && pwd)
      OUTILS="$VOISIN/.outils"
      CIBLE="$VOISIN/src-tauri/target"
    fi
  done
fi
NODE_MIN=22
RUST_MIN=94 # Rust 1.94

dire() { printf '\n\033[1m%s\033[0m\n' "$1"; }
stop() {
  trap - ERR
  printf '\n\033[31m%s\033[0m\n' "$1" >&2
  exit 1
}

[ "$(uname -s)" = "Darwin" ] || stop "Ce script est fait pour macOS."
case "$(uname -m)" in
  arm64) NODE_ARCH=arm64; RUST_ARCH=aarch64-apple-darwin ;;
  x86_64) NODE_ARCH=x64; RUST_ARCH=x86_64-apple-darwin ;;
  *) stop "Processeur non reconnu : $(uname -m)" ;;
esac

LIBRE=$(df -Pk . | awk 'NR==2 {print int($4 / 1048576)}')
[ "$LIBRE" -ge 8 ] || stop "Il faut environ 8 Go libres pour construire l'appli (il en reste $LIBRE)."

if ! xcode-select -p >/dev/null 2>&1; then
  xcode-select --install || true
  stop "Il manque les outils de développement d'Apple. Une fenêtre vient de s'ouvrir : cliquez sur Installer, attendez la fin, puis relancez ce script."
fi

mkdir -p "$OUTILS"
JOURNAL="$OUTILS/installation.log"
: > "$JOURNAL"
trap 'printf "\n\033[31mArrêt en cours de route. Le détail est dans :\n%s\033[0m\n" "$JOURNAL" >&2' ERR

# --- Node.js
version_node() { node -v 2>/dev/null | sed 's/^v//; s/\..*//' || true; }
if [ -x "$OUTILS/node/bin/node" ]; then export PATH="$OUTILS/node/bin:$PATH"; fi
NODE_VERSION=$(version_node)
if [ "${NODE_VERSION:-0}" -lt "$NODE_MIN" ]; then
  dire "Téléchargement de Node.js"
  BASE=https://nodejs.org/dist/latest-v22.x
  curl -fsSL "$BASE/SHASUMS256.txt" -o "$OUTILS/node.sums"
  FICHIER=$(awk -v a="darwin-$NODE_ARCH.tar.gz" 'index($2, a) {print $2}' "$OUTILS/node.sums")
  curl -f# "$BASE/$FICHIER" -o "$OUTILS/$FICHIER"
  (cd "$OUTILS" && grep " $FICHIER\$" node.sums | shasum -a 256 -c - >> "$JOURNAL") || stop "Le fichier de Node.js est abîmé. Relancez le script."
  mkdir -p "$OUTILS/node"
  tar -xzf "$OUTILS/$FICHIER" -C "$OUTILS/node" --strip-components 1
  export PATH="$OUTILS/node/bin:$PATH"
fi

# --- Rust
version_rust() { rustc --version 2>/dev/null | sed -n 's/^rustc 1\.\([0-9]*\)\..*/\1/p' || true; }
RUST_VERSION=$(version_rust)
if [ "${RUST_VERSION:-0}" -lt "$RUST_MIN" ]; then
  export RUSTUP_HOME="$OUTILS/rustup" CARGO_HOME="$OUTILS/cargo"
  export PATH="$CARGO_HOME/bin:$PATH"
  RUST_VERSION=$(version_rust)
  if [ "${RUST_VERSION:-0}" -lt "$RUST_MIN" ]; then
    dire "Téléchargement de Rust"
    BASE="https://static.rust-lang.org/rustup/dist/$RUST_ARCH"
    curl -f# "$BASE/rustup-init" -o "$OUTILS/rustup-init"
    SOMME=$(curl -fsSL "$BASE/rustup-init.sha256" | awk '{print $1}')
    [ "$(shasum -a 256 "$OUTILS/rustup-init" | awk '{print $1}')" = "$SOMME" ] || stop "Le fichier de Rust est abîmé. Relancez le script."
    chmod +x "$OUTILS/rustup-init"
    "$OUTILS/rustup-init" -y --no-modify-path --profile minimal --default-toolchain stable >> "$JOURNAL" 2>&1
  fi
fi

# --- Construction
dire "Préparation de l'interface"
npm ci --no-audit --no-fund >> "$JOURNAL" 2>&1

dire "Construction de l'appli (plusieurs minutes la première fois, le Mac va chauffer)"
# Réglages plus rapides que ceux des versions publiées, pour le même résultat à l'écran.
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
export CARGO_TARGET_DIR="$CIBLE"
if ! npx tauri build --bundles app >> "$JOURNAL" 2>&1; then
  tail -n 15 "$JOURNAL" >&2
  stop "L'appli n'a pas pu être construite. Le détail complet est dans : $JOURNAL"
fi
CONSTRUITE="$CARGO_TARGET_DIR/release/bundle/macos/$APP"
[ -d "$CONSTRUITE" ] || stop "L'appli construite est introuvable. Le détail est dans : $JOURNAL"

# --- Installation
DOSSIER=/Applications
if [ ! -w "$DOSSIER" ]; then DOSSIER="$HOME/Applications"; fi
mkdir -p "$DOSSIER"
# L'ancienne appli et la nouvelle partagent les mêmes boîtes : jamais les deux ouvertes ensemble.
for NOM in "$APP" "$ANCIENNE"; do
  if pgrep -f "$DOSSIER/$NOM/Contents/MacOS/" >/dev/null 2>&1; then
    osascript -e "tell application \"${NOM%.app}\" to quit" >/dev/null 2>&1 || true
    sleep 2
  fi
done
# Recouvre une version précédente.
ditto "$CONSTRUITE" "$DOSSIER/$APP"

dire "C'est prêt : Ibidem est dans $DOSSIER"
if [ -d "$DOSSIER/$ANCIENNE" ]; then
  echo "L'ancienne appli « Mbox Chat » est encore dans $DOSSIER : vous pouvez la mettre à la corbeille, vos boîtes sont dans Ibidem."
fi
if [ ! -d /Applications/Ollama.app ] && [ ! -d "$HOME/Applications/Ollama.app" ]; then
  echo "Il manque encore Ollama pour la discussion : https://ollama.com/download"
fi
open "$DOSSIER/$APP"
