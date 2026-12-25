---
title: Étiqueter et classer des messages par script
description: Créez des tags et des dossiers, classez des messages par requête ou par identifiant et actualisez les dossiers dynamiques, l'application restant ouverte.
section: command-line
order: 5
updated: 2026-12-06
published: 2026-12-06
related:
  - command-line/overview
  - command-line/search-and-read
  - command-line/reference
  - sort-and-classify/tags
  - sort-and-classify/virtual-folders
  - sort-and-classify/dynamic-folders
  - search/operators
faq:
  - q: Peut-on étiqueter des messages pendant que l'application est ouverte ?
    a: >-
      Oui. Les commandes de tags et de dossiers ne modifient que le fichier des tags d'une boîte
      mail, sous le même verrou que l'application. L'application affiche le changement la
      prochaine fois qu'elle lit la boîte mail.
  - q: --add-tag crée-t-il le tag ?
    a: >-
      Non. `--add-tag` refuse un tag qui n'existe pas avec le code de sortie 1. Créez-le d'abord
      avec `--create-tag`, qui ne change rien quand le tag existe.
  - q: Comment essayer un changement avant de le faire ?
    a: >-
      Ajoutez `--dry-run` à `--add-tag`, `--remove-tag`, `--add-to-folder` ou
      `--remove-from-folder`. La commande affiche le nombre de messages concernés et n'écrit rien.
  - q: Peut-on lancer deux fois la même commande ?
    a: >-
      Oui. Créer un tag ou un dossier qui existe ne change rien et sort avec le code 0, et ajouter
      un tag qu'un message porte déjà le laisse tel quel. Une seconde exécution indique
      `"updated": 0`.
  - q: Pourquoi --delete-tag demande-t-il --yes ?
    a: >-
      Supprimer un tag le retire de tous ses messages, et c'est irréversible. Sans `--yes`, la
      commande indique combien de messages portent le tag, ne change rien et s'arrête avec le
      code 2.
  - q: Comment étiqueter les messages qu'une autre commande a trouvés ?
    a: >-
      Passez leurs identifiants sur l'entrée standard avec `--ids -`. Les identifiants peuvent être
      séparés par des virgules, des espaces ou des retours à la ligne : la sortie de
      `jq -r '.items[].id'` fonctionne donc telle quelle.
  - q: La ligne de commande actualise-t-elle les dossiers dynamiques ?
    a: >-
      Oui. `--create-dynamic-folder` et `--set-folder-query` remplissent le dossier tout de suite,
      et `--refresh-folders` relance la requête des dossiers qui ne sont plus à jour.
  - q: Combien de messages une commande peut-elle modifier ?
    a: >-
      Une commande modifie jusqu'à 500 000 messages. Une requête qui en trouve davantage s'arrête
      avec `folder_cap` et le code de sortie 1, et rien n'est écrit.
  - q: Peut-on classer des messages dans un dossier dynamique ?
    a: >-
      Non. Un dossier dynamique suit sa requête : `--add-to-folder` et `--remove-from-folder` le
      refusent donc avec `dynamic_folder_not_editable` et le code de sortie 1. Modifiez plutôt sa
      requête avec `--set-folder-query`.
---

Les commandes de tags et de dossiers font ce que font le menu des tags et le menu des dossiers de
l'application. Elles créent, renomment et suppriment des tags et des dossiers, ajoutent des tags
aux messages et les rangent dans des dossiers par requête, par identifiant ou par dossier, et
actualisent les dossiers dynamiques. Elles fonctionnent pendant que l'application est ouverte :
chaque changement passe par la même transaction verrouillée que l'application, si bien qu'aucun
changement de l'application ou de la ligne de commande ne se perd. L'application affiche le
changement la prochaine fois qu'elle lit la boîte mail. Comme dans l'application, la boîte mail
doit être `ready`.

## Quelles sont les commandes ?

