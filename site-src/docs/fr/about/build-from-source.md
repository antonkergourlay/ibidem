---
title: Compiler depuis les sources
description: Compilez Mbox Viewer depuis son code source avec Node 22, Rust et Tauri 2, lancez les tests et produisez les installateurs macOS, Windows et Linux.
section: about
order: 5
updated: 2026-12-07
related:
  - troubleshooting/report-a-problem
  - about/limits
  - getting-started/install-macos
  - getting-started/install-windows
  - getting-started/install-linux
  - command-line/docker
faq:
  - q: De quoi ai-je besoin pour compiler Mbox Viewer ?
    a: >-
      Il vous faut Node 22, une chaîne d'outils Rust stable installée avec `rustup` et les
      prérequis système de Tauri 2. La crate Rust demande Rust 1.94 ou plus récent.
  - q: Sur quelles technologies repose Mbox Viewer ?
    a: >-
      L'enveloppe de bureau est Tauri 2, avec un backend Rust qui analyse les fichiers mbox et
      construit un index tantivy. L'interface utilise React 19, TypeScript et Vite.
  - q: Puis-je essayer l'interface sans compiler la partie Rust ?
    a: >-
      Oui. Lancez `npm run dev` et ouvrez http://localhost:1420 dans un navigateur. L'interface
      tourne alors sur des données fictives et n'ouvre aucun vrai fichier.
  - q: Comment lancer les tests ?
    a: >-
      Lancez `cargo test` dans `src-tauri/` pour les tests Rust et `npx vitest run` pour les tests
      de l'interface. La commande `npm run e2e` lance les tests Playwright sur l'interface fictive.
  - q: Puis-je compiler l'installateur Windows sur un Mac ?
    a: >-
      Oui. Le projet peut compiler l'installateur Windows sur macOS par compilation croisée. Il
      utilise pour cela `cargo-xwin`, NSIS et LLVM. Le paquet `.mcpb` pour Windows est alors sauté, car
      l'exécutable Windows ne peut pas tourner sur macOS pour l'exporter.
  - q: Quels paquets faut-il pour compiler sous Linux ?
    a: >-
      Sur Debian et Ubuntu, il faut `libwebkit2gtk-4.1-dev`, `build-essential`, `libssl-dev`,
      `libxdo-dev`, `librsvg2-dev` et `libayatana-appindicator3-dev`. L'outil qui produit l'AppImage
      demande aussi `patchelf`, `file` et `xdg-utils`.
  - q: Une version compilée depuis les sources est-elle signée ?
    a: >-
      Non. Une compilation locale n'est signée ni avec un Developer ID d'Apple ni avec un
      certificat Authenticode, pas plus que les versions officielles. macOS et Windows affichent
      un avertissement au premier lancement, et une compilation Linux ne porte pas non plus de
      signature.
  - q: Sous quelle licence le code source est-il publié ?
    a: >-
      Le code source est publié sous licence MIT. Vous pouvez le lire, le modifier et le
      redistribuer selon les termes de cette licence.
  - q: Où se trouvent les documents de conception ?
    a: >-
      Le dossier `docs/` du dépôt contient les spécifications de conception, les contrats de
      l'interface dans `docs/contracts.md` et les messages du backend dans `docs/messages.md`.
  - q: Comment régénérer cette documentation ?
    a: >-
      Lancez `npm run docs:build` à la racine du dépôt. La commande vérifie les pages Markdown de
      `site-src/docs/` selon les règles de rédaction, puis écrit le HTML dans `site/`.
---

Mbox Viewer est un logiciel libre sous licence MIT, et vous pouvez le compiler sur macOS, sur
Windows ou sur Linux. Il vous faut Node 22, Rust installé avec `rustup` et les prérequis système de Tauri 2.
Clonez le dépôt, lancez `npm install`, puis démarrez l'application avec `npm run tauri dev`. Les
commandes ci-dessous lancent aussi les tests et produisent les mêmes installateurs que les
versions officielles.

## Sur quoi repose le projet ?

