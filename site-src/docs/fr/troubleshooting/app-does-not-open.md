---
title: L'application ne s'ouvre pas
description: Mbox Viewer n'est pas signé, macOS et Windows bloquent son premier lancement, et l'AppImage Linux demande FUSE. Voici la correction de chaque symptôme.
section: troubleshooting
order: 1
updated: 2026-12-06
related:
  - getting-started/install-macos
  - getting-started/install-windows
  - getting-started/install-linux
  - getting-started/open-your-first-mbox
  - troubleshooting/report-a-problem
  - command-line/overview
faq:
  - q: Pourquoi macOS dit-il que Mbox Viewer est endommagé ?
    a: >-
      macOS affiche ce message parce que l'application n'a qu'une signature ad hoc et que le
      téléchargement porte l'attribut de quarantaine. L'application est intacte. Lancez
      `xattr -cr "/Applications/Mbox Viewer.app"` dans le Terminal, puis rouvrez-la.
  - q: Pourquoi Windows affiche-t-il « Windows a protégé votre ordinateur » ?
    a: >-
      SmartScreen affiche cet avertissement parce que l'installateur n'a pas de signature
      Authenticode. Cliquez sur **Informations complémentaires**, puis sur **Exécuter quand
      même**. L'avertissement ne concerne que l'installateur.
  - q: Faut-il des droits d'administrateur pour installer Mbox Viewer sur Windows ?
    a: >-
      Non. L'installateur place l'application dans votre compte utilisateur et ne demande aucun
      droit d'administrateur. Il a besoin d'Internet seulement quand le composant WebView2 manque.
  - q: Pourquoi rien ne se passe-t-il quand je lance Mbox Viewer une deuxième fois ?
    a: >-
      Un seul exemplaire de Mbox Viewer tourne à la fois. Le deuxième lancement ramène la fenêtre
      déjà ouverte au premier plan, puis il s'arrête. Regardez derrière la fenêtre active ou
      cliquez sur l'icône de l'application dans le Dock ou la barre des tâches.
  - q: Sur quels systèmes Mbox Viewer fonctionne-t-il ?
    a: >-
      Mbox Viewer fonctionne sur macOS 10.15 Catalina ou plus récent, sur les Mac Intel comme
      Apple Silicon. Il tourne aussi sur Windows 10 et Windows 11 en version x64, ainsi que sur les
      distributions Linux x86_64 dotées de la glibc 2.35 ou plus récente, comme Ubuntu 22.04 et
      Debian 12.
  - q: Pourquoi l'AppImage Linux ne démarre-t-elle pas ?
    a: >-
      L'AppImage n'est pas exécutable, ou FUSE 2 manque. Lancez `chmod +x` sur le fichier, puis
      installez `libfuse2` (`libfuse2t64` sur Ubuntu 24.04), ou lancez-la avec
      `--appimage-extract-and-run`.
  - q: Pourquoi la fenêtre reste-t-elle vide sous Linux ?
    a: >-
      Certains pilotes graphiques échouent avec le rendu GPU de WebKitGTK. Lancez l'application avec
      la variable `WEBKIT_DISABLE_DMABUF_RENDERER=1`. La commande
      `WEBKIT_DISABLE_DMABUF_RENDERER=1 mbox-viewer` le fait pour le paquet `.deb`.
  - q: Pourquoi un double-clic sur mon fichier de courrier n'ouvre-t-il pas Mbox Viewer ?
    a: >-
      L'application est associée à la seule extension `.mbox`. Un dossier Thunderbird ou le
      fichier `mbox` d'un export Apple Mail n'a pas d'extension. Copiez-le, puis donnez par
      exemple le nom `Inbox.mbox` à la copie.
  - q: Où se trouve le fichier journal de l'application ?
    a: >-
      Le journal s'appelle `Mbox Viewer.log` et se trouve dans le dossier des journaux. Ce dossier
      est `~/Library/Logs/com.mboxviewer.viewer/` sur macOS,
      `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` sur Windows et
      `~/.local/share/com.mboxviewer.viewer/logs/` sous Linux.
  - q: Réinstaller l'application efface-t-il mes tags et mes dossiers ?
    a: >-
      Non. La réinstallation remplace seulement l'application. Les index, les réglages, les tags
      et les dossiers virtuels restent dans le dossier de données, auquel l'installateur ne
      touche pas.
  - q: Que faire si aucune de ces solutions ne marche ?
    a: >-
      Ouvrez un ticket sur GitHub avec la version de l'application, celle de votre système, les
      étapes suivies et les dernières lignes du journal. La page
      [Signaler un problème](/docs/troubleshooting/report-a-problem) détaille ce qu'il faut
      joindre.
  - q: Pourquoi Mbox Viewer dit-il qu'une commande utilise son dossier de données ?
    a: >-
      Une commande de la ligne de commande, comme `mbox-viewer --index` ou `mbox-viewer --update`,
      occupe le dossier de données, et l'application ne peut pas l'utiliser en même temps. Le
      message indique la commande, son numéro de processus et son heure de départ. Attendez la fin
      de la commande ou arrêtez-la avec Ctrl-C, puis rouvrez Mbox Viewer.
