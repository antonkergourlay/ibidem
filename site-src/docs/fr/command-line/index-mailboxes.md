---
title: Indexer des boîtes mail en ligne de commande
description: Ajoutez des fichiers mail, des dossiers et des archives Google Takeout à Mbox Viewer depuis un terminal, tenez-les à jour et planifiez une mise à jour nocturne.
section: command-line
order: 3
updated: 2026-12-06
published: 2026-12-06
related:
  - command-line/overview
  - command-line/extract-from-an-archive
  - command-line/settings-and-ai-model
  - command-line/reference
  - getting-started/open-your-first-mbox
  - getting-started/export-from-gmail
  - troubleshooting/indexing
faq:
  - q: Peut-on indexer une boîte mail pendant que l'application est ouverte ?
    a: >-
      Non. `--index`, `--update`, `--reindex`, `--remove` et `--embed` modifient la liste des boîtes
      mail et les index : elles s'arrêtent donc avec le code de sortie 5 tant que l'application
      tourne. Quittez l'application, ou ajoutez `--wait 2h` pour démarrer dès qu'elle se ferme.
  - q: --index copie-t-il ou modifie-t-il mes fichiers de messagerie ?
    a: >-
      Non. La commande lit vos fichiers et écrit l'index dans le dossier de données de
      l'application. Une archive zip ou un fichier `.gz` est extrait dans ce dossier de données, et
      le fichier d'origine reste tel quel.
  - q: Comment indexer un export Google Takeout découpé en plusieurs fichiers zip ?
    a: >-
      Donnez toutes les parties dans la même commande, comme le fait
      `mbox-viewer --index takeout-001.zip takeout-002.zip`. Les parties d'une même boîte mail sont
      réunies, et chaque boîte mail de l'archive n'apparaît qu'une fois.
  - q: Quelle différence entre --update et --reindex ?
    a: >-
      `--update` indexe de nouveau seulement les boîtes mail dont le fichier a changé et signale les
      autres comme `unchanged`. `--reindex` reconstruit l'index des boîtes mail que vous nommez,
      même si rien n'a changé.
  - q: --remove supprime-t-il mes messages ?
    a: >-
      Non. La commande retire la boîte mail de la liste et supprime son index, et le fichier de
      messagerie reste où il est. Les tags et les dossiers sont mis de côté et reviennent quand
      vous rouvrez le même fichier.
  - q: Que se passe-t-il si j'appuie sur Ctrl-C pendant l'indexation ?
    a: >-
      La commande annule l'indexation et s'arrête avec le code 130. Une boîte mail qui avait un
      index le garde, et une nouvelle boîte mail est marquée comme annulée jusqu'à ce que
      `--reindex` l'indexe de nouveau.
  - q: Pourquoi la commande s'arrête-t-elle avec le code 6 ?
    a: >-
      Une tâche a tourné et a échoué pour au moins un chemin ou une boîte mail. Un chemin qui
      n'existe pas et une boîte mail qui n'a pas pu être préparée à la recherche IA comptent aussi.
      Le résultat est quand même écrit, et la sortie d'erreur contient une ligne par échec avec son code et son
      message.
  - q: Faut-il lancer --embed après --index ?
    a: >-
      Non. Quand le modèle de recherche IA est installé, `--index`, `--update` et `--reindex`
      préparent d'eux-mêmes les boîtes mail pour la recherche IA, sauf si vous ajoutez
      `--no-embed`. `--embed` prépare les boîtes mail qui ont été sautées.
  - q: Comment lancer une mise à jour chaque nuit ?
    a: >-
      Utilisez cron, launchd ou le Planificateur de tâches de Windows pour lancer
      `mbox-viewer --update --progress none --wait 6h --json`. Les exemples de cette page gardent
      le résultat dans un fichier.
---

Les commandes de boîtes mail font ce que font les boutons **Ouvrir** et le menu des boîtes mail de
l'application. Elles ajoutent des fichiers de messagerie, des dossiers et des archives zip à la
liste des boîtes mail, les indexent, vérifient s'ils ont changé, reconstruisent un index, retirent
une boîte mail de la liste et préparent les boîtes mail pour la recherche IA. Comme elles modifient
la liste des boîtes mail et les index, elles ont besoin que l'application soit fermée. Tant que
l'application tourne, elles s'arrêtent avec le code de sortie 5 et ne changent rien, sauf si
`--wait` leur permet de l'attendre. [Utiliser Mbox Viewer depuis un
terminal](/docs/command-line/overview) explique `--wait`, l'affichage de la progression et les
codes de sortie.

