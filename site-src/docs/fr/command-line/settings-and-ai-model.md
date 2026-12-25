---
title: Gérer les réglages et le modèle IA depuis un terminal
description: Lisez et modifiez les réglages de Mbox Viewer, partagez des boîtes mail avec les agents IA, affichez la configuration MCP et installez le modèle IA.
section: command-line
order: 6
updated: 2026-12-06
published: 2026-12-06
related:
  - command-line/overview
  - command-line/index-mailboxes
  - command-line/reference
  - settings/reference
  - search/ai-search
  - mcp/overview
  - mcp/permissions
  - getting-started/where-your-data-lives
faq:
  - q: Peut-on modifier un réglage pendant que l'application est ouverte ?
    a: >-
      Non. `--set-settings`, `--share`, `--unshare` et `--regenerate-mcp-token` s'arrêtent avec le
      code de sortie 5 tant que l'application tourne, car celle-ci écrirait sa propre copie des
      réglages par-dessus le changement. `--settings` les lit à tout moment.
  - q: Pourquoi --settings n'affiche-t-il pas le jeton MCP ?
    a: >-
      Le jeton est un secret, et les réglages finissent souvent dans des journaux et des demandes
      d'assistance. `--settings` indique seulement `set` ou `not set`. `--mcp-config` affiche le
      jeton, car un agent IA en a besoin.
  - q: Comment configurer un agent IA sur une machine sans écran ?
    a: >-
      Lancez `mbox-viewer --set-settings --mcp on`, partagez les boîtes mail avec `--share`, puis
      copiez la sortie de `mbox-viewer --mcp-config` dans la configuration de l'agent.
  - q: Que deviennent mes agents IA quand je régénère le jeton ?
    a: >-
      Ils cessent de fonctionner jusqu'à ce que vous les configuriez de nouveau.
      `--regenerate-mcp-token` demande `--yes`, et la sortie de `--mcp-config` donne la nouvelle
      configuration.
  - q: Comment installer le modèle de recherche IA sans l'application ?
    a: >-
      Fermez l'application et lancez `mbox-viewer --install-model`. La commande télécharge 149 Mo,
      installe le modèle et prépare les boîtes mail pour la recherche IA. La progression s'affiche
      sur la sortie d'erreur.
  - q: À quoi sert --allow-fallback ?
    a: >-
      Il accepte à l'avance le téléchargement plus lourd depuis le serveur de secours. Quand la copie
      habituelle du modèle n'est plus disponible, la commande télécharge alors le modèle d'origine
      (531 Mo) et le convertit sur cet ordinateur au lieu de s'arrêter avec le code de sortie 6.
  - q: --install-model télécharge-t-il le modèle deux fois ?
    a: >-
      Non. Quand le modèle est déjà installé, la commande ne télécharge rien et prépare seulement
      les boîtes mail qui en ont encore besoin. Un téléchargement interrompu reprend là où il
      s'est arrêté.
  - q: Que supprime --uninstall-model ?
    a: >-
      Il supprime le modèle de recherche IA et les données de recherche IA de chaque boîte mail. Les
      boîtes mail, leurs index, leurs tags et leurs dossiers restent, et la recherche par mots-clés
      continue de fonctionner. Quand aucun modèle n'est installé, il ne change rien et s'arrête avec
      le code 0, même quand l'application est ouverte.
  - q: Où se trouvent le dossier de données et les journaux ?
    a: >-
      Lancez `mbox-viewer --paths`. La commande affiche le dossier de données, le dossier des
      journaux, le journal d'audit MCP, le fichier des réglages, le dossier du modèle et
      l'exécutable, et elle ne crée rien.
---

Les commandes de réglages et de modèle font ce que fait le panneau **Réglages** de l'application.
Elles lisent et modifient les réglages, choisissent les boîtes mail que les agents IA peuvent voir,
affichent la configuration dont un agent IA a besoin et installent ou retirent le modèle de
recherche IA. Elles servent sur un serveur, par SSH ou dans un script qui prépare plusieurs
ordinateurs. Les commandes qui modifient quelque chose ont besoin que l'application soit fermée,
comme l'explique [Utiliser Mbox Viewer depuis un terminal](/docs/command-line/overview).

