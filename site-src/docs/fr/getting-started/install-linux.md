---
title: Installer Mbox Viewer sur Linux
description: Installez Mbox Viewer sur Linux (x86_64) avec l'AppImage ou le paquet .deb, rendez l'AppImage exécutable et trouvez où l'application range ses données.
section: getting-started
order: 2.5
updated: 2026-12-07
published: 2026-12-02
related:
  - getting-started/open-your-first-mbox
  - getting-started/where-your-data-lives
  - about/command-line
  - troubleshooting/app-does-not-open
  - mcp/other-clients
faq:
  - q: Quelles distributions Linux sont prises en charge ?
    a: >-
      Mbox Viewer fonctionne sur les distributions x86_64 dotées de la glibc 2.35 ou plus récente,
      comme Ubuntu 22.04 ou plus récent, Debian 12 ou plus récent, Linux Mint 21 ou plus récent,
      Fedora 36 ou plus récent et openSUSE Tumbleweed. Les systèmes plus anciens, comme RHEL 9,
      Debian 11 et Ubuntu 20.04, ne peuvent pas le lancer. Chaque version publiée propose une
      AppImage et un paquet `.deb`.
  - q: Faut-il prendre l'AppImage ou le paquet .deb ?
    a: >-
      Prenez le paquet `.deb` sur Debian, Ubuntu et leurs dérivées, car apt installe ses
      dépendances et ajoute une entrée au menu des applications. Prenez l'AppImage sur toute autre
      distribution dotée de la glibc 2.35 ou plus récente, ou si vous ne pouvez pas installer de
      paquet pour tout le système.
  - q: Pourquoi l'AppImage ne démarre-t-elle pas quand je double-clique dessus ?
    a: >-
      Le fichier n'est pas encore exécutable. Lancez `chmod +x` sur le fichier, ou cochez
      **Autoriser l'exécution du fichier comme un programme** dans ses propriétés, puis ouvrez-le
      de nouveau.
  - q: L'AppImage signale que FUSE manque. Que faut-il installer ?
    a: >-
      Installez la bibliothèque FUSE 2. Sur Ubuntu 24.04, le paquet s'appelle `libfuse2t64`, et sur
      Ubuntu 22.04 et Debian 12, il s'appelle `libfuse2`. Vous pouvez aussi lancer l'AppImage avec
      `--appimage-extract-and-run`, qui se passe de FUSE.
  - q: De quoi le paquet .deb a-t-il besoin ?
    a: >-
      Le paquet a besoin de WebKitGTK 4.1 (`libwebkit2gtk-4.1-0`) et de GTK 3 (`libgtk-3-0`). La
      commande `sudo apt install ./<fichier>.deb` les télécharge s'ils manquent.
  - q: Où Mbox Viewer range-t-il ses données sous Linux ?
    a: >-
      Mbox Viewer range ses index, ses tags, ses dossiers et ses réglages dans
      `~/.local/share/com.mboxviewer.viewer/`, et ses journaux dans le sous-dossier `logs`. Si la
      variable `XDG_DATA_HOME` est définie, le dossier devient `$XDG_DATA_HOME/com.mboxviewer.viewer/`.
  - q: La version Linux est-elle signée ?
    a: >-
      Non. L'AppImage et le paquet `.deb` ne portent aucune signature GPG. Comparez la somme de
      contrôle de votre téléchargement avec le fichier `SHA256SUMS.txt` de la version avant de
      l'installer.
  - q: Comment mettre à jour Mbox Viewer sous Linux ?
    a: >-
      Installez le paquet `.deb` de la nouvelle version avec apt, ou remplacez le fichier AppImage
      par le nouveau. Vos boîtes mail, vos tags, vos dossiers virtuels et vos réglages restent en
      place.
  - q: Comment désinstaller Mbox Viewer sous Linux ?
    a: >-
      Lancez `sudo apt remove mbox-viewer` pour le paquet `.deb`, ou supprimez le fichier AppImage.
      Pour effacer aussi vos données, supprimez `~/.local/share/com.mboxviewer.viewer/` et
      `~/.config/com.mboxviewer.viewer/`.
  - q: Un agent IA peut-il utiliser Mbox Viewer sous Linux ?
    a: >-
      Oui. Le serveur MCP fonctionne sous Linux comme sur les autres systèmes. Indiquez à votre
      client `/usr/bin/mbox-viewer` pour le paquet `.deb`, ou le chemin du fichier AppImage.
