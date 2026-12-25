---
title: Utiliser Mbox Viewer depuis un terminal
description: Lancez Mbox Viewer depuis un terminal. Cette page indique où est l'exécutable, ce qui marche avec l'application ouverte et le sens des codes de sortie.
section: command-line
order: 1
updated: 2026-12-07
published: 2026-12-06
related:
  - command-line/search-and-read
  - command-line/index-mailboxes
  - command-line/extract-from-an-archive
  - command-line/tags-and-folders
  - command-line/settings-and-ai-model
  - command-line/reference
  - command-line/docker
  - command-line/automation
  - getting-started/where-your-data-lives
  - troubleshooting/app-does-not-open
faq:
  - q: La ligne de commande est-elle un programme séparé ?
    a: >-
      Non. C'est l'exécutable de l'application, lancé avec une option de commande comme `--search`.
      Elle n'ouvre aucune fenêtre, n'a pas besoin de jeton et lit le même dossier de données que
      l'application.
  - q: Peut-on lancer une commande pendant que l'application est ouverte ?
    a: >-
      Oui, la plupart des commandes le peuvent. La lecture, la recherche, l'export, l'extraction et toutes
      les commandes de tags et de dossiers fonctionnent pendant que l'application tourne. Les
      commandes qui modifient la liste des boîtes mail, les index, les réglages ou le modèle de
      recherche IA s'arrêtent avec le code de sortie 5 et ne changent rien tant que l'application
      reste ouverte.
  - q: À quoi sert --wait ?
    a: >-
      Il fait attendre le dossier de données à une commande qui a besoin que l'application soit
      fermée, au lieu de l'arrêter avec le code de sortie 5. Donnez une durée de `1s` à `7d`, comme le
      fait `--wait 6h`. La commande démarre dès que l'application se ferme, et elle s'arrête avec
      le code 5 si le délai expire.
  - q: Comment savoir si une commande a réussi ?
    a: >-
      Lisez son code de sortie. 0 signifie un succès, 1 à 4 signifient que rien n'a été fait, 5
      signifie que le dossier de données était occupé et 6 signifie qu'une tâche a tourné et a
      échoué pour au moins une boîte mail. Les erreurs sont écrites sur la sortie d'erreur après
      `mbox-viewer:`.
  - q: Pourquoi la sortie standard reste-t-elle vide quand une commande échoue ?
    a: >-
      Un script peut ainsi se fier à la sortie standard dès que le code de sortie vaut 0. La seule
      exception est le code 6 : le résultat JSON est quand même écrit, pour qu'un script voie
      quelles boîtes mail ont réussi et lesquelles ont échoué.
  - q: Que se passe-t-il quand j'appuie sur Ctrl-C ?
    a: >-
      Une commande longue annule proprement ses tâches, et le travail qu'elle n'avait pas encore
      lancé est annulé aussi. Elle s'arrête ensuite avec le code 130, et une boîte mail qui avait un
      index le garde. Un second Ctrl-C arrête la commande tout de suite, et la commande suivante ou
      le prochain démarrage de l'application nettoie ce qu'elle a laissé.
  - q: Où s'affiche la progression ?
    a: >-
      Elle s'affiche sur la sortie d'erreur, si bien que la sortie standard ne reçoit que le
      résultat. `--progress json` écrit un objet JSON par ligne pour un programme, et
      `--progress none` n'écrit rien.
  - q: Pourquoi l'invite de cmd.exe revient-elle avant la sortie ?
    a: >-
      L'exécutable Windows est un programme fenêtré, et un `cmd.exe` interactif ne l'attend pas.
      Lancez-le avec `start "" /wait` ou utilisez `Start-Process -Wait` dans PowerShell. Cette page
      montre les deux formes.
  - q: Quelle version a apporté la ligne de commande complète ?
    a: >-
      La version 0.10.0 ou une version ultérieure sait indexer, extraire, étiqueter, modifier les
      réglages et installer le modèle de recherche IA. La version 0.5.1 ou une version ultérieure
      sait chercher et lire. Lancez `mbox-viewer --version` pour connaître votre version.
---