| Commande | Avec l'application ouverte | Ce qu'elle fait |
|---|---|---|
| `--settings` | Elle fonctionne. | Elle affiche les réglages. Le jeton MCP n'est jamais affiché. |
| `--set-settings` | Elle s'arrête avec le code 5. | Elle modifie un ou plusieurs réglages. |
| `--share` | Elle s'arrête avec le code 5. | Elle partage des boîtes mail avec les agents IA. |
| `--unshare` | Elle s'arrête avec le code 5. | Elle arrête le partage de boîtes mail. |
| `--regenerate-mcp-token` | Elle s'arrête avec le code 5. | Elle remplace le jeton MCP. Elle demande `--yes`. |
| `--mcp-config` | Elle fonctionne. | Elle affiche la configuration MCP des agents IA avec le jeton. |
| `--paths` | Elle fonctionne. | Elle affiche les dossiers et les fichiers qu'utilise Mbox Viewer. |
| `--model-status` | Elle fonctionne. | Elle indique si le modèle de recherche IA est installé. |
| `--install-model` | Elle s'arrête avec le code 5. | Elle télécharge et installe le modèle. Les boîtes mail sont ensuite préparées pour la recherche IA. |
| `--reinstall-model` | Elle s'arrête avec le code 5. | Elle télécharge et installe de nouveau le modèle. |
| `--uninstall-model` | Elle s'arrête avec le code 5, sauf si aucun modèle n'est installé. | Elle retire le modèle et les données de recherche IA. Elle demande `--yes`. |

## Comment lire les réglages ?

```sh
mbox-viewer --settings
```

```text
language               system
mcp.enabled            on
mcp.token              set
mcp.allowed_mailboxes  All mail, Work
mcp.allow_writes       off
mcp.export_dir         none
model.status           installed
model.prompt           ask
model.installed_at     2026-11-30 18:02:11 UTC
model.snoozed_until    none
```

Les boîtes mail partagées sont affichées par leur nom, et les dates en UTC. Avec `--json`, la
commande écrit l'objet des réglages de l'application, où `mcp.token` vaut toujours `null` et
`mcp.token_set` vaut `true` ou `false`. `allowed_mailboxes` contient alors des identifiants de
boîtes mail. Quand `settings.json` est illisible, la commande affiche les réglages par défaut et
une remarque sur la sortie d'erreur le signale. La [référence des
paramètres](/docs/settings/reference) explique chaque réglage.

## Comment modifier les réglages ?

```sh
mbox-viewer --set-settings --language fr
mbox-viewer --set-settings --mcp on --mcp-writes on --mcp-export-dir ~/Exports
mbox-viewer --set-settings --mcp-export-dir none --model-prompt never
```

| Option | Valeurs | Réglage |
|---|---|---|
| `--language LANGUAGE` | `system`, `en` ou `fr` | La langue de la fenêtre. `system` suit la langue de l'ordinateur. |
| `--mcp on\|off` | `on` ou `off` | Le serveur MCP qui donne accès aux agents IA. Sa première activation crée le jeton. |
| `--mcp-writes on\|off` | `on` ou `off` | Ce réglage indique si les agents IA peuvent ajouter des tags, classer et exporter des messages. |
| `--mcp-export-dir FOLDER\|none` | Un dossier existant, ou `none` | Le dossier où les agents IA peuvent écrire leurs exports. `none` le vide. |
| `--model-prompt ask\|never` | `ask` ou `never` | Ce réglage indique si l'application propose d'installer le modèle de recherche IA au démarrage. |
| `--yes` | (aucune) | Elle permet à la commande de remplacer un `settings.json` illisible. |

