---
title: Configurer Cursor et les autres clients
description: Branchez Cursor ou tout client MCP stdio sur Mbox Viewer avec le chemin de l'exécutable, l'argument --mcp et la variable MBOX_VIEWER_MCP_TOKEN.
section: mcp
order: 4
updated: 2026-12-02
related:
  - mcp/overview
  - mcp/claude-desktop
  - mcp/permissions
  - getting-started/install-linux
faq:
  - q: Quel fichier Cursor lit-il pour les serveurs MCP ?
    a: >-
      Cursor lit `~/.cursor/mcp.json` pour les serveurs disponibles dans tous les projets. Collez-y
      le JSON que donne **Copier pour Claude Desktop**, car Cursor utilise le même format
      `mcpServers`.
  - q: N'importe quel client MCP peut-il utiliser Mbox Viewer ?
    a: >-
      Oui, à condition que le client sache lancer un serveur local en stdio et lui passer une
      variable d'environnement. Mbox Viewer ne propose pas de transport HTTP. Un client qui ne se
      connecte qu'à des serveurs distants ne peut donc pas l'utiliser.
  - q: Quelles sont les trois valeurs dont un client a besoin ?
    a: >-
      Le client a besoin du chemin de l'exécutable de Mbox Viewer comme commande, de `--mcp` comme
      seul argument et du jeton dans la variable d'environnement `MBOX_VIEWER_MCP_TOKEN`. Le
      bouton **Copier pour les autres clients** réunit les trois dans une seule ligne de commande.
  - q: Mon client ne sait pas définir de variable d'environnement. Que faire ?
    a: >-
      Passez le jeton en argument avec `--mcp --token <token>`. Préférez la variable quand c'est
      possible, car les autres comptes de l'ordinateur peuvent lire les arguments de la ligne de
      commande dans la liste des processus.
  - q: Que se passe-t-il si je définis la variable et --token en même temps ?
    a: >-
      Le serveur accepte le jeton si les deux valeurs sont identiques. Si elles diffèrent, il
      s'arrête aussitôt avec une erreur sur sa sortie d'erreur et le code de sortie 2.
  - q: Que fait le serveur quand le jeton manque ?
    a: >-
      Il s'arrête avant la poignée de main MCP avec le code de sortie 2. Il écrit
      `missing token: set MBOX_VIEWER_MCP_TOKEN as copied from Mbox Viewer > Settings > MCP server`
      sur sa sortie d'erreur, que la plupart des clients affichent dans leurs journaux.
  - q: Pourquoi la commande copiée ne marche-t-elle pas dans PowerShell ?
    a: >-
      Sous Windows, la commande que copie **Copier pour les autres clients** est écrite pour
      `cmd.exe`. PowerShell demande plutôt la forme
      `$env:MBOX_VIEWER_MCP_TOKEN = "<token>"; & "<path>" --mcp`.
  - q: Faut-il redémarrer Cursor après avoir modifié mcp.json ?
    a: >-
      Oui. La première installation et un changement de jeton demandent de redémarrer le client.
      Les autres changements faits dans Mbox Viewer, comme cocher une boîte mail, atteignent les
      outils dès la requête suivante.
  - q: Quel chemin d'exécutable faut-il donner sous Linux ?
    a: >-
      Donnez `/usr/bin/mbox-viewer` pour le paquet `.deb`. Pour l'AppImage, donnez le chemin du
      fichier `.AppImage` lui-même, que **Copier pour les autres clients** écrit déjà pour vous.
  - q: Puis-je lancer le serveur à la main pour le tester ?
    a: >-
      Oui. Exécutez dans un terminal la commande que donne **Copier pour les autres clients**. Le
      serveur attend alors des messages MCP sur son entrée standard et s'arrête quand cette entrée
      se ferme.
---

Tout client MCP qui lance des serveurs locaux en stdio peut utiliser Mbox Viewer, et Cursor en
fait partie. Le client a besoin de trois valeurs. La commande est le chemin de l'exécutable de
Mbox Viewer, l'argument est `--mcp` et la variable d'environnement `MBOX_VIEWER_MCP_TOKEN` porte
votre jeton d'accès. La fenêtre Paramètres copie ces valeurs pour vous : vous ne tapez jamais le
chemin ni le jeton.

## Où copier la configuration ?

1. Ouvrez les **Paramètres** et allez dans la section **Serveur MCP (agents IA)**. La case
   **Activer le serveur MCP** doit être cochée.
2. Ouvrez **Autres façons de se connecter**.
3. Cliquez sur le bouton qui correspond à votre client.

| Bouton | Ce qu'il copie | Pour quel client |
|---|---|---|
| **Copier pour Claude Desktop** | Un document JSON complet avec la clé `mcpServers` | Cursor et tout client qui lit le même format JSON |
| **Copier pour Claude Code** | Une commande `claude mcp add` | [Claude Code](/docs/mcp/claude-code) |
| **Copier pour les autres clients** | Une ligne de commande qui définit le jeton et démarre le serveur | Tout autre client stdio, ou un test à la main |

## Comment configurer Cursor ?

Cursor lit le même format JSON que Claude Desktop.

1. Cliquez sur **Copier pour Claude Desktop**.
2. Ouvrez `~/.cursor/mcp.json` dans un éditeur de texte. Créez le fichier s'il n'existe pas.
3. Si le fichier est vide, collez le texte copié tel quel. S'il contient déjà une clé
   `mcpServers`, ajoutez l'entrée `mbox-viewer` à l'intérieur et gardez les serveurs déjà
   présents.
