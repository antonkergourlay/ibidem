---
title: Référence de la ligne de commande
description: Cette page liste chaque commande de la ligne de commande de Mbox Viewer avec ses arguments, ses options, sa classe, sa sortie JSON et ses codes de sortie.
section: command-line
order: 7
updated: 2026-12-09
published: 2026-12-06
related:
  - command-line/overview
  - command-line/search-and-read
  - command-line/index-mailboxes
  - command-line/extract-from-an-archive
  - command-line/tags-and-folders
  - command-line/settings-and-ai-model
  - mcp/tools
faq:
  - q: Combien y a-t-il de commandes ?
    a: >-
      Il y a 49 commandes réparties en sept groupes. `mbox-viewer --help` les liste dans le même
      ordre que cette page, et `mbox-viewer --help <command>` affiche le détail de l'une d'elles.
  - q: Quelles commandes ont besoin que l'application soit fermée ?
    a: >-
      Douze commandes en ont besoin. Ce sont `--index`, `--update`, `--reindex`, `--remove`,
      `--embed`, `--set-settings`, `--share`, `--unshare`, `--regenerate-mcp-token`,
      `--install-model`, `--reinstall-model` et `--uninstall-model`.
  - q: Quelles commandes demandent --yes ?
    a: >-
      Cinq commandes le demandent. Ce sont `--remove`, `--delete-tag`, `--delete-folder`,
      `--regenerate-mcp-token` et `--uninstall-model`. `--set-settings` ne le demande que pour
      remplacer un fichier de réglages illisible.
  - q: La sortie JSON est-elle stable ?
    a: >-
      Oui. Une commande qui a un équivalent MCP écrit le JSON de cet outil MCP, et les autres
      commandes écrivent les formes listées sur cette page. De nouveaux champs peuvent apparaître :
      un script doit donc ignorer les champs qu'il ne connaît pas.
  - q: Quels codes de sortie une commande peut-elle renvoyer ?
    a: >-
      Cela dépend de sa classe. Toute commande peut renvoyer 0, 2 et 4, et les commandes qui lisent
      des messages peuvent aussi renvoyer 1 et 3. Les commandes qui ont besoin que l'application
      soit fermée ajoutent 5, 6 et les codes de signal 129, 130 et 143. `--extract` ajoute 6 et les
      codes de signal.
  - q: Peut-on abréger une option ?
    a: >-
      Non. Chaque option s'écrit en entier, et une option inconnue arrête la commande avec le code
      de sortie 2. Une option qui prend une valeur accepte `--limit 20` comme `--limit=20`.
  - q: Où trouver les champs JSON des résultats MCP ?
    a: >-
      La [référence des outils](/docs/mcp/tools) les décrit. `--search` écrit le résultat de
      `search_messages`, `--message` celui de `get_message`, et ainsi de suite pour chaque
      commande qui nomme un outil MCP dans les tableaux.
  - q: Que sont --mcp et --export-mcpb ?
    a: >-
      Ils démarrent le serveur MCP et écrivent le paquet MCP de Claude Desktop. Ce ne sont pas des
      commandes de cette liste. Un agent IA lance `--mcp`, et l'application lance `--export-mcpb`
      pour vous.
---

Cette page liste les 49 commandes de Mbox Viewer {{version}} dans l'ordre de
`mbox-viewer --help`. [Utiliser Mbox Viewer depuis un terminal](/docs/command-line/overview)
explique comment lancer l'exécutable, comment désigner une boîte mail et ce que signifient les
classes. Dans les tableaux, chaque classe apparaît sous l'une de ces trois formules :

| Formule | Classes | Signification |
|---|---|---|
| Fonctionne avec l'application ouverte | Information, lecture, tags et dossiers | La commande tourne que l'application soit ouverte ou non. |
| Demande l'application fermée | Exclusive | Tant que l'application ou une autre commande de ce type utilise le dossier de données, la commande s'arrête avec le code de sortie 5 et ne change rien, sauf si `--wait` est donné. |
| Travaille sur une copie privée | Privée | La commande travaille dans son propre dossier temporaire et ne laisse rien dans la liste des boîtes mail. |

