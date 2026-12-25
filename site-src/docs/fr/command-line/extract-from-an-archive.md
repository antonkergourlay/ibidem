---
title: Extraire les messages qui correspondent à une recherche
description: Exportez les résultats d'une requête depuis un fichier mbox ou une archive Takeout. L'archive n'entre pas dans l'application, qui peut rester ouverte.
section: command-line
order: 4
updated: 2026-12-06
published: 2026-12-06
related:
  - command-line/overview
  - command-line/index-mailboxes
  - command-line/search-and-read
  - command-line/reference
  - sort-and-classify/export-messages
  - getting-started/export-from-gmail
  - search/operators
faq:
  - q: Quelle différence entre --extract et --export ?
    a: >-
      `--export` écrit des messages d'une boîte mail déjà présente dans la liste des boîtes mail.
      `--extract` prend des fichiers de messagerie ou des archives zip, indexe une copie privée,
      exporte les messages trouvés et supprime la copie : la liste des boîtes mail ne voit jamais
      ces fichiers.
  - q: Peut-on lancer --extract pendant que l'application est ouverte ?
    a: >-
      Oui. La commande travaille dans son propre dossier temporaire et n'écrit jamais dans le
      dossier de données de l'application. Elle tourne donc que l'application soit ouverte ou
      fermée.
  - q: --extract laisse-t-il quelque chose derrière lui ?
    a: >-
      Non. La commande supprime son dossier de travail à la fin, y compris après une erreur ou un
      Ctrl-C. Seuls les fichiers d'export restent, dans le dossier que nomme `--out`.
  - q: Quels messages --extract exporte-t-il sans requête ?
    a: >-
      Il exporte tous les messages. Sans `--query`, chaque boîte mail des chemins est exportée en
      entier, dans la limite de 10 000 messages et de 2 Gio par fichier.
  - q: Combien de messages un export peut-il contenir ?
    a: >-
      Un fichier contient au plus 10 000 messages et 2 Gio de messages. Une sélection plus grosse
      est refusée avant l'écriture du moindre fichier : resserrez la requête avec `after:` et
      `before:` et lancez la commande une fois par période.
  - q: Pourquoi l'archive n'est-elle pas indexée de nouveau quand j'en extrais des messages ?
    a: >-
      Elle est déjà dans la liste des boîtes mail. Quand chaque chemin désigne une boîte mail
      prête, `--extract` exporte depuis l'index existant et n'indexe rien. Son JSON indique alors
      `"indexed": false`.
  - q: Que faire quand le disque est plein ?
    a: >-
      Ajoutez `--work-dir` avec un dossier sur un disque plus grand. La copie privée et son index y
      sont écrits à la place du dossier temporaire du système. Ils sont supprimés à la fin.
  - q: Peut-on nommer le fichier d'export ?
    a: >-
      Oui. `--file-name` nomme le fichier quand les chemins ne contiennent qu'une boîte mail. Avec
      plusieurs boîtes mail, chaque fichier porte le nom de sa boîte mail et `--file-name` est
      refusé.
  - q: --extract sait-il chercher par le sens ?
    a: >-
      Non. La copie privée n'a pas de données de recherche IA : la requête est donc comparée par
      mots-clés. Indexez l'archive avec `--index` pour y utiliser la recherche IA.
---

`--extract` exporte les messages qui répondent à une requête directement depuis des fichiers de
messagerie ou des archives zip. La commande ne les ajoute pas à la liste des boîtes mail. C'est la
commande à utiliser quand vous avez besoin de quelques centaines de messages d'un gros export
Google Takeout et que vous ne voulez pas garder l'archive dans Mbox Viewer. `--export` fait la
même chose pour une boîte mail déjà présente dans la liste. Les deux commandes fonctionnent
pendant que l'application est ouverte.

## Comment extraire des messages d'une archive ?

```sh
mbox-viewer --extract takeout-001.zip takeout-002.zip --query 'from:bank after:2024/01/01' \
  --out ~/Exports --format eml_zip
```

```text
Exported 482 messages to /Users/alex/Exports/takeout-001_ All mail Including Spam and Trash export.zip (31.4 MB).
```

La commande prend un ou plusieurs chemins, puis ces options :

| Option | Valeurs | Effet |
|---|---|---|
| `--out FOLDER` | Un dossier existant | Il reçoit les fichiers d'export. L'option est obligatoire. |
| `--query QUERY` | Une requête | Elle choisit les messages à exporter. Par défaut, tous les messages sont choisis. |
| `--format FORMAT` | `mbox` ou `eml_zip` | Elle écrit un fichier `.mbox` ou un zip de fichiers `.eml` par boîte mail. La valeur par défaut est `mbox`. |
| `--file-name NAME` | Un simple nom de fichier | Elle nomme le fichier quand les chemins contiennent une seule boîte mail. |
| `--overwrite` | (aucune) | Elle remplace un fichier du même nom. Sans elle, un fichier existant arrête la commande avec le code de sortie 4 avant l'écriture du moindre fichier. |
| `--entry NAME` | Une entrée listée par `--list-archive` | Elle ouvre une seule entrée de l'archive. Elle demande exactement un chemin `.zip`. |
| `--work-dir FOLDER` | Un dossier existant | Il contient la copie privée à la place du dossier temporaire du système. |
| `--progress FORMAT` | `text`, `json` ou `none` | Elle choisit la façon d'écrire la progression sur la sortie d'erreur. |
| `--json` | (aucune) | Elle écrit le résultat en JSON. |