4. Enregistrez le fichier et redémarrez Cursor.

Sur macOS, le résultat ressemble à ceci :

```json
{
  "mcpServers": {
    "mbox-viewer": {
      "command": "/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer",
      "args": ["--mcp"],
      "env": { "MBOX_VIEWER_MCP_TOKEN": "<token>" }
    }
  }
}
```

Sous Windows, le JSON copié double déjà les barres obliques inverses du chemin, comme l'exige le
format JSON. Sous Linux, le chemin est `/usr/bin/mbox-viewer` pour le paquet `.deb`, ou celui du
fichier AppImage.

## Comment configurer un autre client stdio ?

Donnez les trois valeurs au client dans son propre format de configuration.

| Champ | Valeur |
|---|---|
| Commande | Le chemin de l'exécutable. Sur macOS, c'est en général `/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer`. Sous Linux, c'est `/usr/bin/mbox-viewer` pour le paquet `.deb`, ou le fichier `.AppImage`. |
| Arguments | `--mcp` |
| Variable d'environnement | `MBOX_VIEWER_MCP_TOKEN`, qui contient le jeton |
| Transport | stdio |

Le bouton **Copier pour les autres clients** donne une ligne de commande qui contient les trois
valeurs. Sur macOS, elle a cette forme :

```sh
MBOX_VIEWER_MCP_TOKEN=<token> '/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer' --mcp
```

Sous Linux, la commande a la même forme, avec le chemin de votre installation :

```sh
MBOX_VIEWER_MCP_TOKEN=<token> '/usr/bin/mbox-viewer' --mcp
MBOX_VIEWER_MCP_TOKEN=<token> '/home/alex/Applications/mbox-viewer.AppImage' --mcp
```

Sous Windows, la commande copiée est écrite pour `cmd.exe` :

```bat
set "MBOX_VIEWER_MCP_TOKEN=<token>" && "<path to mbox-viewer.exe>" --mcp
```

Dans PowerShell, utilisez plutôt cette forme :

```powershell
$env:MBOX_VIEWER_MCP_TOKEN = "<token>"; & "<path to mbox-viewer.exe>" --mcp
```

Dans la configuration d'un client, saisissez la commande, l'argument et la variable dans des champs
séparés, comme le fait le JSON ci-dessus. Le client lance la commande sans passer par un shell, et
le chemin n'a donc pas besoin de guillemets à cet endroit.

## Et si le client ne sait pas définir de variable d'environnement ?

Le serveur accepte aussi le jeton en argument après `--mcp` :

```sh
'/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer' --mcp --token <token>
```

> Attention : les autres comptes de l'ordinateur peuvent lire les arguments de la ligne de
> commande dans la liste des processus. N'utilisez `--token` que si le client ne propose aucune
> variable d'environnement. Si la variable et `--token` sont définies toutes les deux avec des
> valeurs différentes, le serveur s'arrête sur une erreur.

## Quelles erreurs peuvent arrêter le serveur au démarrage ?

Le serveur vérifie ses arguments avant la poignée de main MCP. En cas de problème, il écrit une
ligne sur sa sortie d'erreur et se termine avec le code 2. Le client affiche alors le serveur en
échec.

| Cause | Message après `mbox-viewer --mcp:` |
|---|---|
| Aucun jeton dans la variable ni dans `--token` | `missing token: set MBOX_VIEWER_MCP_TOKEN as copied from Mbox Viewer > Settings > MCP server` |
| Un argument inconnu après `--mcp` | `unknown argument after --mcp (accepted: --token <token>)` |
| `--token` sans valeur | `--token needs a value` |
| La variable et `--token` diffèrent | `MBOX_VIEWER_MCP_TOKEN and --token are both set and differ: keep only MBOX_VIEWER_MCP_TOKEN` |

Un jeton erroné n'arrête pas le serveur. La poignée de main réussit, puis chaque appel d'outil
répond `invalid_token` jusqu'à ce que vous colliez le jeton actuel.

## Quels chemins peuvent casser une configuration copiée ?

La configuration lance l'exemplaire de l'application que vous utilisiez au moment de la copie. La
fenêtre Paramètres affiche son chemin et vous prévient dans les cas suivants.

- Sur macOS, un exemplaire ouvert depuis l'image disque ou depuis un téléchargement en
  quarantaine tourne depuis un chemin temporaire. Déplacez Mbox Viewer dans Applications,
  ouvrez-le depuis ce dossier et copiez de nouveau la configuration.
- Sous Windows, un chemin qui contient `"`, `%`, `$` ou un accent grave ne peut pas être écrit sans
  risque dans une ligne de commande. Seul **Copier pour Claude Desktop** reste disponible, et son
  JSON fonctionne dans Cursor comme dans la plupart des clients.
- Sous Linux, une AppImage tourne depuis un point de montage temporaire qui change à chaque
  lancement. La configuration copiée désigne donc le fichier `.AppImage` : gardez ce fichier à un
  emplacement fixe. Une AppImage dont le nom contient la version casse la configuration quand une
  mise à jour la remplace, sauf si vous lui donnez un nom fixe comme `mbox-viewer.AppImage`.
- Si vous déplacez ou réinstallez l'application ailleurs, copiez de nouveau la configuration.