Donnez au moins une option. La commande affiche les nouveaux réglages sous la même forme que
`--settings`. Un dossier d'export relatif part du dossier courant. Un dossier qui n'existe pas, le
dossier personnel, la racine d'un disque ou un dossier situé dans le dossier de données de
l'application arrête la commande avec `invalid_export_dir` et le code de sortie 2. Quand le
serveur MCP est arrêté, une remarque rappelle que les agents IA verront le changement une fois le
serveur activé.

Quand `settings.json` est illisible, `--set-settings` refuse de le remplacer et s'arrête avec le
code de sortie 2, car le fichier contient peut-être votre jeton et vos boîtes mail partagées. Le
message dit `--yes replaces it with the default settings plus this change (MCP token and shared
mailboxes included)`. Relancez la commande avec `--yes` pour le remplacer par les réglages par défaut plus votre
changement. `--share`, `--unshare` et `--regenerate-mcp-token` refusent aussi dans ce cas, et le
message donne la commande qui répare le fichier.

## Comment partager des boîtes mail avec les agents IA ?

```sh
mbox-viewer --set-settings --mcp on
mbox-viewer --share "All mail" Work
mbox-viewer --unshare Work
mbox-viewer --mcp-config
```

`--share` ajoute des boîtes mail à la liste de celles que les agents IA peuvent voir, et
`--unshare` les en retire. Chaque boîte mail se désigne comme dans les autres commandes, par son
identifiant, son nom, son chemin ou le début de son nom. Une boîte mail inconnue arrête la
commande avec le code de sortie 1 avant tout changement, et partager deux fois une boîte mail ne
change rien. [Autorisations et modèle de sécurité](/docs/mcp/permissions) explique ce à quoi une
boîte mail partagée donne accès.

### Comment obtenir la configuration d'un agent IA ?

`--mcp-config` affiche la configuration dont ont besoin Claude Desktop, Cursor, Claude Code et les
autres clients MCP, en trois parties titrées :

```text
Claude Desktop and Cursor (mcpServers JSON):
{ "mcpServers": { "mbox-viewer": { "command": "...", "args": ["--mcp"], "env": { "MBOX_VIEWER_MCP_TOKEN": "..." } } } }

Claude Code:
claude mcp add --scope user mbox-viewer -e MBOX_VIEWER_MCP_TOKEN=... -- '/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer' --mcp

Other clients:
MBOX_VIEWER_MCP_TOKEN=... '/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer' --mcp
```

> Attention : la sortie contient le jeton MCP, qui donne accès à vos boîtes mail partagées. Gardez-la
> hors des documents partagés, des tickets et des captures d'écran. Quand la sortie standard est un
> terminal, la commande vous le rappelle sur la sortie d'erreur.