| Commande | Arguments | Ce qu'elle fait |
|---|---|---|
| `--create-tag` | `<mailbox> <name>` | Elle crée un tag. `--color` choisit sa couleur. |
| `--update-tag` | `<mailbox> <tag>` | Elle renomme un tag avec `--name` ou change sa couleur avec `--color`. |
| `--delete-tag` | `<mailbox> <tag> --yes` | Elle supprime un tag et le retire de ses messages. |
| `--add-tag` | `<mailbox> <tag>...` et une sélection | Elle ajoute un ou plusieurs tags existants aux messages sélectionnés. |
| `--remove-tag` | `<mailbox> <tag>...` et une sélection | Elle retire des tags des messages sélectionnés. |
| `--create-folder` | `<mailbox> <name>` | Elle crée un dossier statique. Avec `--query`, elle y range les messages trouvés à ce moment. |
| `--create-dynamic-folder` | `<mailbox> <name> --query QUERY` | Elle crée un dossier dynamique qui suit sa requête. |
| `--rename-folder` | `<mailbox> <folder> <new name>` | Elle renomme un dossier statique ou dynamique. |
| `--delete-folder` | `<mailbox> <folder> --yes` | Elle supprime un dossier. Ses messages restent dans la boîte mail. |
| `--add-to-folder` | `<mailbox> <folder>` et une sélection | Elle range les messages sélectionnés dans un dossier statique. |
| `--remove-from-folder` | `<mailbox> <folder>` et une sélection | Elle retire les messages sélectionnés d'un dossier statique. |
| `--set-folder-query` | `<mailbox> <folder> --query QUERY` | Elle change la requête d'un dossier dynamique et l'actualise. |
| `--refresh-folders` | `<mailbox> [<folder>...]` | Elle actualise les dossiers dynamiques nommés. Sans nom, elle actualise chaque dossier qui n'est plus à jour. |

Un tag ou un dossier se désigne par son nom, sans tenir compte des majuscules, ou par
l'identifiant qu'affiche `--tags-and-folders --json`. `--tags-and-folders` les liste avec leur
nombre de messages, comme le montre [Chercher et lire vos messages en ligne de
commande](/docs/command-line/search-and-read).

## Comment créer et modifier des tags ?

```sh
mbox-viewer --create-tag "All mail" urgent --color red
mbox-viewer --update-tag "All mail" urgent --name Urgent --color blue
mbox-viewer --delete-tag "All mail" Urgent --yes
```

```text
Created the tag "urgent".
Updated the tag "Urgent".
Deleted the tag "Urgent" (it was on 12 messages).
```

`--color` prend un nombre de 0 à 15 ou l'un des 16 noms de couleur de l'application :

| Nombres | Noms |
|---|---|
| 0 à 7 | `red`, `orange`, `amber`, `yellow`, `lime`, `green`, `emerald`, `teal` |
| 8 à 15 | `cyan`, `sky`, `blue`, `indigo`, `violet`, `purple`, `pink`, `rose` |

Sans `--color`, un nouveau tag prend la couleur suivante de cette liste. `--create-tag` avec le nom
d'un tag existant ne change rien, affiche le tag existant et s'arrête avec le code 0. Les noms
suivent les règles de l'application. Un nom vide, trop long ou qui contient des guillemets ou des
caractères de contrôle arrête la commande avec un code d'erreur `name_` et le code de sortie 2. Un
renommage vers le nom d'un autre tag l'arrête avec `tag_exists` et le code de sortie 1.

## Comment choisir les messages à modifier ?

`--add-tag`, `--remove-tag`, `--add-to-folder` et `--remove-from-folder` prennent exactement une
sélection :

| Sélection | Messages sélectionnés |
|---|---|
| `--query QUERY` | Elle sélectionne chaque message qui correspond à la requête. `tag:` et `folder:` y fonctionnent. |
| `--ids LIST` | Elle sélectionne les messages dont les identifiants sont listés. Des virgules séparent les identifiants. |
| `--ids -` | Elle lit les identifiants sur l'entrée standard. Les identifiants sont séparés par des virgules, des espaces ou des retours à la ligne. |
| `--folder FOLDER` | Elle sélectionne les messages d'un dossier statique ou dynamique, désigné par son nom ou son identifiant. |