Mbox Viewer {{version}} dispose d'une ligne de commande qui fait presque tout ce que fait la
fenêtre. Elle indexe des fichiers de messagerie et des archives, cherche et lit des messages, leur
ajoute des tags et les range dans des dossiers, exporte et extrait des messages, modifie les
réglages et installe le modèle de recherche IA. Chaque commande écrit par défaut un texte lisible,
et un seul document JSON avec `--json` : vous pouvez donc l'utiliser dans des scripts shell, des
tâches planifiées et d'autres programmes. Cette page explique ce que toutes les commandes ont en
commun. Les autres pages de cette section traitent chacune une tâche, et la
[référence](/docs/command-line/reference) liste chaque commande avec ses options, son JSON et ses
codes de sortie.

## Où se trouve l'exécutable ?

La ligne de commande est l'exécutable de l'application que vous lancez avec une option de
commande. Elle n'ouvre aucune fenêtre.

| Système | Exécutable |
|---|---|
| macOS | `/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer` |
| Windows | `%LOCALAPPDATA%\Mbox Viewer\mbox-viewer.exe` dans une installation par défaut |
| Linux, paquet `.deb` | `/usr/bin/mbox-viewer` |
| Linux, AppImage | Le fichier `.AppImage` lui-même, par exemple `~/Applications/mbox-viewer.AppImage` |
| Image Docker, version sans fenêtre | `docker run --rm -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:{{version}}`, comme l'explique [Utiliser Mbox Viewer dans Docker](/docs/command-line/docker) |

Les exemples de cette section écrivent `mbox-viewer`. Sur macOS, un alias évite de taper le chemin
complet :

```sh
alias mbox-viewer='/Applications/Mbox\ Viewer.app/Contents/MacOS/mbox-viewer'
```

`mbox-viewer --paths` affiche le chemin de l'exécutable lancé, à côté du dossier de données, des
journaux et du dossier du modèle.

## Existe-t-il une version sans fenêtre ?