Les chemins suivent les règles de [`--index`](/docs/command-line/index-mailboxes). Tous les zip de
la commande sont ouverts ensemble : les parties d'un export Takeout découpé sont donc réunies. Deux
fichiers `.eml` ou `.emlx` ou plus deviennent une seule boîte mail, et un dossier ou un fichier
mbox devient une boîte mail. La requête utilise le langage du champ de recherche de l'application, et la
comparaison se fait par mots-clés.

## Que devient l'archive pendant une extraction ?

`--extract` travaille dans une copie privée que la liste des boîtes mail ne voit jamais :

1. La commande crée un dossier nommé `mbox-viewer-extract-` suivi de lettres aléatoires, dans le
   dossier temporaire du système ou dans le dossier que nomme `--work-dir`. Sur macOS et Linux,
   seul votre compte peut l'ouvrir.
2. Elle indexe les chemins dans ce dossier, comme le ferait `--index`, et affiche la progression
   sur la sortie d'erreur.
3. Elle exporte les messages trouvés de chaque boîte mail dans le dossier `--out`.
4. Elle supprime le dossier de travail, puis écrit le résultat.

Le dossier de données de l'application n'est jamais modifié : l'application peut donc rester
ouverte, et l'archive n'apparaît pas dans sa barre latérale. Le dossier de travail est aussi
supprimé après une erreur ou un Ctrl-C. Ses fichiers sont supprimés pendant que la commande tient
encore le dossier, si bien qu'un plantage pendant cette étape laisse un dossier que le prochain
`--extract` supprime. Un plantage au tout dernier moment peut laisser un dossier
`mbox-viewer-extract-` vide qui reste, et vous pouvez le supprimer à la main. Un `--work-dir`
situé dans le dossier de données ou dans le dossier des journaux de l'application est refusé avec
le code de sortie 2.

Quand chaque chemin désigne une boîte mail déjà présente dans la liste et `ready`, la commande se
passe de la copie privée. Elle exporte depuis l'index existant et n'indexe rien. Un chemin désigne
une boîte mail de la liste quand cette boîte mail a été ouverte depuis lui. Un zip ne compte que si
chaque boîte mail qu'il contient est dans la liste et que toutes les parties d'un export découpé
sont données. L'identifiant ou le nom d'une boîte mail fonctionne aussi.
`mbox-viewer --extract "All mail" --query 'from:bank' --out ~/Exports` en est un exemple.

## Qu'affiche --extract ?

Chaque fichier d'export reçoit une ligne de texte, comme le montre l'exemple plus haut. Le fichier
porte le nom de sa boîte mail suivi de ` export.mbox` ou de ` export.zip`. Quand une archive zip
contient plusieurs boîtes mail, chacune est nommée d'après l'archive et l'entrée. Les caractères
qu'un nom de fichier ne peut pas contenir sont remplacés par `_`. Avec `--json`, la commande
écrit :

```json
{
  "indexed": true,
  "sources": [
    { "id": "513b8cacaa6e27a0", "name": "takeout-001: All mail Including Spam and Trash", "kind": "archive_zip", "status": "ready", "message_count": 182044 }
  ],
  "exports": [
    { "path": "/Users/alex/Exports/takeout-001_ All mail Including Spam and Trash export.mbox", "file_name": "takeout-001_ All mail Including Spam and Trash export.mbox", "format": "mbox", "messages": 482, "size": 32917504 }
  ]
}
```

`indexed` vaut `false` quand la commande a exporté depuis la liste des boîtes mail. `sources`
contient un objet par boîte mail. C'est le même objet que dans `--list-mailboxes`, et l'exemple le
raccourcit. `exports` contient un résultat de `--export` par fichier écrit. Une boîte mail où
rien ne correspond est laissée de côté. Quand les chemins contiennent plusieurs boîtes mail, une
remarque sur la sortie d'erreur la nomme.

## Quelles limites et quelles erreurs s'appliquent ?

La commande vérifie chaque export avant d'écrire le premier fichier. Un refus de ce tableau avec le
code de sortie 1, 2 ou 4 ne laisse donc aucun fichier d'export, même quand les chemins contiennent
plusieurs boîtes mail.