| Commande | Arguments | Ce qu'elle fait |
|---|---|---|
| `--list-archive` | `<zip>` | Elle liste les boîtes mail d'une archive zip. Elle fonctionne à tout moment. |
| `--index` | `<path>...` | Elle ajoute des fichiers, des dossiers et des archives zip à la liste des boîtes mail et les indexe. |
| `--update` | `[<mailbox>...]` | Elle indexe de nouveau les boîtes mail dont la source a changé. Sans boîte mail, elle vérifie toutes les boîtes mail. |
| `--reindex` | `<mailbox>...` | Elle reconstruit l'index des boîtes mail, même si rien n'a changé. |
| `--remove` | `<mailbox>... --yes` | Elle retire des boîtes mail de la liste et supprime leur index. Les fichiers de messagerie sont conservés. |
| `--embed` | `[<mailbox>...]` | Elle prépare des boîtes mail pour la recherche IA. Sans boîte mail, chaque boîte mail prête qui en a besoin est préparée. |

## Comment ajouter une boîte mail ?

```sh
mbox-viewer --index ~/Mail/Archive.mbox
```

```text
ACTION   NAME     STATUS  MESSAGES  ERRORS  PATH
indexed  Archive  ready     48,213       0  /Users/alex/Mail/Archive.mbox
Indexed 1 mailbox (48,213 messages).
```

`--index` accepte plusieurs chemins à la fois et les regroupe comme le fait l'application :

- Un fichier dont le nom se termine par `.mbox`, `.mbx`, `.mbox.gz` ou `.mbx.gz` devient une boîte
  mail.
- Un dossier devient une boîte mail. C'est le cas d'un Maildir et d'un dossier de fichiers `.eml`
  ou `.emlx`.
- Deux fichiers `.eml` ou `.emlx` ou plus, donnés dans la même commande, deviennent une seule
  boîte mail.
- Tous les chemins `.zip` de la commande sont ouverts ensemble. Chaque boîte mail qu'ils
  contiennent devient une boîte mail à part, et les parties d'un export Google Takeout découpé
  sont réunies.
- `--entry` ouvre une seule entrée d'une archive zip. L'option demande exactement un chemin
  `.zip`.

Un chemin déjà présent dans la liste et inchangé est signalé `unchanged`, et la commande s'arrête
avec le code 0. Un fichier qui a changé est indexé de nouveau. Un chemin impossible à ouvrir
n'arrête pas les autres. Il reçoit une ligne `failed`, et la commande s'arrête avec le code 6 une
fois tous les autres chemins traités. Un chemin qui n'existe pas reçoit une ligne `missing` avec le
code d'erreur `missing`. Quand aucun des chemins n'existe, la commande s'arrête avec le code 6 sans
toucher au dossier de données.

## Comment indexer une archive Google Takeout ?

Google Takeout exporte Gmail sous forme d'un ou de plusieurs fichiers zip. Listez d'abord le
contenu d'une archive :

```sh
mbox-viewer --list-archive ~/Downloads/takeout-20241201T101500Z-001.zip
```

```text
ENTRY                                                KIND  SIZE
Takeout/Mail/All mail Including Spam and Trash.mbox  mbox  2.1 GB
Takeout/Mail/Important.mbox                          mbox  80.3 MB
```

`--list-archive` lit seulement le zip. La commande n'a besoin d'aucun dossier de données et
fonctionne pendant que l'application est ouverte. Avec `--json`, elle écrit
`{ "entries": [ { "name", "kind", "size" } ] }`. Indexez ensuite toutes les parties dans une seule
commande :

```sh
mbox-viewer --index ~/Downloads/takeout-20241201T101500Z-001.zip ~/Downloads/takeout-20241201T101500Z-002.zip
mbox-viewer --index ~/Downloads/takeout-20241201T101500Z-001.zip --entry "Takeout/Mail/Important.mbox"
```

La première commande ajoute toutes les boîtes mail de l'archive. La seconde n'ajoute qu'une
entrée. Une fois un zip indexé, son chemin désigne aussi sa boîte mail dans les autres commandes,
à condition que l'archive ne contienne qu'une boîte mail. [Exporter vos e-mails Gmail avec Google
Takeout](/docs/getting-started/export-from-gmail) explique comment obtenir l'archive.

## Comment lire le résultat ?

Chaque commande de boîtes mail affiche une ligne de tableau par cible, puis une phrase qui résume
le résultat. Avec `--json`, elle écrit un élément par cible :

```json
{
  "results": [
    {
      "input": "/Users/alex/Mail/Archive.mbox",
      "action": "indexed",
      "messages": 48213,
      "errors": 0,
      "mailbox": { "id": "3f9a1c0d5b7e2a64", "name": "Archive", "status": "ready", "message_count": 48213 }
    }
  ]
}
```