`<mailbox>` est l'identifiant, le nom, le chemin ou le début du nom d'une boîte mail. `<query>` est
une requête dans la syntaxe du champ de recherche de l'application. `<id>` est un identifiant de
message affiché par `--search`, et `<index>` est un numéro de pièce jointe affiché par `--message`.
« Sélection » désigne exactement une option parmi `--query QUERY`, `--ids LIST`, `--ids -` et
`--folder FOLDER`. Un champ JSON suivi de `?` n'apparaît que lorsqu'il a une valeur.

## Lecture

| Commande | Arguments | Options | Classe | `--json` |
|---|---|---|---|---|
| `--list-mailboxes` | (aucun) | `--json` | Fonctionne avec l'application ouverte | `{ "mailboxes": [ { "id", "name", "path", "kind", "status", "message_count", ... } ] }` (le résultat de `list_mailboxes`) |
| `--search` | `<mailbox> [<query>...]` | `--limit N`, `--offset N`, `--sort ORDER`, `--mode MODE`, `--json` | Fonctionne avec l'application ouverte | `{ "total", "offset", "limit", "items": [...], "next_offset", "warnings"? }` (le résultat de `search_messages`) |
| `--search-all` | `[<query>...]` | `--limit N`, `--offset N`, `--sort ORDER`, `--mode MODE`, `--json` | Fonctionne avec l'application ouverte | le résultat de `search_all_mailboxes` |
| `--count` | `<mailbox> [<query>...]` | `--json` | Fonctionne avec l'application ouverte | `{ "total", "warnings"? }` |
| `--message` | `<mailbox> <id>` | `--max-chars N`, `--json` | Fonctionne avec l'application ouverte | le résultat de `get_message` |
| `--thread` | `<mailbox> <id>` | `--json` | Fonctionne avec l'application ouverte | le résultat de `get_thread` |
| `--raw` | `<mailbox> <id>` | `--out FILE`, `--overwrite` (avec `--out`), `--json` | Fonctionne avec l'application ouverte | `{ "id", "size", "raw" }`, ou `{ "id", "size", "path" }` avec `--out` |
| `--attachment-text` | `<mailbox> <id> <index>` | `--max-chars N`, `--json` | Fonctionne avec l'application ouverte | le résultat de `get_attachment_text` |
| `--save-attachment` | `<mailbox> <id> <index>` | `--out FOLDER` ou `--out -` (obligatoire), `--file-name NAME`, `--overwrite`, `--json` | Fonctionne avec l'application ouverte | `{ "path", "file_name", "size" }` (le résultat de `save_attachment`). `--out -` écrit les octets et refuse `--json`, `--file-name` et `--overwrite`. |
| `--similar` | `<mailbox> <id>` | `--limit N`, `--json` | Fonctionne avec l'application ouverte | le résultat de `search_similar` |
| `--stats` | `<mailbox> [<query>...]` | `--group-by GROUP` (obligatoire), `--limit N`, `--json` | Fonctionne avec l'application ouverte | le résultat de `get_statistics` |
| `--people` | `<mailbox>` | `--query TEXT`, `--sort FIELD`, `--order asc\|desc`, `--offset N`, `--limit N`, `--json` | Fonctionne avec l'application ouverte | `{ "total", "offset", "limit", "people": [ { "address", "name"?, "names"?, "domain"?, "messages", "from", "to", "first_date"?, "last_date"?, "threads", "attachments" } ], "next_offset"? }` (le résultat de `list_people`, où `next_offset` est l'`--offset` de la page suivante) |
| `--labels` | `<mailbox>` | `--json` | Fonctionne avec l'application ouverte | le résultat de `list_labels` |
| `--suggest-senders` | `<mailbox> <prefix>` | `--json` | Fonctionne avec l'application ouverte | `{ "suggestions": [ { "value", "count" } ] }` |