Oui. Le même exécutable peut être compilé sans l'application de bureau, avec `cargo build
--release --no-default-features` dans le dossier `src-tauri` du code source. Cette version garde
toutes les commandes et le serveur MCP, et elle n'a besoin d'aucune bibliothèque graphique : elle
tourne donc sur les serveurs. L'[image Docker](/docs/command-line/docker) officielle la contient.

- `mbox-viewer --version` affiche `mbox-viewer {{version}} (headless)` dans cette version.
- Lancée sans commande, ou avec un simple chemin de fichier, elle s'arrête avec le code 2 et
  renvoie vers `--help`.
- Toutes les autres commandes se comportent comme dans l'application de bureau.

## Comment une ligne de commande est-elle construite ?

Le premier argument est la commande. La boîte mail vient ensuite, puis les objets sur lesquels la
commande travaille (un tag, un dossier, un identifiant de message ou un numéro de pièce jointe). Les
options suivent, dans n'importe quel ordre.

```sh
mbox-viewer --add-tag "All mail" urgent --query 'from:boss has:attachment' --dry-run
```

- Une option qui prend une valeur accepte `--limit 20` comme `--limit=20`.
- Un nombre hors de sa plage est refusé au lieu d'être ramené à la limite la plus proche.
- Une option donnée deux fois, une option d'une autre commande, un argument manquant et un argument
  en trop arrêtent la commande avec le code de sortie 2.
- `--` termine les options, pour qu'un mot de la requête puisse commencer par `--`.
- Un premier argument qui ne commence pas par `--` ouvre l'application comme d'habitude : ainsi,
  `mbox-viewer Inbox.mbox` ouvre toujours un fichier dans la fenêtre. La version sans fenêtre
  s'arrête plutôt avec le code 2.

`mbox-viewer --help` liste toutes les commandes par groupe. `mbox-viewer --help add-tag` affiche
l'usage, les options, la forme du JSON et les codes de sortie d'une commande, avec ou sans le `--`
initial.

### Comment désigner une boîte mail ?

La plupart des commandes prennent un argument `<mailbox>`. Mbox Viewer le cherche dans cet ordre,
sans tenir compte des majuscules dans les noms :

1. Il prend la boîte mail dont l'identifiant de 16 caractères est exactement l'argument.
2. Il prend la seule boîte mail dont le nom est égal à l'argument.
3. Quand l'argument est le chemin d'un fichier ou d'un dossier existant, il prend la boîte mail
   ouverte depuis ce chemin. Le chemin d'une des parties d'une archive Google Takeout découpée
   fonctionne aussi.
4. Il prend la seule boîte mail dont le nom commence par l'argument.

Quand l'argument correspond à plusieurs boîtes mail, la commande liste les candidates et s'arrête
avec le code 2. C'est le cas d'une archive zip qui contient plusieurs boîtes mail : donnez alors le
nom de la boîte mail. `mbox-viewer --list-mailboxes` affiche l'identifiant, le nom et le chemin de
chaque boîte mail.

### Comment écrire une requête ?

Une requête utilise le langage du champ de recherche de l'application, avec des opérateurs comme
`from:`, `has:attachment`, `after:`, `label:`, `tag:` et `folder:`. Mettez-la entre guillemets,
car le shell traite `(`, `)`, `$` et `!` comme des caractères spéciaux. Les apostrophes droites
les protègent dans bash et zsh. Dans PowerShell et `cmd.exe`, utilisez des guillemets doubles. Une
requête vide sélectionne tous les messages. La [référence des opérateurs](/docs/search/operators)
décrit toute la syntaxe.

## Quelles commandes fonctionnent avec l'application ouverte ?

Chaque commande appartient à l'une de cinq classes. La classe décide de ce que la commande peut
modifier et si elle peut tourner pendant que l'application est ouverte.

| Classe | Commandes | Ce qu'elle modifie | Avec l'application ouverte |
|---|---|---|---|
| Information | `--paths`, `--help`, `--version` | Rien, et elle ne lit aucun message | Elle fonctionne. |
| Lecture | `--search`, `--count`, `--message`, `--raw`, `--export`, `--settings`, `--model-status` et les autres commandes de lecture | Rien dans le dossier de données. `--raw --out`, `--save-attachment` et `--export` écrivent un fichier à l'endroit que vous indiquez. | Elle fonctionne. Une boîte mail que l'application est en train d'indexer répond `mailbox_not_ready`. |
| Tags et dossiers | Les 13 commandes de [Étiqueter et classer des messages par script](/docs/command-line/tags-and-folders) | Seulement les tags et les dossiers d'une boîte mail | Elle fonctionne. L'application affiche le changement la prochaine fois qu'elle lit la boîte mail. |
| Application fermée | `--index`, `--update`, `--reindex`, `--remove`, `--embed`, `--set-settings`, `--share`, `--unshare`, `--regenerate-mcp-token`, `--install-model`, `--reinstall-model`, `--uninstall-model` | La liste des boîtes mail, les index, les réglages ou le modèle de recherche IA | Elle s'arrête avec le code 5 et ne change rien, sauf si `--wait` est donné. |
| Copie privée | `--extract` | Seulement son propre dossier de travail temporaire et les fichiers d'export | Elle fonctionne et ne laisse rien dans la liste des boîtes mail. |

Une commande de tags et de dossiers prend le même verrou que l'application sur le fichier des
tags : l'application et la ligne de commande peuvent donc modifier les tags en même temps sans
perdre de changement. Une commande qui a besoin que l'application soit fermée prend le dossier de
données pour elle seule pendant qu'elle tourne. Tant qu'elle le tient, l'application ne démarre
pas et affiche un message qui nomme la commande, son numéro de processus et son heure de départ.

### Que dit le message d'occupation ?

Quand l'application tient le dossier de données, une commande qui a besoin qu'elle soit fermée
écrit ceci sur la sortie d'erreur et s'arrête avec le code 5 :

```text
mbox-viewer: the data folder /Users/alex/Library/Application Support/com.mboxviewer.viewer is in use by Mbox Viewer (process 4242). --reindex changes the mailbox list and the indexes, so it runs only while the app is closed. Quit Mbox Viewer and run the command again, or add --wait <duration> to start as soon as it quits.
```

Pour `--index`, une seconde ligne donne la commande qui ouvre plutôt le fichier dans l'application
en cours. Quand c'est une autre commande qui tient le dossier, le message la nomme, comme dans
`the command "mbox-viewer --index" (process 5151, started at 14:02)`, et vous demande d'attendre
qu'elle se termine.

### Comment attendre la fermeture de l'application ?

Ajoutez `--wait` et une durée à toute commande qui a besoin que l'application soit fermée. La durée
est un nombre suivi de `s`, `m`, `h` ou `d`. Elle va de `1s` à `7d`.

```sh
mbox-viewer --update --wait 6h
```

La commande écrit `mbox-viewer: waiting for Mbox Viewer (process 4242) to release the data
folder…` et démarre dès que le dossier est libre. Quand la durée expire, elle écrit `the data
folder is still in use after waiting 6h, so nothing was changed.` et s'arrête avec le code 5. Un
Ctrl-C pendant l'attente arrête la commande tout de suite, et rien n'a été lancé.

La commande lit la liste des boîtes mail une fois qu'elle tient le dossier de données. `--update`
sans boîte mail vérifie donc aussi une boîte mail que vous avez ajoutée dans l'application pendant
l'attente. Quand vous quittez l'application, elle arrête d'abord ses tâches en cours, comme une
indexation ou un téléchargement du modèle. Elle les attend 5 secondes au plus et libère ensuite
le dossier de données.

## Quels codes de sortie renvoie-t-elle ?

| Code | Signification | Exemple |
|---|---|---|
| 0 | La commande a réussi. | Une recherche sans résultat, un tag qui existe déjà, ou un lecteur comme `head` qui s'arrête avant la fin |
| 1 | Un élément est introuvable ou pas prêt, ou l'application a refusé le changement. Rien n'a été modifié. | Une boîte mail, un message, un tag ou un dossier inconnu, une boîte mail qui n'est pas `ready`, un modèle de recherche IA absent, un fichier de tags illisible ou un export de plus de 10 000 messages ou de 2 Gio |
| 2 | La ligne de commande est incorrecte. | Une option inconnue, un nom qui correspond à plusieurs boîtes mail, un nom non valide ou un `--yes` manquant |
| 3 | Le dossier de données de l'application est illisible. Rien n'a été modifié. | Un dossier de données illisible ou un `mailboxes.json` corrompu |
| 4 | La sortie ne peut pas être écrite. | Un disque plein, ou un fichier qui existe sans `--overwrite` |
| 5 | L'application ou une autre commande utilise le dossier de données. Rien n'a été modifié. | `--reindex` pendant que l'application tourne, ou un `--wait` arrivé à expiration |
| 6 | Une tâche a tourné et a échoué pour au moins une cible. Le résultat est quand même écrit. | Un fichier impossible à indexer ou qui n'existe pas, un disque plein pendant une extraction, une boîte mail qui n'a pas pu être préparée à la recherche IA ou un téléchargement du modèle qui a échoué |
| 130, 143, 129 | Ctrl-C, SIGTERM ou SIGHUP a interrompu la commande. Les tâches ont été annulées proprement. | Ctrl-C pendant `--index` |

Chaque erreur écrit son texte sur la sortie d'erreur après `mbox-viewer:`. La sortie standard
reste vide, sauf avec le code 6, où le résultat JSON liste quand même chaque cible avec son issue.
Un script peut donc tester le code de sortie et ne lire la sortie standard que si le code vaut 0
ou 6 :

```sh
mbox-viewer --update --json --progress none > update.json
case $? in
  0) echo "up to date" ;;
  5) echo "the app is open, try again later" ;;
  6) echo "some mailboxes failed, see update.json" ;;
  *) echo "the command failed" >&2 ;;