`mailbox` est le même objet que dans `--list-mailboxes`, raccourci ici, ou `null` quand aucune
boîte mail n'a été créée. Une cible en échec porte `error` avec un `code`, un `message` et ses
`params`, et une boîte mail qui a fini en erreur porte son `status_reason`. Quand `--index`,
`--update` ou `--reindex` prépare une boîte mail pour la recherche IA, son élément porte aussi
`ai_search`. Un exemple est `{ "state": "ready" }`. L'état vaut `queued`, `running`, `ready`,
`partial`, `cancelled` ou `failed`, et un état en échec ajoute `error` avec un `code` et un
`message`.

| Action | Signification |
|---|---|
| `indexed` | La boîte mail est nouvelle et son index a été construit. |
| `reindexed` | L'index a été reconstruit. |
| `unchanged` | Rien n'avait besoin de changer. |
| `prepared` | La boîte mail a été préparée pour la recherche IA (`--embed`). |
| `removed` | La boîte mail a été retirée de la liste (`--remove`). |
| `failed` | Le chemin n'a pas pu être ouvert, ou la tâche a fini en erreur. |
| `missing` | Le chemin n'existe pas, ou le fichier ou le dossier source n'est plus à son emplacement. |
| `cancelled` | Un signal a annulé la tâche. |

