---
title: Où sont stockées vos données
description: Mbox Viewer range ses index, ses imports et ses tags dans un dossier et ses journaux dans un autre. Cette page dit où ils sont sur macOS, Windows et Linux.
section: getting-started
order: 8
updated: 2026-12-07
related:
  - getting-started/install-macos
  - getting-started/install-windows
  - getting-started/install-linux
  - getting-started/open-your-first-mbox
  - getting-started/open-eml-files-and-folders
  - sort-and-classify/tags
  - mcp/overview
  - command-line/overview
faq:
  - q: Mbox Viewer modifie-t-il mes fichiers mbox ?
    a: >-
      Non. L'application et son serveur MCP ouvrent les fichiers `.mbox` en lecture seule, et
      l'import des fichiers `.eml` et `.emlx` se contente de les lire. Les index, les copies
      importées, les tags, les dossiers virtuels et les réglages sont écrits dans le dossier de
      données de l'application.
  - q: Où sont enregistrés mes tags et mes dossiers virtuels ?
    a: >-
      Ils se trouvent dans le dossier `annotations` du dossier de données, avec un fichier
      `<identifiant de boîte>.json` par boîte mail. Sur macOS, il s'agit de
      `~/Library/Application Support/com.mboxviewer.viewer/annotations/`. Sous Windows, c'est
      `%LOCALAPPDATA%\com.mboxviewer.viewer\annotations\`. Sous Linux, c'est
      `~/.local/share/com.mboxviewer.viewer/annotations/`.
  - q: Que dois-je sauvegarder ?
    a: >-
      Sauvegardez le dossier `annotations`, ainsi que `settings.json` si vous voulez garder vos
      préférences. Les index peuvent toujours être reconstruits à partir des fichiers mbox et n'ont
      pas besoin de sauvegarde.
  - q: Puis-je supprimer les index pour libérer de l'espace disque ?
    a: >-
      Oui. Utilisez **Retirer de la liste** dans le menu de la boîte mail. Cette commande supprime
      l'index de la boîte et met ses tags et ses dossiers de côté. L'index est reconstruit quand
      vous rouvrez le fichier.
  - q: Mbox Viewer stocke-t-il quelque chose en ligne ?
    a: >-
      Non. Tout reste sur votre ordinateur. L'application n'a ni compte ni télémétrie, et elle ne
      se connecte au réseau que si vous cliquez sur quelque chose ou activez une option. La page
      [Confidentialité](/docs/about/privacy) liste chaque connexion.
  - q: Où sont rangées les copies importées des fichiers .eml et des dossiers ?
    a: >-
      Elles se trouvent dans le dossier `imports` du dossier de données, à raison d'un fichier
      `<identifiant de boîte>.mbox` par source importée. **Retirer de la liste** supprime la copie,
      et **Réindexer** la réécrit à partir de la source. Une copie occupe à peu près la place de sa
      source.
  - q: Où se trouvent les fichiers journaux ?
    a: >-
      Sur macOS, ils se trouvent dans `~/Library/Logs/com.mboxviewer.viewer/`. Sous Windows, ils
      sont dans `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\`, et sous Linux dans
      `~/.local/share/com.mboxviewer.viewer/logs/`. Le même dossier contient le journal
      d'audit MCP, qui s'appelle `mcp-audit.jsonl`.
  - q: Les journaux contiennent-ils mes e-mails ?
    a: >-
      Non. Le journal d'audit MCP enregistre l'heure, l'outil, la boîte mail et un résumé des
      arguments de chaque appel. Il n'enregistre jamais le contenu des messages. Le journal du serveur MCP ne
      contient jamais de corps de message, d'extrait ni le jeton d'accès.
  - q: Que deviennent mes tags si je retire une boîte mail de la liste ?
    a: >-
      Ils sont mis de côté dans `annotations/removed/` et reviennent quand vous rouvrez le même
      fichier. Mbox Viewer reconnaît le fichier à sa taille et à sa date de modification.
  - q: Où vont les pièces jointes que j'ouvre ?
    a: >-
      Une pièce jointe ouverte est écrite dans un dossier temporaire, puis ouverte avec
      l'application par défaut. Sur macOS et Windows, ce dossier est `mbox-viewer-attachments` dans
      votre dossier temporaire, et sous Linux c'est un dossier privé de votre compte dans
      `$XDG_RUNTIME_DIR`. Mbox Viewer le supprime au lancement suivant.
  - q: Puis-je déplacer le dossier de données sur un autre disque ?
    a: >-
      Non. Mbox Viewer utilise toujours les emplacements indiqués dans les tableaux de cette page.
      Vos fichiers mbox peuvent en revanche se trouver sur n'importe quel disque, car seuls les
      index et les annotations vivent dans le dossier de données.
  - q: À quoi sert le fichier .lock-owner.json ?
    a: >-
      C'est une courte note qui désigne le processus qui utilise le dossier de données.
      L'application et les commandes qui exigent qu'elle soit fermée l'écrivent quand elles prennent
      `.lock` et la suppriment à la fin. Mbox Viewer ne la lit que pour vous dire qui occupe le
      dossier. Une note restée après un plantage ne cause donc aucun problème.
---

Mbox Viewer range ses index, ses copies importées, ses tags, ses dossiers virtuels et ses réglages
dans un dossier de données, et ses journaux dans un dossier de journaux. Sur macOS, il s'agit de
`~/Library/Application Support/com.mboxviewer.viewer/` et de `~/Library/Logs/com.mboxviewer.viewer/`.
Sous Windows, les deux se trouvent sous `%LOCALAPPDATA%\com.mboxviewer.viewer\`, et sous Linux
sous `~/.local/share/com.mboxviewer.viewer/`. Vos fichiers
`.mbox`, `.eml` et `.emlx` restent là où vous les avez mis et ne sont jamais modifiés.

## Quels dossiers Mbox Viewer utilise-t-il ?

| Contenu | macOS | Windows | Linux |
|---|---|---|---|
| Dossier de données | `~/Library/Application Support/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\` | `~/.local/share/com.mboxviewer.viewer/` |
| Dossier des journaux | `~/Library/Logs/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` | `~/.local/share/com.mboxviewer.viewer/logs/` |
| Pièces jointes ouvertes (temporaires) | `mbox-viewer-attachments/` dans le dossier temporaire du système | `%TEMP%\mbox-viewer-attachments\` | `$XDG_RUNTIME_DIR/com.mboxviewer.viewer/attachments/` |

Sous Windows, les données se trouvent dans le profil local et non dans le profil itinérant. Les
index sont en effet volumineux et peuvent être reconstruits sur n'importe quel ordinateur. Sous
Linux, l'application suit la convention XDG. Si `XDG_DATA_HOME` est définie, le dossier de
données devient `$XDG_DATA_HOME/com.mboxviewer.viewer/`. La taille et la position de la fenêtre
vont dans un troisième dossier, `~/.config/com.mboxviewer.viewer/`, ou dans
`$XDG_CONFIG_HOME/com.mboxviewer.viewer/` si cette variable est définie. `$XDG_RUNTIME_DIR` vaut
en général `/run/user/<votre identifiant>`. Seul votre compte peut lire ce dossier, et le système
le vide à la fermeture de votre session. S'il manque, les pièces jointes ouvertes vont dans
`~/.cache/com.mboxviewer.viewer/attachments/`. Les autres comptes de l'ordinateur ne peuvent pas
lire les pièces jointes que vous ouvrez. Sous Linux, le dossier de données contient aussi le
stockage de la vue web qui affiche l'interface. L'AppImage et le paquet `.deb` partagent les mêmes
dossiers.

Dans l'[image Docker](/docs/command-line/docker), le dossier de données est
`/state/com.mboxviewer.viewer/` et les journaux sont dans son dossier `logs/`. Montez un volume sur
`/state` pour les garder d'un lancement à l'autre.

## Que contient le dossier de données ?

| Fichier ou dossier | Contenu | Reconstructible ? |
|---|---|---|
| `mailboxes.json` | La liste des boîtes mail ouvertes avec leur chemin, leur taille, leur date et leur état | Oui, en rouvrant les fichiers |
| `indexes/<identifiant de boîte>/` | L'index de recherche d'une boîte mail et son `mailbox-meta.json` | Oui, avec **Réindexer** |
| `imports/<identifiant de boîte>.mbox` | La copie mbox d'un fichier `.eml`, d'un fichier `.emlx`, d'un dossier ou d'un dossier Maildir importé, ou le mbox extrait d'un fichier `.zip` ou `.gz`. Elle occupe environ la taille du courrier décompressé, et le double pendant une réindexation | Oui, avec **Réindexer**, tant que la source existe |
| `imports/<identifiant de boîte>.members.json` | La liste des fichiers `.eml` ouverts ensemble comme une seule boîte mail | Oui, en rouvrant les fichiers |
| `annotations/<identifiant de boîte>.json` | Les tags et les dossiers virtuels d'une boîte mail | Non |
| `annotations/removed/` | Les tags et les dossiers des boîtes retirées, gardés pour une réouverture | Non |
| `indexes/<identifiant de boîte>/vectors.bin` | Les données préparées de la [recherche IA](/docs/search/ai-search), environ 28 Mo pour 100 000 messages | Oui, l'application les prépare de nouveau en arrière-plan |
| `models/` | Le modèle de recherche IA (149 Mo), si vous l'avez installé | Oui, en installant de nouveau le modèle dans les Paramètres |
| `settings.json` | La langue, les préférences de lecture et les réglages du serveur MCP, jeton compris | En partie |
| `.lock` | Le verrou qui empêche deux exemplaires de l'application, ou l'application et une [commande](/docs/command-line/overview) qui modifie la liste des boîtes mail, d'utiliser le dossier en même temps | Oui |
| `.lock-owner.json` | La note qui désigne le processus qui tient `.lock` (l'application, ou une commande avec son numéro de processus et son heure de départ) | Oui, elle est réécrite au démarrage suivant |

L'identifiant de boîte est calculé à partir du chemin complet du fichier mbox, ou du fichier
`.eml`, du fichier `.emlx` ou du dossier importé. C'est pourquoi un
fichier ouvert à un nouvel emplacement reçoit un nouvel index. Ses tags et ses dossiers le suivent
tant que la taille et la date de modification correspondent.

Sur macOS et Linux, `settings.json` n'est lisible et modifiable que par votre compte. Il contient le jeton
d'accès MCP en clair. Protégez-le donc comme un fichier de mots de passe.

## Que contient le dossier des journaux ?

| Fichier | Contenu |
|---|---|
| Journal de l'application | Informations de démarrage, événements d'indexation et erreurs de l'application |
| `mcp-server.log` | Messages de diagnostic du serveur MCP, sans corps de message, sans extrait et sans le jeton |
| `mcp-audit.jsonl` | Une ligne par requête d'agent avec l'heure, l'outil, la boîte mail, un résumé des arguments et le résultat |
| `mcp-audit.1.jsonl` | Le journal d'audit précédent, conservé quand le journal en cours atteint 10 Mio |

Le bouton **Afficher le journal d'audit**, dans la section **Serveur MCP (agents IA)** des
**Paramètres**, montre le journal d'audit dans le Finder, dans l'Explorateur de fichiers ou dans le gestionnaire de
fichiers de votre bureau Linux. La page
[À quoi sert le serveur MCP](/docs/mcp/overview) explique ce qu'un agent peut lire.

> Attention : Le journal d'audit enregistre chaque requête, mais tout programme qui s'exécute sous
> votre compte peut le modifier. C'est un relevé pour vous. Il ne prouve pas que personne ne l'a
> changé.

## Que deviennent les données quand je retire une boîte mail ?

**Retirer de la liste**, dans le menu de la boîte mail, supprime l'index de cette boîte et la
retire de `mailboxes.json`. Pour une source importée, il supprime aussi la copie placée dans
`imports`. Le fichier mbox, ou les fichiers `.eml` et `.emlx`, restent sur le disque. Les tags et les dossiers virtuels
passent dans `annotations/removed/` et reviennent si vous ouvrez un fichier de même taille et de
même date de modification.

Quand un fichier a été déplacé ou renommé, ouvrez-le à son nouvel emplacement. Mbox Viewer copie
alors les tags et les dossiers de l'entrée marquée **Fichier introuvable**, que vous pouvez ensuite
retirer.

## Comment sauvegarder et restaurer mes tags et mes dossiers ?

1. Quittez Mbox Viewer et tout client IA qui utilise son serveur MCP.
2. Copiez le dossier `annotations` du dossier de données vers votre sauvegarde.
3. Pour restaurer, quittez de nouveau l'application et recopiez les fichiers dans `annotations`.

Chaque fichier porte l'identifiant de la boîte mail, et cet identifiant dépend du chemin du fichier
mbox. Restaurez donc les fichiers pour des fichiers mbox placés aux mêmes chemins qu'avant. Les
tags et les dossiers sont rattachés au Message-ID de chaque message et survivent ainsi à une
réindexation.

## Comment effacer toute trace de l'application ?

| Système | Étapes |
|---|---|
| macOS | Supprimez `/Applications/Mbox Viewer.app`, puis le dossier de données et le dossier des journaux. |
| Windows | Désinstallez l'application depuis **Paramètres › Applications**, puis supprimez `%LOCALAPPDATA%\com.mboxviewer.viewer\`. |
| Linux | Lancez `sudo apt remove mbox-viewer` ou supprimez le fichier AppImage, puis supprimez `~/.local/share/com.mboxviewer.viewer/`, `~/.config/com.mboxviewer.viewer/` et `~/.cache/com.mboxviewer.viewer/` s'il existe. |

Si vous avez connecté un client IA, retirez aussi l'entrée `mbox-viewer` de sa configuration, ou
l'extension Mbox Viewer de Claude Desktop. Aucune de ces étapes ne touche à vos fichiers `.mbox`.