[Chercher et lire vos messages en ligne de commande](/docs/command-line/search-and-read) décrit ces
commandes avec des exemples.

## Boîtes mail

| Commande | Arguments | Options | Classe | `--json` |
|---|---|---|---|---|
| `--list-archive` | `<zip>` | `--json` | Fonctionne avec l'application ouverte (elle ne lit aucun dossier de données) | `{ "entries": [ { "name", "kind", "size" } ] }` |
| `--index` | `<path>...` | `--entry NAME` (exactement un chemin `.zip`), `--no-embed`, `--wait DURATION`, `--progress FORMAT`, `--json` | Demande l'application fermée | résultats |
| `--update` | `[<mailbox>...]`, toutes les boîtes mail si aucune n'est donnée | `--no-embed`, `--wait DURATION`, `--progress FORMAT`, `--json` | Demande l'application fermée | résultats |
| `--reindex` | `<mailbox>...` | `--no-embed`, `--wait DURATION`, `--progress FORMAT`, `--json` | Demande l'application fermée | résultats |
| `--remove` | `<mailbox>...` | `--yes` (obligatoire), `--wait DURATION`, `--json` | Demande l'application fermée | résultats |
| `--embed` | `[<mailbox>...]`, toutes les boîtes mail prêtes si aucune n'est donnée | `--wait DURATION`, `--progress FORMAT`, `--json` | Demande l'application fermée | résultats |

« Résultats » désigne cet objet, avec un élément par chemin ou par boîte mail :

```json
{
  "results": [
    {
      "input": "<the argument>",
      "action": "indexed",
      "mailbox": { "id": "...", "name": "...", "status": "ready" },
      "messages": 48213,
      "errors": 0,
      "status_reason": "<when the mailbox ended in an error state>",
      "error": { "code": "...", "message": "...", "params": {} },
      "ai_search": { "state": "failed", "error": { "code": "internal", "message": "..." } }
    }
  ]
}
```

Les valeurs possibles de `action` sont `indexed`, `reindexed`, `unchanged`, `prepared`, `removed`,
`failed`, `missing` et `cancelled`. `mailbox` est l'élément de `list_mailboxes`, ou `null` quand aucune boîte mail
n'existe pour la cible. `messages`, `errors`, `status_reason` et `error` n'apparaissent que
lorsqu'ils s'appliquent. `ai_search` apparaît quand `--index`, `--update` ou `--reindex` a préparé
la boîte mail pour la recherche IA. Son `state` vaut `queued`, `running`, `ready`, `partial`,
`cancelled` ou `failed`, et un état en échec ajoute `error` et fait sortir la commande avec le
code 6. [Indexer des boîtes mail en ligne de
commande](/docs/command-line/index-mailboxes) décrit ces commandes.

## Extraction

| Commande | Arguments | Options | Classe | `--json` |
|---|---|---|---|---|
| `--export` | `<mailbox>` | Sélection (obligatoire), `--out FOLDER` (obligatoire), `--format FORMAT`, `--file-name NAME`, `--overwrite`, `--json` | Fonctionne avec l'application ouverte | `{ "path", "file_name", "format", "messages", "size" }` (le résultat de `export_messages`) |
| `--extract` | `<path>...` | `--out FOLDER` (obligatoire), `--query QUERY` (par défaut, tous les messages), `--entry NAME`, `--format FORMAT`, `--file-name NAME` (une seule boîte mail), `--overwrite`, `--work-dir FOLDER`, `--progress FORMAT`, `--json` | Travaille sur une copie privée | `{ "indexed", "sources": [ <list_mailboxes item> ], "exports": [ <export_messages result> ] }` |