Sans jeton, la commande s'arrête avec le code de sortie 1 et dit `the MCP server has no token:
enable it first with --set-settings --mcp on`. Elle avertit aussi sur la sortie d'erreur quand le
serveur MCP est arrêté, et quand l'exécutable tourne depuis un emplacement sur lequel la
configuration ne peut pas compter. Un volume amovible et l'emplacement temporaire qu'utilise macOS
pour une application située hors du dossier Applications en sont deux exemples. Avec `--json`, la
commande écrit les mêmes extraits que l'application. Les pages [Configurer Claude
Desktop](/docs/mcp/claude-desktop), [Configurer Claude Code](/docs/mcp/claude-code) et [Configurer
Cursor et les autres clients](/docs/mcp/other-clients) indiquent où va chaque partie.

### Comment remplacer le jeton MCP ?

```sh
mbox-viewer --regenerate-mcp-token --yes
mbox-viewer --mcp-config
```

L'ancien jeton cesse de fonctionner : chaque agent IA doit donc être configuré de nouveau avec la
nouvelle sortie de `--mcp-config`. Sans `--yes`, la commande l'explique, ne change rien et
s'arrête avec le code 2.

## Où se trouvent les fichiers de Mbox Viewer ?

```sh
mbox-viewer --paths
```

```text
data_dir       /Users/alex/Library/Application Support/com.mboxviewer.viewer
logs_dir       /Users/alex/Library/Logs/com.mboxviewer.viewer
audit_log      /Users/alex/Library/Logs/com.mboxviewer.viewer/mcp-audit.jsonl
settings_file  /Users/alex/Library/Application Support/com.mboxviewer.viewer/settings.json
model_dir      /Users/alex/Library/Application Support/com.mboxviewer.viewer/models/potion-multilingual-128M-int8
executable     /Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer
```

`--paths` ne lit rien et ne crée rien : la commande fonctionne donc aussi avant le premier
démarrage de l'application. Avec `--json`, elle écrit les mêmes six clés, et `executable` vaut
`null` quand le chemin du programme est introuvable. [Où sont stockées vos
données](/docs/getting-started/where-your-data-lives) décrit chaque dossier.

## Comment installer le modèle de recherche IA ?

```sh
mbox-viewer --model-status
mbox-viewer --install-model
```

`--model-status` lit l'état du modèle sans rien modifier. La commande affiche `state`
(`not_installed`, `installed` ou `failed`), l'identifiant du modèle, la taille du téléchargement
et la date d'installation. Avec `--json`, elle écrit l'objet d'état du modèle de l'application,
dont le champ `state` donne la même valeur. Elle ne signale jamais un téléchargement mené par un
autre processus.

`--install-model` télécharge le modèle (149 Mo), le vérifie, l'installe, puis prépare chaque boîte
mail prête pour la recherche IA. La progression va sur la sortie d'erreur, avec des tailles en
unités binaires : le téléchargement de 149 Mo s'affiche `141.8 MB` :

```text
Downloading the AI search model: 48.6 MB of 141.8 MB (34%)
```

- `--no-embed` installe le modèle et ne prépare aucune boîte mail. `--embed` les prépare plus
  tard, comme le montre [Indexer des boîtes mail en ligne de
  commande](/docs/command-line/index-mailboxes).
- Quand le modèle est déjà installé, la commande ne télécharge rien. Elle prépare les boîtes mail
  qui en ont encore besoin et dit `the AI search model is already installed`.
- Ctrl-C annule le téléchargement et sort avec le code 130. Le `--install-model` suivant le
  reprend.
- Un téléchargement qui échoue sort avec le code 6 et donne la raison sur la sortie d'erreur. Il
  en va de même pour une boîte mail qui ne peut pas être préparée.

### Et si la copie habituelle du modèle a disparu ?

Le modèle vient d'une copie int8 qui peut disparaître un jour. Si c'est le cas, la commande
s'arrête avec le code 6 et propose `--allow-fallback` :

```sh
mbox-viewer --install-model --allow-fallback
```

Avec `--allow-fallback`, la commande télécharge le modèle d'origine depuis son dépôt officiel
(531 Mo) quand la copie habituelle échoue, et le convertit sur cet ordinateur en un modèle
identique. Sans l'option, elle ne télécharge jamais le fichier plus lourd. La page [Recherche
IA](/docs/search/ai-search) explique d'où viennent les fichiers.

### Comment réinstaller ou retirer le modèle ?

```sh
mbox-viewer --reinstall-model
mbox-viewer --uninstall-model --yes
```

`--reinstall-model` supprime le modèle installé et le télécharge de nouveau, ce qui répare des
fichiers abîmés. La commande ne se rabat jamais sur le modèle d'origine : lancez
`--install-model --allow-fallback` quand elle vous le demande. `--uninstall-model` supprime le
modèle et les données de recherche IA de chaque boîte mail. Sans `--yes`, la commande explique ce
qu'elle supprimerait, ne change rien et s'arrête avec le code 2. Sans modèle installé,
`--uninstall-model --yes` ne change rien, garde vos réglages et s'arrête avec le code 0, même quand
l'application est ouverte. Elle affiche l'état du modèle et la remarque `the AI search model is not
installed; nothing was changed`. Les deux commandes affichent le nouvel état du modèle, et
la recherche par mots-clés continue de fonctionner sans lui.