esac
```

## Comment la progression s'affiche-t-elle ?

Les commandes qui lancent des tâches longues (`--index`, `--update`, `--reindex`, `--embed`,
`--install-model`, `--reinstall-model` et `--extract`) écrivent leur progression sur la sortie
d'erreur. `--progress` choisit le format.

| Valeur | Ce qu'affiche la sortie d'erreur |
|---|---|
| `text` | Dans un terminal, une seule ligne s'affiche et se met à jour sur place. Elle ressemble à `Indexing "Takeout" (extracting): 1.2 GB of 4.7 GB, 25%`. Quand la sortie d'erreur va dans un fichier ou un tube, la commande écrit une ligne par phase et par palier de 10 %. C'est la valeur par défaut. |
| `json` | La commande écrit sur chaque ligne un objet JSON de la forme `{"event": ..., "payload": ...}`. Les événements sont `indexing-progress`, `mailbox-updated`, `model-status` et `embedding-progress`. |
| `none` | La commande n'écrit aucune progression. Les erreurs et les remarques sont toujours écrites. |

Les tailles des lignes de progression et des tableaux utilisent des unités binaires avec une
décimale : un fichier de 5 Go s'affiche `4.7 GB`. Les nombres sont groupés par des virgules : 48213
messages s'affichent `48,213`. La sortie JSON garde des nombres simples. La sortie standard ne
reçoit que le résultat, quelle que soit la valeur de `--progress`. Une tâche planifiée passe en
général `--progress none --json` et garde le résultat dans un fichier.

## Que se passe-t-il quand j'appuie sur Ctrl-C ?

Les commandes de lecture, de tags et de dossiers s'arrêtent tout de suite, car chacune de leurs
écritures est soit complète, soit absente. Une commande qui lance des tâches réagit en deux temps :

1. Le premier Ctrl-C annule toutes les tâches et écrit `mbox-viewer: cancelling, press Ctrl-C
   again to stop at once`. Le travail que la commande n'avait pas encore lancé, comme le chemin
   suivant d'un `--index` ou la préparation à la recherche IA qui suit une indexation, démarre
   annulé et ne fait rien. La commande attend l'arrêt des tâches, libère le dossier de données et
   s'arrête avec le code 130 (143 pour SIGTERM, 129 pour SIGHUP). La sortie d'erreur indique ce
   qui a été annulé, par exemple `interrupted: indexing of "Takeout" was cancelled. Its previous
   index is kept.`
2. Un second Ctrl-C termine la commande tout de suite, même pendant que le premier annule encore.
   La prochaine commande qui a besoin du
   dossier de données, ou le prochain démarrage de l'application, supprime l'index inachevé. Un
   téléchargement du modèle interrompu reprend la fois suivante.

Une boîte mail qui avait un index le garde. Une boîte mail indexée pour la première fois est
marquée comme annulée, et `--reindex` l'indexe de nouveau. Sur Windows, Ctrl-C et Ctrl-Pause
comptent comme SIGINT, et la fermeture de la fenêtre de console compte comme SIGHUP.

## Comment la lancer depuis cmd.exe ou PowerShell ?

Sur Windows, l'exécutable est un programme fenêtré. Une invite `cmd.exe` interactive ne l'attend
pas et ne met pas son code de sortie dans `%ERRORLEVEL%` : l'invite peut donc revenir avant la
sortie. PowerShell n'attend que si vous redirigez la sortie ou la passez dans un tube. Un fichier
batch, Git Bash et les autres shells POSIX attendent d'eux-mêmes.

Dans `cmd.exe`, lancez l'exécutable avec `start "" /wait`. Les `""` vides sont le titre de fenêtre
que `start` attend avant un chemin entre guillemets, et `/wait` fait attendre l'invite jusqu'au
code de sortie :

```bat
start "" /wait "%LOCALAPPDATA%\Mbox Viewer\mbox-viewer.exe" --list-mailboxes --json > out.json
echo %ERRORLEVEL%
```

Dans PowerShell, `Start-Process` attend, écrit la sortie dans un fichier et renvoie le code de
sortie :

```powershell
$exe = "$env:LOCALAPPDATA\Mbox Viewer\mbox-viewer.exe"
$p = Start-Process -FilePath $exe -ArgumentList '--list-mailboxes','--json' -NoNewWindow -Wait -PassThru -RedirectStandardOutput out.json
$p.ExitCode
```

Un argument qui contient une espace a besoin de ses propres guillemets doubles à l'intérieur des
apostrophes. Écrivez par exemple `'"All mail"'` pour la boîte mail `All mail`. Vous pouvez aussi
passer la sortie à `Out-String`, comme le fait `& $exe --list-mailboxes | Out-String`. PowerShell
attend alors et renseigne `$LASTEXITCODE`. Windows PowerShell 5.1 décode un tube ou une
redirection `>` avec la page de code de la console. Les lettres accentuées sont alors abîmées.
Lancez d'abord `[Console]::OutputEncoding = [System.Text.Encoding]::UTF8` pour l'éviter.
`-RedirectStandardOutput` écrit les octets sans les modifier.

## La ligne de commande applique-t-elle les autorisations MCP ?

Non. La ligne de commande répond à la personne devant le clavier et tourne sous votre propre
compte. Elle n'a pas besoin du jeton MCP, voit toutes les boîtes mail de la barre latérale et
n'écrit rien dans le journal d'audit MCP. Les réglages qui limitent les agents IA, comme les
boîtes mail partagées et l'autorisation d'écriture, ne s'appliquent qu'au
[serveur MCP](/docs/mcp/overview).