Un fichier d'export contient au plus 10 000 messages et 2 Gio, et `--ids` accepte 10 000
identifiants pour `--export`. Une sélection plus grosse arrête les deux commandes avec
`export_too_many` ou `export_too_large` et le code de sortie 1. Aucun fichier n'est alors
écrit. [Extraire les messages qui correspondent à une
recherche](/docs/command-line/extract-from-an-archive) décrit les deux commandes.

## Tags et dossiers

| Commande | Arguments | Options | Classe | `--json` |
|---|---|---|---|---|
| `--tags-and-folders` | `<mailbox>` | `--json` | Fonctionne avec l'application ouverte | le résultat de `list_tags_and_folders` |
| `--create-tag` | `<mailbox> <name>` | `--color COLOR`, `--json` | Fonctionne avec l'application ouverte | `{ "tag", "created" }` |
| `--update-tag` | `<mailbox> <tag>` | `--name NAME`, `--color COLOR` (au moins une), `--json` | Fonctionne avec l'application ouverte | `{ "tag" }` |
| `--delete-tag` | `<mailbox> <tag>` | `--yes` (obligatoire), `--json` | Fonctionne avec l'application ouverte | `{ "tag", "deleted": true }` |
| `--add-tag` | `<mailbox> <tag>...` | Sélection (obligatoire), `--dry-run`, `--json` | Fonctionne avec l'application ouverte | `{ "updated", "unknown_ids", "matched" }` |
| `--remove-tag` | `<mailbox> <tag>...` | Sélection (obligatoire), `--dry-run`, `--json` | Fonctionne avec l'application ouverte | `{ "updated", "unknown_ids", "matched" }` |
| `--create-folder` | `<mailbox> <name>` | `--query QUERY`, `--json` | Fonctionne avec l'application ouverte | `{ "folder", "created", "added"? }` |
| `--create-dynamic-folder` | `<mailbox> <name>` | `--query QUERY` (obligatoire), `--json` | Fonctionne avec l'application ouverte | `{ "folder" }` |
| `--rename-folder` | `<mailbox> <folder> <new name>` | `--json` | Fonctionne avec l'application ouverte | `{ "folder" }` |
| `--delete-folder` | `<mailbox> <folder>` | `--yes` (obligatoire), `--json` | Fonctionne avec l'application ouverte | `{ "folder", "deleted": true }` |
| `--add-to-folder` | `<mailbox> <folder>` | Sélection (obligatoire), `--dry-run`, `--json` | Fonctionne avec l'application ouverte | `{ "updated", "unknown_ids", "matched" }` |
| `--remove-from-folder` | `<mailbox> <folder>` | Sélection (obligatoire), `--dry-run`, `--json` | Fonctionne avec l'application ouverte | `{ "updated", "unknown_ids", "matched" }` |
| `--set-folder-query` | `<mailbox> <folder>` | `--query QUERY` (obligatoire), `--json` | Fonctionne avec l'application ouverte | `{ "folder" }` |
| `--refresh-folders` | `<mailbox> [<folder>...]`, les dossiers qui ne sont plus à jour si aucun n'est donné | `--json` | Fonctionne avec l'application ouverte | `{ "folders": [ <folder item> ] }` |

Avec `--dry-run`, les quatre commandes groupées écrivent `{ "matched", "unknown_ids", "dry_run": true }`.
Leur sélection accepte jusqu'à 500 000 messages. Les objets tag et dossier sont les éléments du
résultat de `list_tags_and_folders`. [Étiqueter et classer des messages par
script](/docs/command-line/tags-and-folders) décrit ces commandes.

## Réglages et MCP