```sh
mbox-viewer --add-tag "All mail" urgent --query 'from:boss has:attachment' --dry-run
mbox-viewer --add-tag "All mail" urgent --query 'from:boss has:attachment'
mbox-viewer --remove-tag "All mail" urgent --ids 1834217,1790544
mbox-viewer --add-tag "All mail" urgent review --folder Invoices
```

```text
42 messages match; nothing was changed (--dry-run).
Tagged 42 messages with "urgent".
Took "urgent" off 2 messages.
```

Une commande modifie jusqu'à 500 000 messages. Une requête qui en trouve davantage s'arrête avec
`folder_cap` et le code de sortie 1. Les identifiants que la boîte mail ne contient pas sont listés
sur la sortie d'erreur et ignorés. Quand aucun des identifiants n'existe, la commande s'arrête avec
le code 1 et ne change rien. Une requête qui ne trouve aucun message ne change rien et s'arrête
avec le code 0.

### Comment passer des identifiants depuis une autre commande ?

`--ids -` lit les identifiants sur l'entrée standard : le résultat d'une recherche peut donc
alimenter un tag ou un dossier.

```sh
mbox-viewer --similar "All mail" 1834217 --json | jq -r '.items[].id' \
  | mbox-viewer --add-to-folder "All mail" Related --ids -
```

L'entrée peut contenir jusqu'à 16 Mio d'identifiants. Une entrée vide ou un mot qui n'est pas un
identifiant arrête la commande avec le code de sortie 2 avant toute écriture.

### Qu'affiche --dry-run ?

`--dry-run` résout la sélection, compte les messages et n'écrit rien. Avec `--json`, la commande
écrit `{ "matched": 42, "unknown_ids": [], "dry_run": true }`. Sans `--dry-run`, le JSON est
`{ "updated": 42, "unknown_ids": [], "matched": 42 }`. `matched` compte les messages sélectionnés
et `updated` ceux qui ont réellement changé. Un message qui porte déjà le tag, ou qui se trouve
déjà dans le dossier, n'est pas compté dans `updated` : une seconde exécution indique donc
`"updated": 0` et n'écrit rien.

## Comment créer et remplir des dossiers ?

```sh
mbox-viewer --create-folder "All mail" Keep --query 'from:alice'
mbox-viewer --add-to-folder "All mail" Keep --ids 1834217
mbox-viewer --remove-from-folder "All mail" Keep --folder Atlas
mbox-viewer --rename-folder "All mail" Keep Kept
mbox-viewer --delete-folder "All mail" Kept --yes
```

```text
Created the folder "Keep" and filed 2 messages in it.
Filed 1 message in "Keep".
Took 1 message out of "Keep".
Renamed the folder "Keep" to "Kept".
```

`--create-folder` avec `--query` enregistre la requête avec le dossier et y range une fois les
messages trouvés à ce moment. Les messages suivants ne s'y ajoutent pas d'eux-mêmes : utilisez un
dossier dynamique pour cela. Quand un dossier statique de ce nom existe, la commande ne change rien
et indique `"created": false`. Utilisez `--add-to-folder --query` pour y ranger les nouveaux
messages trouvés. `--delete-folder` sans `--yes` indique combien de messages le dossier contient,
ne change rien et s'arrête avec le code 2. Les messages eux-mêmes restent toujours dans la boîte
mail.

## Comment travailler avec les dossiers dynamiques ?

Un [dossier dynamique](/docs/sort-and-classify/dynamic-folders) est une recherche enregistrée dont
les messages suivent la requête.