| Partie | Technologie | Dossier |
|---|---|---|
| Enveloppe de bureau, menus et fenêtres natives | [Tauri 2](https://tauri.app) | `src-tauri/` |
| Backend pour l'analyse mbox, le langage de requête et l'index | Rust avec [tantivy](https://github.com/quickwit-oss/tantivy) | `src-tauri/src/` |
| Interface | React 19, TypeScript et Vite | `src/` |
| Site web et documentation | HTML statique généré à partir de Markdown | `site-src/` et `site/` |

La crate Rust utilise l'édition 2024 et demande Rust 1.94 ou plus récent.

## Que faut-il installer d'abord ?

1. Installez Node 22.
2. Installez Rust stable avec [rustup](https://rustup.rs).
3. Installez les [prérequis système de Tauri 2](https://tauri.app/start/prerequisites/) pour
   votre système. Sur macOS, ils comprennent les outils en ligne de commande de Xcode. Sur
   Windows, ils comprennent les Microsoft C++ Build Tools et WebView2. Sous Linux, ils comprennent
   WebKitGTK 4.1 et ses fichiers de développement. La section suivante donne la liste des paquets.
4. Clonez le dépôt et installez les dépendances JavaScript :

```sh
git clone https://github.com/baptgb/mbox-viewer.git
cd mbox-viewer
npm install
```

## Que faut-il installer sous Linux ?

Sur Debian, Ubuntu 22.04 ou plus récent et leurs dérivées, installez ces paquets, que le workflow
de publication installe aussi :

```sh
sudo apt update
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf xdg-utils
```

| Paquet | Rôle pour la compilation |
|---|---|
| `libwebkit2gtk-4.1-dev` | Il fournit WebKitGTK 4.1 et GTK 3. Ces bibliothèques dessinent l'interface. |
| `build-essential`, `libssl-dev`, `libxdo-dev` | Ils servent à compiler et à lier les crates Rust. |
| `librsvg2-dev`, `libayatana-appindicator3-dev` | Tauri les lie pour les icônes et la zone de notification. |
| `patchelf`, `file` | L'outil qui produit l'AppImage s'en sert pour ajuster les bibliothèques embarquées. |
| `xdg-utils` | L'AppImage embarque `xdg-open`, qui ouvre les liens et les pièces jointes. |

Sur Fedora, installez `webkit2gtk4.1-devel`, `openssl-devel`, `libxdo-devel`, `librsvg2-devel` et
`libappindicator-gtk3-devel` avec les outils de développement C. Sur Arch Linux, installez
`webkit2gtk-4.1`, `base-devel`, `openssl`, `xdotool`, `librsvg` et `libappindicator-gtk3`. Les
[prérequis de Tauri 2](https://tauri.app/start/prerequisites/) donnent les paquets des autres
distributions.

## Quelles commandes lancer ?

Lancez chaque commande à la racine du dépôt.

| Tâche | Commande |
|---|---|
| Démarrer l'application en mode développement | `npm run tauri dev` |
| Démarrer l'interface seule dans un navigateur, sur des données fictives | `npm run dev`, puis ouvrir http://localhost:1420 |
| Lancer les tests Rust | `cd src-tauri && cargo test` |
| Analyser le code Rust avec le linter | `cd src-tauri && cargo clippy --all-targets -- -D warnings` |
| Lancer les tests de l'interface | `npx vitest run` |
| Vérifier les types TypeScript | `npx tsc --noEmit` |
| Lancer les tests de bout en bout avec Playwright sur les données fictives | `npm run e2e` |
| Générer les pages de documentation | `npm run docs:build` |

Le serveur de développement utilise le port 1420 et échoue si ce port est occupé. Arrêtez l'autre
processus, puis relancez la commande.

## Comment produire les installateurs ?

| Installateur | Commande |
|---|---|
| Application macOS universelle pour Intel et Apple Silicon | `npm run tauri build -- --target universal-apple-darwin` |
| Installateur NSIS pour Windows, compilé sur Windows | `npm run tauri build` |
| Installateur NSIS pour Windows, compilé depuis macOS | `npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis` |
| AppImage et paquet `.deb` pour Linux, compilés sous Linux | `npm run tauri build -- --bundles appimage,deb` |

Sous Linux, la compilation écrit l'AppImage dans `src-tauri/target/release/bundle/appimage/` et le
paquet `.deb` dans `src-tauri/target/release/bundle/deb/`. Les paquets Linux ne peuvent pas être
construits sur un Mac, et `scripts/package.sh linux` se contente de rappeler qu'il faut passer par
le workflow de publication.

Sur un Mac, `scripts/package.sh [mac|win|all]` produit les installateurs, les copie dans
`release/` et écrit un fichier `SHA256SUMS.txt` pour les fichiers locaux. Chaque cible fonctionne ainsi :

- La cible `mac` crée l'application `.app` universelle. Elle en fait ensuite un `.dmg` avec
  `hdiutil` et exporte aussi le paquet Claude Desktop `Mbox Viewer_<version>_macos.mcpb` avec l'option
  `--export-mcpb`. Elle demande `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.
- La cible `win` compile l'installateur NSIS `.exe` par compilation croisée. Elle demande
  `rustup target add x86_64-pc-windows-msvc`, `cargo install cargo-xwin` et
  `brew install nsis llvm`. Le dossier `/opt/homebrew/opt/llvm/bin` doit figurer dans le `PATH`.
  Le paquet pour Windows est sauté, car l'exécutable Windows ne peut pas tourner sur macOS pour
  l'exporter.

> Remarque : une compilation locale n'est pas signée. macOS et Windows affichent les mêmes
> avertissements au premier lancement que pour les versions officielles. La page
> [Installer sur macOS](/docs/getting-started/install-macos) explique comment autoriser
> l'application une fois.

## Comment compiler la version sans fenêtre ?

L'application de bureau est une fonctionnalité Cargo nommée `gui`, active par défaut.
Désactivez-la pour compiler le même exécutable `mbox-viewer` avec seulement la ligne de commande
et le serveur MCP :

```sh
cd src-tauri
cargo build --release --no-default-features
./target/release/mbox-viewer --version
```

La dernière commande affiche la version suivie de `(headless)`. Cette compilation demande Rust et
un compilateur C. Elle ne demande aucun paquet GTK ou WebKit ni aucune compilation de
l'interface : Node n'est donc pas nécessaire. `cargo test --no-default-features` lance les tests
de cette version.

Pour construire plutôt l'image Docker, lancez cette commande depuis la racine du dépôt :

```sh
docker build -t mbox-viewer .
```

Le `Dockerfile` compile la version sans fenêtre dans Docker : l'ordinateur n'a donc besoin ni de
Rust ni de Node. [Utiliser Mbox Viewer dans Docker](/docs/command-line/docker) explique comment
utiliser l'image.

## Comment sont construites les versions officielles ?

Deux workflows GitHub Actions construisent le projet :

| Workflow | Déclencheur | Ce qu'il fait |
|---|---|---|
| `ci.yml` | Chaque push sur `main` et chaque pull request | Il compile l'interface, puis exécute `cargo test`, `cargo clippy`, `tsc` et `vitest` sur macOS. Une seconde tâche exécute les tests Rust et `cargo clippy` sur Ubuntu 22.04. Une troisième tâche teste la version sans fenêtre, vérifie qu'elle n'utilise aucune bibliothèque GTK ou WebKit, puis construit l'image Docker et lui fait passer un test rapide. |
| `release.yml` | Un tag `vX.Y.Z` | Il construit le `.dmg`, le `.exe`, l'AppImage et le paquet `.deb` sur des machines natives et les joint à la version GitHub avec les trois paquets `.mcpb`. Une dernière tâche écrit ensuite `SHA256SUMS.txt` pour tous les fichiers de la version et le joint aussi. Deux autres tâches construisent l'image Docker sur des machines amd64 et arm64, la testent et la publient sous `ghcr.io/baptgb/mbox-viewer`. |

Les paquets Linux sont construits sur Ubuntu 22.04, la plus ancienne machine proposée : ils
demandent donc la glibc 2.35 ou plus récente et fonctionnent sur les distributions de cette
génération et des suivantes. Chaque version contient
aussi un fichier `SHA256SUMS.txt`, qui vous permet de comparer votre
téléchargement avec les sommes de contrôle publiées.

## Par où commencer la lecture du code ?

Les notes de conception se trouvent dans le dossier `docs/` du dépôt :

| Document | Contenu |
|---|---|
| `docs/superpowers/specs/2026-12-01-mbox-viewer-design.md` | Il décrit l'architecture, le schéma de l'index et le langage de requête. |
| `docs/superpowers/specs/2026-12-01-annotations-design.md` | Il décrit la conception des tags et des dossiers virtuels. |
| `docs/superpowers/specs/2026-12-02-mcp-server-design.md` | Il décrit la conception du serveur MCP. |
| `docs/contracts.md` | Il décrit les types Rust et TypeScript, les commandes Tauri et les événements. |
| `docs/messages.md` | Il liste les messages du backend avec leurs codes stables. |

Les textes de l'interface en anglais et en français se trouvent dans `src/i18n.ts`. Pour proposer
une modification, ouvrez d'abord un ticket ou une discussion. La page
[Signaler un problème](/docs/troubleshooting/report-a-problem) explique lequel choisir.