---

Mbox Viewer fonctionne sur Linux 64 bits (x86_64) avec la glibc 2.35 ou plus récente. Chaque
version publiée propose deux fichiers. L'AppImage se lance sans installation sur la plupart des
distributions récentes, et le paquet `.deb`
installe l'application sur Debian, Ubuntu et leurs dérivées. Aucun des deux n'est signé : vérifiez
donc la somme de contrôle de votre téléchargement avant de l'utiliser.

## Quel fichier télécharger ?

Téléchargez l'un de ces fichiers depuis la
[dernière version publiée](https://github.com/baptgb/mbox-viewer/releases/latest).

| Fichier | Pour quel système | Ce qu'il fait |
|---|---|---|
| `Mbox Viewer_<version>_amd64.AppImage` | Une distribution x86_64 dotée de la glibc 2.35 ou plus récente et de FUSE 2 | Il se lance depuis l'endroit où vous l'enregistrez et n'installe rien. |
| `Mbox Viewer_<version>_amd64.deb` | Debian 12 ou plus récent, Ubuntu 22.04 ou plus récent, Linux Mint 21 ou plus récent | Il installe l'application dans `/usr/bin` avec une entrée de menu et l'association des fichiers `.mbox`. |

| Élément | Valeur |
|---|---|
| Processeur | x86_64 (amd64). Il n'existe pas de version ARM. |
| Bibliothèque C | glibc 2.35 ou plus récente, comme dans Ubuntu 22.04, Debian 12, Fedora 36, openSUSE Tumbleweed et les versions suivantes |
| Bibliothèque d'affichage | WebKitGTK 4.1. L'AppImage l'embarque, et le paquet `.deb` en dépend. |
| Sommes de contrôle | `SHA256SUMS.txt`, joint à chaque version |
| Prix | Gratuit (licence MIT) |

## Comment installer le paquet .deb ?

Ouvrez un terminal dans le dossier du téléchargement et lancez :

```sh
sudo apt install "./Mbox Viewer_<version>_amd64.deb"
```

Le préfixe `./` indique à apt qu'il s'agit d'un fichier local. apt installe alors les paquets
dont dépend l'application s'ils manquent :

| Paquet | Rôle pour l'application |
|---|---|
| `libwebkit2gtk-4.1-0` | WebKitGTK 4.1 dessine l'interface de l'application. |
| `libgtk-3-0` | GTK 3 dessine la fenêtre et les menus, et il ouvre les boîtes de dialogue de fichiers. |
| `xdg-utils` | `xdg-open` ouvre les liens dans votre navigateur et les pièces jointes dans leur application par défaut. |

`dpkg -i` ne télécharge pas les dépendances. Si vous l'avez utilisé et que l'application ne
démarre pas, lancez `sudo apt install -f` pour ajouter les paquets manquants. Démarrez
ensuite Mbox Viewer depuis le menu des applications, ou tapez `mbox-viewer` dans un terminal.

## Comment rendre l'AppImage exécutable ?

Un fichier téléchargé n'est pas exécutable : l'AppImage ne démarre pas tant que vous ne l'avez pas
autorisée une fois.

1. Placez l'AppImage dans un dossier définitif comme `~/Applications`. Les agents IA et les
   scripts lancent l'application depuis ce chemin, laissez-la donc à cet endroit.
2. Rendez le fichier exécutable. Dans un terminal, lancez :

   ```sh
   chmod +x ~/Applications/"Mbox Viewer_<version>_amd64.AppImage"
   ```

   Dans Fichiers (GNOME), vous pouvez à la place ouvrir **Propriétés** et activer
   **Exécutable comme programme**. Dans Dolphin, l'option se trouve dans
   **Propriétés › Droits d'accès › Est exécutable**.
3. Double-cliquez sur le fichier, ou lancez-le depuis le terminal :

   ```sh
   ~/Applications/"Mbox Viewer_<version>_amd64.AppImage"
   ```

> Remarque : Le nom du fichier contient la version. Si vous le renommez avec un nom fixe comme
> `~/Applications/mbox-viewer.AppImage`, une mise à jour remplace le fichier sans casser les
> configurations d'agents IA qui pointent vers lui.

## Que faire si l'AppImage réclame FUSE ?

Une AppImage se monte elle-même avec FUSE 2. Les distributions récentes ne fournissent que FUSE 3,
et l'AppImage s'arrête alors avec un message qui cite `libfuse.so.2`. Installez la bibliothèque
FUSE 2 de votre distribution :

| Distribution | Commande |
|---|---|
| Ubuntu 24.04 ou plus récent | `sudo apt install libfuse2t64` |
| Ubuntu 22.04, Debian 12, Linux Mint 21 | `sudo apt install libfuse2` |
| Fedora | `sudo dnf install fuse-libs` |
| Arch Linux | `sudo pacman -S fuse2` |

Si vous ne pouvez pas installer de paquet, lancez l'AppImage avec `--appimage-extract-and-run`.
Elle décompresse alors l'application dans un dossier temporaire à chaque lancement et se passe de
FUSE.

## Que faire si l'AppImage signale que GLIBC_2.35 est introuvable ?

L'erreur `version 'GLIBC_2.35' not found` signifie que votre distribution est plus ancienne que la
compilation. L'AppImage embarque WebKitGTK et GTK, mais elle utilise la bibliothèque C de votre
système, et la version publiée est compilée avec la glibc 2.35. RHEL, Rocky Linux et AlmaLinux 9,
Debian 11, Ubuntu 20.04 et les anciennes versions d'openSUSE Leap fournissent une glibc plus
ancienne : l'application ne peut donc pas s'y lancer. Lancez `ldd --version` pour connaître la
version de votre système. Passez à une version dotée de la glibc 2.35 ou plus récente, ou
[compilez l'application depuis les sources](/docs/about/build-from-source) sur votre système.

## Comment vérifier le téléchargement ?

Les fichiers Linux ne sont pas signés. Chaque version publiée contient un fichier `SHA256SUMS.txt`
qui couvre les fichiers de toutes les plateformes : téléchargez-le dans le même dossier et lancez
cette commande avant de renommer quoi que ce soit :

```sh
sha256sum --ignore-missing -c SHA256SUMS.txt
```

La commande affiche `OK` à côté de chaque fichier conforme. Une ligne `FAILED` signale un fichier
abîmé ou qui ne provient pas de la version publiée : supprimez-le. Le message `no file was verified`
signifie qu'aucun fichier du dossier ne porte le nom d'une ligne de `SHA256SUMS.txt`. Gardez le nom
que la page de la version a donné au fichier, ou comparez à l'œil la sortie de `sha256sum` sur votre
fichier avec sa ligne.

> Attention : Téléchargez Mbox Viewer uniquement depuis la
> [page des versions sur GitHub](https://github.com/baptgb/mbox-viewer/releases). Le projet ne
> publie pas de paquet dans les dépôts des distributions, et il ne propose ni Snap ni Flatpak.

## Quels fichiers l'application ouvre-t-elle ?

Le paquet `.deb` associe les fichiers `.mbox` à Mbox Viewer, et un double-clic sur l'un d'eux
l'ouvre donc dans l'application. L'AppImage n'ajoute aucune association. Dans les deux cas,
Mbox Viewer accepte les fichiers `.mbox` et `.mbx` depuis **Fichier › Ouvrir…** (`Ctrl+O`), depuis
le bouton **Ouvrir** et par glisser-déposer. Il importe aussi les fichiers `.eml` et `.emlx`, ainsi
que les dossiers qui en contiennent. La page
[Ouvrir votre premier fichier mbox](/docs/getting-started/open-your-first-mbox) présente chaque
façon d'ouvrir un fichier.

## Où l'application range-t-elle ses données sous Linux ?

| Contenu | Emplacement |
|---|---|
| Index, imports, réglages, tags et dossiers virtuels | `~/.local/share/com.mboxviewer.viewer/` |
| Journaux et journal d'audit MCP | `~/.local/share/com.mboxviewer.viewer/logs/` |
| Taille et position de la fenêtre | `~/.config/com.mboxviewer.viewer/` |
| Pièces jointes ouvertes (temporaires) | `$XDG_RUNTIME_DIR/com.mboxviewer.viewer/attachments/` |

Si la variable `XDG_DATA_HOME` est définie, le dossier des données devient
`$XDG_DATA_HOME/com.mboxviewer.viewer/`, et si `XDG_CONFIG_HOME` est définie, la position de la
fenêtre va dans `$XDG_CONFIG_HOME/com.mboxviewer.viewer/`. `$XDG_RUNTIME_DIR` vaut en général
`/run/user/<votre identifiant>`, et seul votre compte peut lire ce dossier. S'il manque, les pièces
jointes ouvertes vont dans `~/.cache/com.mboxviewer.viewer/attachments/`. Le dossier des données
contient aussi le stockage de la vue web qui affiche l'interface. L'AppImage et le paquet `.deb` utilisent les mêmes
dossiers, et vous pouvez donc passer de l'un à l'autre sans rien perdre. Seul votre compte peut
lire et modifier `settings.json`, parce que ce fichier contient le jeton d'accès MCP. La page
[Où sont stockées vos données](/docs/getting-started/where-your-data-lives) décrit chaque fichier.

## Comment mettre à jour ou désinstaller l'application ?

Pour mettre à jour le paquet `.deb`, installez le paquet de la nouvelle version avec la même
commande `apt`. Pour mettre à jour l'AppImage, remplacez le fichier par le nouveau et rendez-le de
nouveau exécutable. Vos boîtes mail, vos tags, vos dossiers virtuels et vos réglages restent en
place, et une nouvelle version peut reconstruire les index la première fois que vous ouvrez chaque
boîte mail.

Pour désinstaller, lancez `sudo apt remove mbox-viewer` ou supprimez le fichier AppImage. Aucune
de ces deux étapes ne touche à vos données. Supprimez ensuite
`~/.local/share/com.mboxviewer.viewer/` et `~/.config/com.mboxviewer.viewer/` pour les effacer,
ainsi que `~/.cache/com.mboxviewer.viewer/` s'il existe.

## Peut-on utiliser la ligne de commande et les agents IA sous Linux ?

Oui. Le chemin de l'exécutable dépend du fichier que vous avez installé :

| Fichier | Exécutable à indiquer à un script ou à un agent IA |
|---|---|
| Paquet `.deb` | `/usr/bin/mbox-viewer` |
| AppImage | Le chemin complet du fichier `.AppImage`, par exemple `/home/alex/Applications/mbox-viewer.AppImage` |

La [ligne de commande](/docs/about/command-line) liste vos boîtes mail indexées et y cherche depuis
un terminal. La page [Configurer Cursor et les autres clients](/docs/mcp/other-clients) explique
comment brancher un client MCP, et [Configurer Claude Code](/docs/mcp/claude-code) fonctionne de
la même façon sous Linux.

## Peut-on l'utiliser sur un serveur ou dans un conteneur ?

Oui. Une version de Mbox Viewer sans fenêtre tourne sur les serveurs qui n'ont pas de bureau, et
elle n'a besoin ni de GTK ni de WebKitGTK. L'image Docker officielle `ghcr.io/baptgb/mbox-viewer`
contient cette version pour x86_64 et ARM64. [Utiliser Mbox Viewer dans Docker](/docs/command-line/docker)
montre comment s'en servir.

## Que faire ensuite ?

Ouvrez les **Paramètres** avec **Fichier › Paramètres…** (`Ctrl+,`) pour choisir la langue, ou
ouvrez votre première archive avec `Ctrl+O`. Le guide
[Ouvrir votre premier fichier mbox](/docs/getting-started/open-your-first-mbox) prend le relais.