```sh
mbox-viewer --create-dynamic-folder "All mail" Invoices --query 'subject:invoice has:attachment'
mbox-viewer --set-folder-query "All mail" Invoices --query 'subject:invoice -tag:paid'
mbox-viewer --refresh-folders "All mail"
mbox-viewer --refresh-folders "All mail" Invoices
```

```text
Created the dynamic folder "Invoices" (48 messages).
Changed the query of the dynamic folder "Invoices" (9 messages).
Every dynamic folder is up to date; nothing was changed.
```

- `--create-dynamic-folder` et `--set-folder-query` lancent la requête tout de suite et
  enregistrent les messages. Une requête qui nomme le dossier lui-même, ou qui forme une boucle de
  dossiers, s'arrête avec le code de sortie 2.
- Un dossier dynamique n'est plus à jour quand la boîte mail est indexée de nouveau, ou quand un
  tag ou un dossier que nomme sa requête change. Sans nom de dossier, `--refresh-folders` met
  ces dossiers à jour. Avec des noms, la commande actualise les dossiers nommés même s'ils sont à jour.
  Elle affiche les dossiers actualisés dans un tableau `KIND NAME COUNT DETAIL`.
- Quand une actualisation échoue, par exemple sur une requête qui donne plus de 500 000
  résultats, le dossier garde ses messages précédents. L'élément JSON porte un `refresh_error`, la sortie
  d'erreur reçoit un avertissement et le code de sortie reste 0.
- `--create-dynamic-folder` avec le nom et la requête d'un dossier dynamique existant ne change
  rien. Une autre requête, ou le nom d'un dossier statique, arrête la commande avec
  `folder_exists` et le code de sortie 1.

L'application actualise d'elle-même les dossiers dynamiques quand vous sélectionnez une boîte mail.
La ligne de commande ne les actualise que lorsque vous lancez l'une de ces commandes, et le serveur
MCP ne le fait jamais.

## Quel JSON les commandes écrivent-elles ?

| Commande | `--json` |
|---|---|
| `--create-tag` | `{ "tag": { "id", "name", "color" }, "created" }` |
| `--update-tag` | `{ "tag" }` |
| `--delete-tag` | `{ "tag", "deleted": true }` |
| `--add-tag`, `--remove-tag`, `--add-to-folder`, `--remove-from-folder` | `{ "updated", "unknown_ids", "matched" }`, ou `{ "matched", "unknown_ids", "dry_run": true }` avec `--dry-run` |
| `--create-folder` | `{ "folder", "created" }`, plus `"added"` avec `--query` |
| `--create-dynamic-folder`, `--set-folder-query`, `--rename-folder` | `{ "folder" }` |
| `--delete-folder` | `{ "folder", "deleted": true }` |
| `--refresh-folders` | `{ "folders": [ ... ] }` |

Les objets tag et dossier sont les éléments de l'outil MCP `list_tags_and_folders`, que décrit la
[référence des outils](/docs/mcp/tools). Un tag ou un dossier supprimé est affiché tel qu'il était
avant la suppression.

## Que peut-il mal se passer ?

| Texte après `mbox-viewer:` | Code de sortie |
|---|---|
| `tag_not_found: Tag not found: <name>` | 1 |
| `folder_cap: ...` quand une sélection ou un dossier dynamique contient plus de 500 000 messages | 1 |
| `dynamic_folder_not_editable: ...` quand une commande essaie de ranger des messages dans un dossier dynamique | 1 |
| `the tags and folders of mailbox "<name>" cannot be read.` | 1 |
| `the mailbox "<name>" was removed from Mbox Viewer while the command ran, so nothing was changed.` | 1 |
| `--delete-tag would remove the tag "urgent" from 1,204 messages. Run the command again with --yes to confirm.` | 2 |
| Un code `name_`, `invalid_color` ou un code `dynamic_folder_query_` | 2 |

La ligne de commande ne répare ni ne remplace jamais un fichier de tags qu'elle ne sait pas lire.
Ouvrez la boîte mail dans l'application pour réparer le fichier, puis relancez la commande.