---

Quand Mbox Viewer refuse de démarrer, le système d'exploitation en est presque toujours la cause.
L'application n'est signée ni avec un Developer ID d'Apple ni avec un certificat Authenticode de
Windows. Gatekeeper sur macOS et SmartScreen sur Windows bloquent donc le premier lancement tant
que vous ne l'avez pas autorisé une fois. Sur Windows, l'application a aussi besoin du composant
WebView2 pour afficher sa fenêtre. Sous Linux, l'AppImage doit être rendue exécutable et demande
FUSE 2. Cherchez votre symptôme dans le tableau ci-dessous et appliquez
la correction indiquée. Les lancements suivants se font normalement.

## Quel symptôme voyez-vous ?

| Symptôme | Cause | Correction |
|---|---|---|
| macOS indique que « Mbox Viewer » est endommagé et ne peut pas être ouvert. | Le téléchargement porte l'attribut de quarantaine et l'application n'a qu'une signature ad hoc. | Lancez la commande `xattr` donnée plus bas. |
| macOS refuse d'ouvrir une application d'un développeur non identifié. | Gatekeeper bloque les applications non signées à leur premier lancement. | Autorisez l'application une fois avec l'une des méthodes ci-dessous. |
| Windows affiche « Windows a protégé votre ordinateur » au lancement de l'installateur. | L'installateur n'a pas de signature Authenticode. | Cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**. |
| L'installateur Windows s'arrête pendant le téléchargement d'un composant. | Le composant WebView2 manque et l'ordinateur n'est pas connecté. | Connectez-vous à Internet et relancez l'installateur. |
| Un double-clic sur l'AppImage Linux ne fait rien. | Le fichier téléchargé n'est pas exécutable. | Lancez `chmod +x` sur le fichier. La section plus bas montre la commande. |
| L'AppImage s'arrête avec un message qui cite `libfuse.so.2` ou FUSE. | La distribution n'a pas la bibliothèque FUSE 2. | Installez le paquet FUSE 2, ou utilisez `--appimage-extract-and-run`. |
| L'AppImage s'arrête avec `version 'GLIBC_2.35' not found`. | La distribution est plus ancienne qu'Ubuntu 22.04 ou Debian 12, et sa glibc est trop ancienne. | Passez à une version dotée de la glibc 2.35 ou plus récente, ou compilez l'application depuis les sources. |
| Le paquet `.deb` refuse de s'installer parce que `libwebkit2gtk-4.1-0` manque. | La distribution est trop ancienne, ou le paquet a été installé avec `dpkg -i`. | Utilisez `sudo apt install` sur Ubuntu 22.04, Debian 12 ou plus récent. |
| La fenêtre s'ouvre mais reste vide sous Linux. | Le pilote graphique échoue avec le rendu GPU de WebKitGTK. | Lancez l'application avec `WEBKIT_DISABLE_DMABUF_RENDERER=1`. |
| Un deuxième lancement n'affiche rien de nouveau. | Mbox Viewer tourne déjà. | Passez à la fenêtre déjà ouverte. |
| Un double-clic sur un fichier de courrier ouvre un autre programme. | Le fichier n'a pas l'extension `.mbox`. | Renommez une copie du fichier en `Nom.mbox`. |