| Commande | Arguments | Options | Classe | `--json` |
|---|---|---|---|---|
| `--settings` | (aucun) | `--json` | Fonctionne avec l'application ouverte | les réglages, avec `mcp.token` toujours `null` et `mcp.token_set` |
| `--set-settings` | (aucun) | `--language LANGUAGE`, `--mcp on\|off`, `--mcp-writes on\|off`, `--mcp-export-dir FOLDER\|none`, `--model-prompt ask\|never` (au moins une), `--yes`, `--wait DURATION`, `--json` | Demande l'application fermée | les réglages, comme les affiche `--settings` |
| `--share` | `<mailbox>...` | `--wait DURATION`, `--json` | Demande l'application fermée | les réglages, comme les affiche `--settings` |
| `--unshare` | `<mailbox>...` | `--wait DURATION`, `--json` | Demande l'application fermée | les réglages, comme les affiche `--settings` |
| `--regenerate-mcp-token` | (aucun) | `--yes` (obligatoire), `--wait DURATION`, `--json` | Demande l'application fermée | les réglages, comme les affiche `--settings` |
| `--mcp-config` | (aucun) | `--json` | Fonctionne avec l'application ouverte | les extraits de configuration MCP, jeton compris |

[Gérer les réglages et le modèle IA depuis un terminal](/docs/command-line/settings-and-ai-model)
décrit ces commandes.

## Modèle de recherche IA

| Commande | Arguments | Options | Classe | `--json` |
|---|---|---|---|---|
| `--model-status` | (aucun) | `--json` | Fonctionne avec l'application ouverte | l'état du modèle, `{ "state", "model_id", "download_bytes", "bytes_done", "installed_at", "error", "fallback_available", "prompt", "snoozed_until", "model_dir" }` |
| `--install-model` | (aucun) | `--allow-fallback`, `--no-embed`, `--wait DURATION`, `--progress FORMAT`, `--json` | Demande l'application fermée | l'état du modèle |
| `--reinstall-model` | (aucun) | `--no-embed`, `--wait DURATION`, `--progress FORMAT`, `--json` | Demande l'application fermée | l'état du modèle |
| `--uninstall-model` | (aucun) | `--yes` (obligatoire), `--wait DURATION`, `--json` | Demande l'application fermée | l'état du modèle |

Le champ `state` prend la valeur `not_installed`, `downloading`, `verifying`, `installed` ou
`failed`. `--model-status`
ne donne que `not_installed`, `installed` ou `failed`, car il ne lit jamais le téléchargement d'un
autre processus. `--uninstall-model --yes` sans modèle installé ne change rien et s'arrête avec le
code 0, même quand l'application est ouverte.

## Information

| Commande | Arguments | Options | Classe | `--json` |
|---|---|---|---|---|
| `--paths` | (aucun) | `--json` | Fonctionne avec l'application ouverte | `{ "data_dir", "logs_dir", "audit_log", "settings_file", "model_dir", "executable" }` |
| `--help` | `[<command>]` | (aucune) | Fonctionne avec l'application ouverte | (texte seulement) |
| `--version` | (aucun) | (aucune) | Fonctionne avec l'application ouverte | (texte seulement : `mbox-viewer {{version}}`, suivi de ` (headless)` dans la version sans fenêtre) |

`--help add-tag` et `--help --add-tag` affichent la même aide. Deux options démarrent l'application
dans un autre mode et ne sont pas des commandes de cette liste. `--mcp` lance le serveur MCP que
démarrent les agents IA, et `--export-mcpb <path>` écrit le paquet qu'installe Claude Desktop.

La version sans fenêtre, compilée sans l'application de bureau, accepte toutes les commandes de
cette page et les deux modes. Lancée sans commande, elle s'arrête avec le code 2 et renvoie vers
`--help`. L'[image Docker](/docs/command-line/docker) contient cette version.

## Quelles sont les options ?