`failed`, `missing` et `cancelled` font sortir la commande avec le code 6, et la sortie d'erreur
reçoit une ligne par cible de la forme `<input>: <code>: <message>`. Une préparation à la
recherche IA en échec donne aussi le code 6. La ligne garde son action, comme `indexed`, car l'index
lui-même est correct. La sortie d'erreur dit alors `preparing "<name>" for AI search failed:
<code>: <message>`, et `--embed` prépare la boîte mail plus tard.

## Comment tenir les boîtes mail à jour ?

```sh
mbox-viewer --update
mbox-viewer --update "All mail" invoices
mbox-viewer --reindex "All mail"
```

`--update` compare chaque boîte mail à sa source et indexe de nouveau celles qui ont changé. Un
dossier est parcouru pour trouver les fichiers ajoutés et supprimés. Sans argument, la commande
vérifie toutes les boîtes mail de la liste, et chaque ligne indique `unchanged`, `reindexed`,
`missing` ou `failed`. Une boîte mail `stale`, `error` ou annulée est indexée de nouveau quand sa
source est revenue.

`--reindex` reconstruit l'index des boîtes mail que vous nommez, même si la source n'a pas changé.
La boîte mail garde son identifiant, ses tags et ses dossiers. Sur Windows, un index reconstruit ne
peut pas remplacer le précédent tant qu'un autre programme, comme un agent IA connecté par MCP,
garde ses fichiers ouverts. La ligne indique alors `unchanged`, et la sortie d'erreur dit `the
rebuilt index of "<name>" could not replace the previous one because another program uses its
files; run --reindex again later`.

## Comment retirer une boîte mail ?

```sh
mbox-viewer --remove "Old archive" --yes
```

`--remove` retire la boîte mail de la liste et supprime son index. Votre fichier de messagerie
reste où il est. Les tags et les dossiers de la boîte mail sont mis de côté et reviennent quand
vous rouvrez le même fichier. Sans `--yes`, la commande ne change rien, s'arrête avec le code 2 et
dit ce qu'elle ferait :

```text
mbox-viewer: --remove would remove the mailbox "Old archive" (9,120 messages) from the mailbox list, with the index. Its tags and folders are set aside and come back when the same file is opened again. Run the command again with --yes to confirm.
```

Quand la boîte mail est partagée avec les agents IA, le texte ajoute cette phrase avant la
dernière : `It is no longer shared with AI assistants: run --share again after opening it.` Ce
refus arrive avant que la commande prenne le dossier de données, si bien qu'il répond même quand
l'application est ouverte.

## Comment préparer les boîtes mail pour la recherche IA ?

Quand le [modèle de recherche IA](/docs/search/ai-search) est installé, `--index`, `--update` et
`--reindex` préparent chaque boîte mail nouvelle ou reconstruite pour la recherche IA avant de
s'arrêter. `--no-embed` saute cette étape, ce qui fait finir plus tôt une grosse indexation.
`--embed` prépare les boîtes mail plus tard :

```sh
mbox-viewer --index ~/Mail/Archive.mbox --no-embed
mbox-viewer --embed "Archive"
mbox-viewer --embed
```

Sans argument, `--embed` prépare chaque boîte mail prête qui en a encore besoin. Une boîte mail
dont les données de recherche IA sont complètes est signalée `unchanged`, et une boîte mail
préparée est signalée `prepared`. Sans le modèle, la commande s'arrête avec `model_not_installed`
et le code de sortie 1. [Gérer les réglages et le modèle IA depuis un
terminal](/docs/command-line/settings-and-ai-model) explique comment l'installer.

## Que se passe-t-il quand j'appuie sur Ctrl-C ?

Le premier Ctrl-C annule les tâches en cours, et les chemins ou les boîtes mail que la commande
n'avait pas encore lancés sont annulés aussi. La commande attend l'arrêt des tâches, libère le
dossier de données et s'arrête avec le code 130. La sortie standard reste vide, et la sortie d'erreur dit ce
qui a été annulé :

```text
mbox-viewer: cancelling, press Ctrl-C again to stop at once
mbox-viewer: interrupted: indexing of "Takeout" was cancelled. Its previous index is kept.
```

Une boîte mail qui avait un index le garde. Une boîte mail indexée pour la première fois est
marquée comme annulée, et le message dit `It is marked cancelled: run --reindex to index it
again.` Un second Ctrl-C termine la commande tout de suite. La prochaine commande de boîtes mail,
ou le prochain démarrage de l'application, supprime les fichiers inachevés. SIGTERM et SIGHUP font
le même nettoyage et s'arrêtent avec les codes 143 et 129.

## Comment planifier une mise à jour nocturne ?

Une tâche planifiée ne doit pas afficher de progression, doit garder le résultat JSON et doit
attendre l'application si celle-ci est encore ouverte. Cette ligne de commande fait les trois :

```sh
mbox-viewer --update --progress none --wait 6h --json
```

`--wait 6h` permet à la tâche de démarrer dès que vous quittez l'application. Si l'application est
encore ouverte au bout de six heures, la tâche s'arrête avec le code 5 et ne change rien. Lisez le
code de sortie dans le journal du planificateur pour distinguer une mise à jour qui a échoué d'un
dossier de données occupé. La tâche ne lit la liste des boîtes mail qu'une fois l'application
quittée. Une boîte mail que vous avez ajoutée ou retirée dans l'application pendant l'attente est
donc vérifiée ou laissée de côté comme il se doit. Une boîte mail nommée sur la ligne de commande
et retirée entre-temps arrête la tâche avec `mailbox not found` et le code de sortie 1.

### Avec cron sur Linux

Lancez `crontab -e` et ajoutez cette ligne, qui lance la mise à jour chaque nuit à 2 h :

```sh
0 2 * * * /usr/bin/mbox-viewer --update --progress none --wait 6h --json > "$HOME/mbox-update.json" 2>> "$HOME/mbox-update.log"
```

Avec l'AppImage, écrivez le chemin du fichier `.AppImage` à la place de `/usr/bin/mbox-viewer`.

### Avec launchd sur macOS

Enregistrez ce fichier sous `~/Library/LaunchAgents/com.example.mbox-viewer-update.plist` :

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.example.mbox-viewer-update</string>
  <key>ProgramArguments</key>
  <array>
    <string>/bin/sh</string>
    <string>-c</string>
    <string>"/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer" --update --progress none --wait 6h --json &gt; "$HOME/mbox-update.json" 2&gt;&gt; "$HOME/mbox-update.log"</string>
  </array>
  <key>StartCalendarInterval</key>
  <dict>
    <key>Hour</key>
    <integer>2</integer>
    <key>Minute</key>
    <integer>0</integer>
  </dict>
</dict>
</plist>
```

Chargez-le ensuite une fois :

```sh
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/com.example.mbox-viewer-update.plist
```

launchd lance la tâche à 2 h, ou au réveil suivant si le Mac était en veille.
`launchctl bootout gui/$(id -u)/com.example.mbox-viewer-update` l'arrête.

### Avec le Planificateur de tâches sur Windows

L'exécutable est un programme fenêtré, et un fichier batch l'attend. Enregistrez ces deux lignes
sous `%USERPROFILE%\mbox-update.bat` :

```bat
@echo off
"%LOCALAPPDATA%\Mbox Viewer\mbox-viewer.exe" --update --progress none --wait 6h --json > "%USERPROFILE%\mbox-update.json" 2>> "%USERPROFILE%\mbox-update.log"
```

Créez ensuite la tâche depuis `cmd.exe` :

```bat
schtasks /Create /TN "Mbox Viewer update" /SC DAILY /ST 02:00 /TR "\"%USERPROFILE%\mbox-update.bat\""
```

La tâche tourne sous votre compte pendant que votre session est ouverte, ce dont la commande a
besoin pour trouver votre dossier de données. La colonne **Résultat de la dernière exécution** du
Planificateur de tâches affiche le code de sortie, par exemple `0x5` quand l'application est
restée ouverte.