| Situation | Ce qui se passe | Code de sortie |
|---|---|---|
| Plus de 10 000 messages correspondent dans une boîte mail | La commande écrit `export_too_many: Too many messages to export (max 10 000) in "<name>"` et vous demande de resserrer la requête. Rien n'est écrit. | 1 |
| Les messages trouvés d'une boîte mail dépassent 2 Gio | La commande écrit `export_too_large: The messages to export exceed 2 GiB in "<name>"` et vous demande de resserrer la requête. Rien n'est écrit. | 1 |
| Aucun message ne correspond dans aucune boîte mail | `no message matches the query, so nothing was exported` | 1 |
| Un fichier d'export remplacerait le fichier de messagerie d'une boîte mail de la liste | La commande le refuse même avec `--overwrite`. Rien n'est écrit. | 1 |
| `--file-name` avec plusieurs boîtes mail | La commande nomme les boîtes mail et vous demande de retirer l'option. | 2 |
| Un fichier d'export existe déjà et `--overwrite` manque | `<file> already exists, so nothing was exported`, suivi des options qui l'évitent | 4 |
| Deux boîtes mail recevraient le même nom de fichier | La commande nomme les deux boîtes mail et vous demande de les extraire en deux fois. Des noms qui ne diffèrent que par les majuscules comptent comme identiques. | 4 |
| Un chemin ne peut pas être ouvert ou indexé | Les autres chemins sont quand même exportés, le résultat JSON est écrit et la sortie d'erreur contient une ligne par échec. | 6 |
| Un export échoue pendant son écriture, après l'écriture d'un autre fichier | Les autres boîtes mail sont quand même exportées et le résultat JSON liste les fichiers écrits. La sortie d'erreur contient une ligne par boîte mail en échec, et une dernière ligne qui commence par `already written:` liste les fichiers. | 6 |
| Le disque du dossier de travail est plein | La sortie d'erreur se termine par `use --work-dir to extract on another disk`. | 6 |
| Ctrl-C | Le dossier de travail est supprimé, et la sortie d'erreur liste les fichiers déjà écrits. | 130 |

`--out` doit être un dossier existant, hors du dossier de données et du dossier des journaux de
l'application. Même avec
`--overwrite`, la commande refuse d'écrire par-dessus le fichier de messagerie d'une boîte mail de
la liste. La copie privée a besoin d'espace libre pour les messages extraits et leur index.
Dirigez `--work-dir` vers un disque plus grand quand le disque système manque de place.

## Comment exporter depuis une boîte mail de la liste ?

`--export` écrit des messages d'une boîte mail déjà indexée. La commande prend exactement une
sélection :

| Sélection | Ce qu'elle exporte |
|---|---|
| `--query QUERY` | Elle exporte chaque message qui correspond à la requête. Une requête vide sélectionne tous les messages. |
| `--ids LIST` | Elle exporte les messages dont les identifiants sont listés. Des virgules séparent les identifiants. |
| `--ids -` | Elle lit les identifiants sur l'entrée standard. Les identifiants sont séparés par des virgules, des espaces ou des retours à la ligne. |
| `--folder FOLDER` | Elle exporte tous les messages d'un dossier statique ou dynamique, désigné par son nom ou son identifiant. |

```sh
mbox-viewer --export "All mail" --query 'label:Projects/Atlas' --format mbox --out ~/Exports
mbox-viewer --export "All mail" --ids 1834217,1790544 --format eml_zip --out ~/Exports
mbox-viewer --export "All mail" --folder Invoices --out ~/Exports
mbox-viewer --search "All mail" 'from:olivia' --json | jq -r '.items[].id' \
  | mbox-viewer --export "All mail" --ids - --out ~/Exports --file-name olivia
```

La commande affiche `Exported <count> messages to <path> (<size>).`, ou le résultat de l'outil MCP
`export_messages` avec `--json`. `--format`, `--file-name` et `--overwrite` fonctionnent comme pour
`--extract`, et le nom de fichier par défaut est `<mailbox name> export`.

- Le format `mbox` écrit un fichier `.mbox` qui contient les octets d'origine de chaque message.
  Une ligne `From ` précède chacun d'eux (la variante mboxrd). Le format `eml_zip` écrit un fichier zip qui
  contient un fichier `.eml` par message.
- Un export contient au plus 10 000 messages et 2 Gio de messages. Une sélection plus grosse
  arrête `--export` avec `export_too_many` ou `export_too_large` et le code de sortie 1, et aucun
  fichier n'est écrit.
- Un dossier dynamique exporte les messages de sa dernière actualisation. Lancez d'abord
  `--refresh-folders` si sa requête doit être exécutée de nouveau.
- La commande s'arrête avec le code de sortie 1 quand aucun des identifiants donnés n'existe. Les
  identifiants inconnus mêlés à des identifiants connus sont listés sur la sortie d'erreur.
- Le fichier n'apparaît sous son nom définitif qu'une fois complet, et la boîte mail source, ses
  tags et ses dossiers ne changent jamais.

[Exporter des messages](/docs/sort-and-classify/export-messages) décrit le même export depuis la
fenêtre, et la [référence des opérateurs](/docs/search/operators) donne la syntaxe des requêtes.