| Option | Valeurs | Commandes | Effet |
|---|---|---|---|
| `--limit N` | 1 à 1000 (50 par défaut), 1 à 50 pour `--similar` (10 par défaut), 1 à 100 pour `--stats` (20 par défaut) | `--search`, `--search-all`, `--people`, `--similar`, `--stats` | Elle fixe le nombre de résultats affichés. |
| `--offset N` | 0 à 10000 (0 par défaut), 0 à 100000 pour `--people` | `--search`, `--search-all`, `--people` | Elle saute d'abord ce nombre de résultats. |
| `--sort ORDER` | `date_desc` (par défaut), `date_asc` ou `relevance`, ou un champ pour `--people` | `--search`, `--search-all`, `--people` | Elle trie les résultats. Avec `--people`, le champ est `messages` (par défaut), `from`, `to`, `first`, `last`, `threads`, `attachments`, `name` ou `address`. |
| `--order asc\|desc` | `asc` ou `desc` | `--people` | Elle trie dans l'ordre croissant ou décroissant. Par défaut, les nombres et les dates vont du plus grand ou du plus récent au plus petit, et les noms et les adresses suivent l'ordre alphabétique. |
| `--mode MODE` | `keyword` (par défaut), `semantic` ou `hybrid` | `--search`, `--search-all` | Elle choisit la façon de comparer la requête aux messages. Les deux derniers modes demandent le modèle de recherche IA. |
| `--max-chars N` | 1000 à 20000 pour `--message`, 1000 à 200000 pour `--attachment-text` (20000 par défaut) | `--message`, `--attachment-text` | Elle coupe le texte à N caractères. |
| `--group-by GROUP` | `sender`, `domain`, `month`, `label` ou `weekday` | `--stats` | Elle choisit la façon de compter les messages. |
| `--query QUERY` | Une requête, ou des mots pour `--people` (200 caractères au plus) | `--export`, `--extract`, les commandes groupées, `--create-folder`, `--create-dynamic-folder`, `--set-folder-query`, `--people` | Elle sélectionne les messages qui correspondent. Une requête vide sélectionne tous les messages. Avec `--people`, elle garde les personnes dont le nom, l'adresse ou le domaine contient chacun des mots. Les majuscules et les accents ne comptent pas. |
| `--ids LIST` | Des identifiants séparés par des virgules, ou `-` pour l'entrée standard | `--export`, les commandes groupées | Elle sélectionne les messages qui portent ces identifiants. |
| `--folder FOLDER` | Un nom ou un identifiant de dossier | `--export`, les commandes groupées | Elle sélectionne les messages du dossier. |
| `--format FORMAT` | `mbox` (par défaut) ou `eml_zip` | `--export`, `--extract` | Elle écrit un fichier `.mbox` ou un zip de fichiers `.eml`. |
| `--out PATH` | Un dossier existant, un fichier pour `--raw`, ou `-` pour `--save-attachment` | `--raw`, `--save-attachment`, `--export`, `--extract` | Elle indique où la sortie est écrite. |
| `--file-name NAME` | Un simple nom de fichier | `--save-attachment`, `--export`, `--extract` | Elle nomme le fichier écrit. |
| `--overwrite` | (aucune) | `--raw`, `--save-attachment`, `--export`, `--extract` | Elle remplace un fichier du même nom. |
| `--entry NAME` | Une entrée affichée par `--list-archive` | `--index`, `--extract` | Elle ouvre une seule entrée d'une archive zip unique. |
| `--work-dir FOLDER` | Un dossier existant | `--extract` | Elle place la copie privée dans ce dossier à la place du dossier temporaire du système. |
| `--color COLOR` | 0 à 15, ou `red`, `orange`, `amber`, `yellow`, `lime`, `green`, `emerald`, `teal`, `cyan`, `sky`, `blue`, `indigo`, `violet`, `purple`, `pink` ou `rose` | `--create-tag`, `--update-tag` | Elle fixe la couleur du tag. |
| `--name NAME` | Un nom de tag | `--update-tag` | Elle renomme le tag. |
| `--dry-run` | (aucune) | `--add-tag`, `--remove-tag`, `--add-to-folder`, `--remove-from-folder` | Elle affiche le nombre de messages concernés et ne change rien. |
| `--language LANGUAGE` | `system`, `en` ou `fr` | `--set-settings` | Elle fixe la langue de l'application. |
| `--mcp on\|off` | `on` ou `off` | `--set-settings` | Elle active ou arrête le serveur MCP. |
| `--mcp-writes on\|off` | `on` ou `off` | `--set-settings` | Elle autorise ou non les agents IA à ajouter des tags, classer et exporter des messages. |
| `--mcp-export-dir FOLDER\|none` | Un dossier existant, ou `none` | `--set-settings` | Elle fixe ou vide le dossier d'export des agents IA. |
| `--model-prompt ask\|never` | `ask` ou `never` | `--set-settings` | Elle affiche ou masque la proposition d'installer le modèle de recherche IA au démarrage. |
| `--allow-fallback` | (aucune) | `--install-model` | Elle accepte le téléchargement depuis le serveur de secours si le serveur principal échoue. |
| `--no-embed` | (aucune) | `--index`, `--update`, `--reindex`, `--install-model`, `--reinstall-model` | Elle ne prépare ensuite aucune boîte mail pour la recherche IA. |
| `--yes` | (aucune) | `--remove`, `--delete-tag`, `--delete-folder`, `--regenerate-mcp-token`, `--uninstall-model`, `--set-settings` | Elle confirme un changement qui perd des données ou qui coupe les agents IA connectés. |
| `--wait DURATION` | `30s`, `90m`, `8h`, `7d` (de 1 seconde à 7 jours) | Toute commande qui a besoin que l'application soit fermée | Elle attend le dossier de données au lieu de sortir avec le code 5. |
| `--progress FORMAT` | `text` (par défaut), `json` ou `none` | `--index`, `--update`, `--reindex`, `--embed`, `--install-model`, `--reinstall-model`, `--extract` | Elle choisit la façon d'écrire la progression sur la sortie d'erreur. |
| `--json` | (aucune) | Toutes les commandes sauf `--help` et `--version` | Elle écrit le résultat en JSON. |
| `--` | (aucune) | Toutes les commandes | Elle termine les options, pour qu'un mot de la requête puisse commencer par `--`. |