## Comment corriger « endommagé » sur macOS ?

Ouvrez le Terminal et lancez cette commande :

```sh
xattr -cr "/Applications/Mbox Viewer.app"
```

La commande retire l'attribut de quarantaine que macOS pose sur les fichiers téléchargés. Elle ne
change rien d'autre, et l'application s'ouvre ensuite normalement. Si vous rangez l'application
dans un autre dossier, remplacez le chemin par l'emplacement réel de `Mbox Viewer.app`.

## Comment autoriser l'application sans le Terminal sur macOS ?

La méthode dépend de votre version de macOS :

1. Sur macOS 14 et les versions antérieures, faites un Contrôle-clic sur l'application dans
   Applications et choisissez **Ouvrir**. Cliquez ensuite de nouveau sur **Ouvrir** dans la
   fenêtre qui s'affiche.
2. Sur macOS 15 et les versions plus récentes, essayez une fois d'ouvrir l'application et fermez
   l'avertissement. Ouvrez ensuite **Réglages Système › Confidentialité et sécurité** et cliquez
   sur **Ouvrir quand même**.

> Remarque : lancez l'application depuis le dossier Applications et non depuis l'image disque.
> Une copie démarrée depuis le `.dmg` disparaît quand vous l'éjectez. Un agent IA configuré avec
> cette copie cesse alors de fonctionner, comme l'explique
> [Configurer Claude Desktop](/docs/mcp/claude-desktop).

## Comment passer SmartScreen sur Windows ?

Lancez `Mbox Viewer_<version>_x64-setup.exe`. Quand SmartScreen affiche « Windows a protégé votre
ordinateur », cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.
L'installateur travaille pour votre seul compte et ne demande aucun droit d'administrateur.

L'installateur vérifie la présence du composant **WebView2**, qui dessine la fenêtre de
l'application. Windows 11 et la plupart des installations de Windows 10 l'ont déjà. S'il manque,
l'installateur le télécharge et l'ordinateur doit donc être connecté à Internet pendant cette
étape. Si l'installation a échoué hors ligne, connectez l'ordinateur et relancez l'installateur.

## Comment lancer l'AppImage sous Linux ?

Une AppImage téléchargée n'est pas exécutable. Rendez-la exécutable une fois, puis lancez-la :

```sh
chmod +x ~/Applications/"Mbox Viewer_<version>_amd64.AppImage"
~/Applications/"Mbox Viewer_<version>_amd64.AppImage"
```

Une AppImage se monte elle-même avec FUSE 2. Quand le terminal affiche un message comme
`dlopen(): error loading libfuse.so.2`, installez la bibliothèque FUSE 2 de votre distribution :

| Distribution | Commande |
|---|---|
| Ubuntu 24.04 ou plus récent | `sudo apt install libfuse2t64` |
| Ubuntu 22.04, Debian 12, Linux Mint 21 | `sudo apt install libfuse2` |
| Fedora | `sudo dnf install fuse-libs` |
| Arch Linux | `sudo pacman -S fuse2` |

Si vous ne pouvez pas installer de paquet, ajoutez `--appimage-extract-and-run` après le nom du
fichier. L'AppImage se décompresse alors dans un dossier temporaire à chaque lancement et se passe
de FUSE.

Si la fenêtre s'ouvre mais reste blanche ou grise, le pilote graphique échoue avec le rendu GPU de
WebKitGTK. Cela arrive avec certains pilotes NVIDIA. Lancez l'application avec cette variable :

```sh
WEBKIT_DISABLE_DMABUF_RENDERER=1 ~/Applications/"Mbox Viewer_<version>_amd64.AppImage"
```

Avec le paquet `.deb`, lancez plutôt `WEBKIT_DISABLE_DMABUF_RENDERER=1 mbox-viewer`. La page
[Installer sur Linux](/docs/getting-started/install-linux) détaille les deux fichiers.

