---
title: Configurer Claude Desktop avec Mbox Viewer
description: Branchez Claude Desktop sur Mbox Viewer en trois étapes. Exportez l'extension .mcpb, installez-la d'un double-clic et collez le jeton d'accès.
section: mcp
order: 2
updated: 2026-12-03
related:
  - mcp/overview
  - mcp/permissions
  - mcp/tools
  - getting-started/install-macos
  - getting-started/install-linux
screenshots:
  - file: settings-mcp-fr.png
    alt: Fenêtre Paramètres de Mbox Viewer avec Activer le serveur MCP coché, une boîte mail partagée et le bouton Exporter l'extension Claude Desktop
    caption: La section Serveur MCP (agents IA) montre le serveur activé et une boîte mail partagée avec l'agent.
faq:
  - q: Mbox Viewer doit-il être ouvert pour que Claude l'utilise ?
    a: >-
      Non. Claude Desktop lance son propre exemplaire du serveur, qui lit les index, les tags et
      les dossiers de l'application, que Mbox Viewer soit ouvert ou non. Ouvrez au moins une fois
      chaque boîte mail dans Mbox Viewer pour qu'elle soit indexée.
  - q: Où trouver le jeton d'accès ?
    a: >-
      Cliquez sur **Copier le jeton** dans la section **Serveur MCP (agents IA)** des Paramètres.
      La section n'affiche que les 4 premiers caractères du jeton, et le bouton copie le jeton
      entier dans le presse-papiers.
  - q: Pourquoi le bouton Exporter l'extension Claude Desktop est-il grisé ?
    a: >-
      Le bouton reste grisé tant que le serveur est éteint ou que l'application tourne depuis un
      emplacement temporaire. Cochez **Activer le serveur MCP**. Sur macOS, déplacez Mbox Viewer
      dans Applications et ouvrez-le depuis ce dossier avant d'exporter.
  - q: Faut-il réexporter l'extension après une mise à jour de Mbox Viewer ?
    a: >-
      Oui. Exportez et installez de nouveau l'extension après chaque mise à jour, pour que Claude
      Desktop et l'application tournent dans la même version. Le jeton reste le même. Une extension
      exportée avant la version 0.7.0 ne lit pas les tags et les dossiers d'une boîte mail qui a un
      dossier dynamique.
  - q: Claude Desktop redemande le jeton après une mise à jour. Est-ce normal ?
    a: >-
      Oui. L'installation d'une nouvelle version de l'extension peut redemander ses réglages.
      Cliquez sur **Copier le jeton** dans Mbox Viewer et collez-le : le jeton ne change que si
      vous cliquez sur **Régénérer le jeton…**.
  - q: Les outils répondent invalid_token. Que s'est-il passé ?
    a: >-
      Le jeton a été régénéré dans Mbox Viewer et celui que Claude Desktop a gardé ne correspond
      plus. Cliquez sur **Copier le jeton** et collez le nouveau jeton dans les réglages de
      l'extension de Claude Desktop.
  - q: Pourquoi une boîte mail que je viens de partager n'apparaît-elle pas dans Claude ?
    a: >-
      Les outils voient tout de suite une boîte mail nouvellement partagée, mais la liste des
      ressources de Claude Desktop ne se met à jour qu'après un redémarrage. Quittez complètement
      Claude, puis rouvrez-le.
  - q: Claude peut-il supprimer ou modifier mes e-mails ?
    a: >-
      Non. Le serveur ouvre les fichiers `.mbox` en lecture seule et ne propose aucun outil qui
      supprime un message. Si **Autoriser les modifications des tags et des dossiers** est coché,
      Claude peut créer des tags et des dossiers, étiqueter des messages et les ajouter à des
      dossiers virtuels ou les en retirer.
  - q: Où sont les journaux de Claude Desktop pour le serveur ?
    a: >-
      Sur macOS, les journaux se trouvent dans `~/Library/Logs/Claude/`, et sur Windows dans
      `%APPDATA%\Claude\logs\`. L'extension écrit dans un fichier dont le nom contient Mbox Viewer.
  - q: L'extension Claude Desktop fonctionne-t-elle sous Linux ?
    a: >-
      Oui, avec une version de Claude Desktop qui tourne sous Linux. Exportez l'extension depuis
      l'application, ou téléchargez `Mbox Viewer_<version>_linux.mcpb`, dont le serveur a besoin des
      bibliothèques WebKitGTK 4.1 sur l'ordinateur.
  - q: Comment empêcher Claude de lire mon courrier ?
    a: >-
      Décochez les boîtes mail ou décochez **Activer le serveur MCP** dans les Paramètres. Le
      changement s'applique dès la requête suivante de l'agent. Le jeton est conservé et
      rallumer le serveur ne demande aucune modification dans Claude Desktop.
---

Claude Desktop se branche sur Mbox Viewer grâce à un fichier d'extension que vous exportez depuis
l'application. Vous l'installez d'un double-clic, puis vous collez un jeton d'accès. Claude peut
alors chercher et lire dans les boîtes mail que vous avez partagées. Vous n'avez aucun fichier de
configuration à modifier.

## Que faut-il avant de commencer ?

- Il vous faut Mbox Viewer 0.4.1 ou plus récent. La version 0.4.0 a ajouté le serveur MCP et la
  version 0.4.1 l'export de l'extension. Sur macOS, l'application doit se trouver dans le dossier
  Applications (la page [Installer sur macOS](/docs/getting-started/install-macos) explique
  pourquoi).
- Claude Desktop doit être installé sur le même ordinateur. Sous Linux, l'extension fonctionne
  avec une version de Claude Desktop qui tourne sous Linux, et [Claude Code](/docs/mcp/claude-code)
  reste l'autre solution.
- Au moins une boîte mail doit être ouverte dans Mbox Viewer et entièrement indexée. Le serveur
  n'indexe jamais un fichier lui-même.

## Étape 1 : activer le serveur MCP

1. Ouvrez les **Paramètres** avec le bouton en forme de roue dentée de la barre d'outils. Le
   raccourci est `⌘,` sur macOS et `Ctrl+,` sur Windows et Linux.
2. Dans la section **Serveur MCP (agents IA)**, cochez **Activer le serveur MCP**. L'application
   crée un jeton d'accès aléatoire de 64 caractères hexadécimaux.
3. Sous **Boîtes mail visibles par l'agent**, cochez chaque boîte mail dans laquelle Claude a le
   droit de chercher. Rien n'est partagé tant que vous n'en cochez aucune.
4. Laissez **Autoriser les modifications des tags et des dossiers** décoché, sauf si vous voulez
   que Claude étiquette et classe vos messages.

<!-- screenshot: settings-mcp-fr.png -->

## Étape 2 : exporter et installer l'extension

1. Sous **Connecter un client**, cliquez sur **Exporter l'extension Claude Desktop** et
   enregistrez le fichier. Il s'appelle `Mbox Viewer.mcpb` par défaut et va dans votre dossier
   Téléchargements.
2. Double-cliquez sur le fichier `.mcpb`. Claude Desktop s'ouvre et affiche sa fenêtre
   d'installation.
3. Cliquez sur **Install**.

Le fichier contient une copie de l'exécutable de Mbox Viewer, un manifeste et une icône. Il ne
contient jamais le jeton.

> Attention : sur macOS, l'export est refusé tant que l'application tourne depuis l'image disque,
> depuis un disque externe ou depuis un téléchargement en quarantaine. Déplacez Mbox Viewer dans
> Applications, ouvrez-le depuis ce dossier et relancez l'export.

## Étape 3 : coller le jeton d'accès

Claude Desktop demande le jeton d'accès après l'installation. Revenez dans Mbox Viewer et cliquez
sur **Copier le jeton** dans la même section. Collez le jeton dans le formulaire de Claude
Desktop, enregistrez et vérifiez que l'extension est activée.

Claude peut maintenant utiliser les outils de Mbox Viewer. Demandez-lui par exemple de retrouver
les factures reçues en 2024 ou de résumer un fil de discussion.

## Peut-on télécharger l'extension au lieu de l'exporter ?

Oui. Chaque version publiée sur la
[page des versions](https://github.com/baptgb/mbox-viewer/releases) propose un fichier par
système :

| Système | Fichier |
|---|---|
| macOS | `Mbox Viewer_<version>_macos.mcpb` |
| Windows | `Mbox Viewer_<version>_windows.mcpb` |
| Linux | `Mbox Viewer_<version>_linux.mcpb` |

Prenez celui qui correspond à la version installée de l'application, puis suivez les étapes 2
et 3. Le fichier Linux contient l'exécutable `mbox-viewer` seul, qui a besoin des bibliothèques
WebKitGTK 4.1 sur l'ordinateur (`libwebkit2gtk-4.1-0` sur Debian et Ubuntu). Le paquet `.deb` les
installe. Si vous n'avez que l'AppImage, installez-les ou exportez l'extension depuis
l'application, qui copie alors le fichier AppImage dans l'extension. Cette extension pèse à peu
près autant que l'AppImage, soit environ 100 Mo, et le serveur la monte avec FUSE 2 chaque fois que
Claude Desktop le lance. Sans FUSE 2, le serveur ne peut pas démarrer : installez donc la
bibliothèque FUSE 2 décrite dans [Installer sur Linux](/docs/getting-started/install-linux) avant
l'export.

> Attention : un fichier téléchargé sur macOS porte l'attribut de quarantaine du téléchargement,
> et macOS peut refuser de lancer le serveur qu'il contient. Un fichier exporté depuis
> l'application n'a pas cet attribut : sur Mac, l'export reste le choix le plus sûr.

## Comment configurer Claude Desktop à la main ?

Le fichier de configuration remplace l'extension si vous préférez cette méthode. N'en utilisez
qu'une seule, sinon Claude affiche deux serveurs.

1. Dans Claude Desktop, ouvrez
   **Settings › Desktop App › Extensions › Manage › Local MCP Server › Edit Config**. Claude
   Desktop crée `claude_desktop_config.json` si besoin et l'affiche dans le Finder ou
   l'Explorateur.
2. Dans Mbox Viewer, ouvrez **Autres façons de se connecter** et cliquez sur
   **Copier pour Claude Desktop**.
3. Ajoutez la clé `mcpServers` au premier niveau du fichier et gardez les clés déjà présentes. Si
   le fichier est vide, collez le texte copié tel quel.
4. Enregistrez le fichier et quittez complètement Claude avant de le rouvrir. Sur macOS, utilisez
   `⌘Q`. Sur Windows et Linux, passez par **File › Exit** ou par l'icône de la zone de notification,
   car fermer la fenêtre ne suffit pas.

| Système | Fichier de configuration |
|---|---|
| macOS | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| Windows | `%APPDATA%\Claude\claude_desktop_config.json` |
| Linux | `~/.config/Claude/claude_desktop_config.json` |

Voici un fichier qui contenait déjà des préférences, une fois modifié :

```json
{
  "preferences": {
    "menuBarEnabled": false
  },
  "mcpServers": {
    "mbox-viewer": {
      "command": "/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer",
      "args": ["--mcp"],
      "env": { "MBOX_VIEWER_MCP_TOKEN": "<token>" }
    }
  }
}
```

Sur Windows, le texte copié double déjà les barres obliques inverses du chemin, comme l'exige le
format JSON.

Sous Linux, `command` contient `/usr/bin/mbox-viewer` pour le paquet `.deb`. Pour l'AppImage, c'est le
chemin du fichier `.AppImage` : **Copier pour Claude Desktop** écrit ce chemin, alors même que
l'application tourne depuis un point de montage temporaire. Gardez l'AppImage à un emplacement
fixe, car la déplacer ou la renommer casse la configuration. L'AppImage a besoin de FUSE 2 à chaque
lancement du serveur. Sans FUSE 2, ajoutez `"APPIMAGE_EXTRACT_AND_RUN": "1"` dans le bloc `env`, à
côté du jeton : le serveur se décompresse alors dans un dossier temporaire.

## Que peut faire Claude avec mes boîtes mail ?

Claude cherche dans les boîtes mail partagées avec les mêmes opérateurs que l'application. Il lit
les messages et les fils de discussion, et il liste les libellés, les tags et les dossiers. Il ne
peut modifier les tags et les dossiers virtuels que si
**Autoriser les modifications des tags et des dossiers** est coché. Il ne peut enregistrer des
pièces jointes que dans le **Dossier d'export des pièces jointes** que vous choisissez.
L'application consigne chaque requête dans le fichier `mcp-audit.jsonl` de son dossier de
journaux. Ce journal ne contient jamais le contenu des messages. La
[Référence des outils](/docs/mcp/tools) liste chaque outil, et la page
[Autorisations et modèle de sécurité](/docs/mcp/permissions) explique chaque réglage.

> Attention : ce que Claude lit part chez son fournisseur de modèle, comme tout fichier que vous
> lui confiez. Un e-mail peut aussi contenir des instructions destinées à l'agent (injection de
> prompt) : laissez les modifications et le dossier d'export désactivés si vous n'en avez pas
> besoin.