## Quels codes de sortie chaque classe renvoie-t-elle ?

| Code | Signification | Information | Lecture, tags et dossiers | Application fermée | Copie privée |
|---|---|---|---|---|---|
| 0 | La commande a réussi. | Oui | Oui | Oui | Oui |
| 1 | Un élément est introuvable ou pas prêt (boîte mail, message, pièce jointe, tag, dossier, modèle), un index ou un fichier de tags est illisible, ou l'application refuse le changement. Rien n'a été modifié. | Non | Oui | Oui | Oui |
| 2 | Les arguments sont incorrects, un nom correspond à plusieurs boîtes mail, un nom ou une couleur n'est pas valide, ou `--yes` manque. | Oui | Oui | Oui | Oui |
| 3 | Le dossier de données de l'application est illisible. | Non | Oui | Oui | Oui |
| 4 | La sortie ou un fichier ne peut pas être écrit. | Oui | Oui | Oui | Oui |
| 5 | L'application ou une autre commande utilise le dossier de données (après `--wait`, s'il est donné). Rien n'a été modifié. | Non | Non | Oui | Non |
| 6 | Une tâche a tourné et a échoué pour au moins une cible. Le résultat est quand même écrit. | Non | Non | Oui | Oui |
| 129, 130, 143 | SIGHUP, Ctrl-C ou SIGTERM a interrompu la commande, et les tâches ont été annulées proprement. | Non | Non | Oui | Oui |

`--help`, `--version` et `--paths` font partie de la classe information. Une commande de
lecture, de tags ou de dossiers arrêtée par Ctrl-C se termine tout de suite avec le code par
défaut du système, et chacune de ses écritures est soit complète, soit absente.