## Pourquoi un deuxième lancement ne fait-il rien ?

Mbox Viewer ne tourne qu'en un seul exemplaire. Si vous le lancez alors qu'il est déjà ouvert, le
nouveau processus ramène la fenêtre existante au premier plan et lui transmet le fichier `.mbox`
sur lequel vous avez double-cliqué. Il s'arrête ensuite. Regardez derrière la fenêtre active, ou
cliquez sur l'icône de l'application dans le Dock sur macOS, dans la barre des tâches sur
Windows ou dans le dock ou le panneau de votre bureau Linux.

Une seconde protection garde le dossier de données. Au démarrage, l'application pose un verrou
sur le fichier `.lock` de ce dossier et écrit la note `.lock-owner.json` qui la désigne. Si un
autre processus tient ce verrou, l'application n'ouvre aucune fenêtre et affiche un message à la
place. Quand ce processus est une commande de la [ligne de commande](/docs/command-line/overview)
qui modifie la liste des boîtes mail, comme `mbox-viewer --index`, le message indique la commande,
son numéro de processus et son heure de départ. Attendez la fin de la commande ou arrêtez-la, puis
rouvrez Mbox Viewer. Quand le message dit qu'un autre processus Mbox Viewer utilise le dossier,
quittez tous les processus Mbox Viewer dans le Moniteur d'activité, le Gestionnaire des tâches ou
le moniteur système de Linux, puis relancez l'application.

## Quels fichiers l'application ouvre-t-elle ?

L'application ouvre les fichiers dont l'extension est `.mbox` ou `.mbx`. Le double-clic marche
pour les fichiers `.mbox` sur les deux systèmes, car l'installateur associe cette extension à Mbox
Viewer. L'application importe aussi les fichiers `.eml` et `.emlx` et les dossiers qui en
contiennent, comme l'explique la page
[Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders). Un
fichier d'une autre extension est refusé avec un message qui donne son nom.

Thunderbird stocke chaque dossier dans un fichier mbox sans extension, et un export d'Apple Mail
contient un fichier nommé `mbox`. Copiez ce fichier et ajoutez `.mbox` au nom de la copie. Le
fichier `Inbox` de Thunderbird devient ainsi `Inbox.mbox`. La page
[Ouvrir votre premier fichier mbox](/docs/getting-started/open-your-first-mbox) donne les détails.

## Où trouver le fichier journal ?

L'application écrit `Mbox Viewer.log` dans son dossier des journaux. La première ligne de chaque
session indique la version de l'application et le dossier de données. Elle ressemble à
`Mbox Viewer {{version}}, data: …`.

| Élément | macOS | Windows | Linux |
|---|---|---|---|
| Dossier des journaux | `~/Library/Logs/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` | `~/.local/share/com.mboxviewer.viewer/logs/` |
| Dossier de données | `~/Library/Application Support/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\` | `~/.local/share/com.mboxviewer.viewer/` |

Pour ouvrir le dossier des journaux sur macOS, choisissez **Aller › Aller au dossier…** dans le
Finder et collez le chemin. Sur Windows, collez le chemin dans la barre d'adresse de
l'Explorateur de fichiers. Sous Linux, appuyez sur `Ctrl+L` dans le gestionnaire de fichiers et
collez le chemin. Le dossier `.local` est masqué, et `Ctrl+H` affiche les dossiers masqués.

## Et si l'application ne démarre toujours pas ?

Vérifiez d'abord que votre système est pris en charge. Mbox Viewer demande macOS 10.15 Catalina
ou plus récent, Windows 10 ou 11 en version x64, ou une distribution Linux x86_64 avec
la glibc 2.35 ou plus récente. Sous Linux, lancer l'application depuis un terminal affiche directement ses
messages d'erreur. Si votre système convient et que les
corrections ci-dessus n'ont rien donné, ouvrez un ticket comme l'explique
[Signaler un problème](/docs/troubleshooting/report-a-problem). Joignez les dernières lignes de
`Mbox Viewer.log`. Ne joignez jamais vos fichiers de courrier.
