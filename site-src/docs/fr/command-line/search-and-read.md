---
title: Chercher et lire vos messages en ligne de commande
description: Listez, cherchez, comptez et lisez vos messages depuis un terminal. Enregistrez pièces jointes et sources, et obtenez du JSON pour vos scripts.
section: command-line
order: 2
updated: 2026-12-06
published: 2026-12-06
related:
  - command-line/overview
  - command-line/reference
  - command-line/extract-from-an-archive
  - search/operators
  - search/statistics-and-filters
  - search/ai-search
  - mcp/tools
faq:
  - q: Les commandes de lecture modifient-elles quelque chose ?
    a: >-
      Non. Elles n'écrivent jamais dans le dossier de données de l'application et laissent vos
      fichiers de messagerie intacts. Seules `--raw --out` et `--save-attachment` écrivent un
      fichier, à l'endroit que vous indiquez.
  - q: Peut-on chercher pendant que l'application est ouverte ?
    a: >-
      Oui. Toutes les commandes de cette page fonctionnent que l'application soit ouverte ou
      fermée. Une boîte mail que l'application indexe à ce moment répond `mailbox_not_ready`
      jusqu'à la fin de l'indexation.
  - q: Pourquoi une commande dit-elle qu'une boîte mail n'est pas prête ?
    a: >-
      La boîte mail n'a pas encore été indexée, son fichier a changé depuis l'indexation ou elle est
      en cours d'indexation. Lancez `mbox-viewer --update` avec l'application fermée, ou ouvrez la
      boîte mail dans l'application, puis relancez la commande.
  - q: Comment obtenir seulement le nombre de messages trouvés ?
    a: >-
      Utilisez `--count`. La commande écrit le nombre seul sur une ligne : ainsi,
      `n=$(mbox-viewer --count "All mail" 'from:bank')` le range dans une variable du shell.
  - q: Quelle syntaxe de requête les commandes acceptent-elles ?
    a: >-
      Elles acceptent le langage du champ de recherche de l'application. Les opérateurs comme
      `from:`, `has:attachment`, `after:`, `label:`, `tag:` et `folder:` fonctionnent, tout comme
      `OR`, le signe moins et les guillemets.
  - q: Comment obtenir la source d'origine d'un message ?
    a: >-
      Lancez `--raw` avec la boîte mail et l'identifiant du message. La commande écrit les octets du
      message tels que le fichier de messagerie les stocke, et `--out` les enregistre dans un
      fichier que tout logiciel de messagerie sait ouvrir.
  - q: Comment enregistrer une pièce jointe ?
    a: >-
      Lancez `--save-attachment` avec la boîte mail, l'identifiant du message et le numéro de pièce
      jointe qu'affiche `--message`, plus `--out` et un dossier. `--out -` écrit plutôt la pièce
      jointe sur la sortie standard.
  - q: La ligne de commande sait-elle chercher par le sens ?
    a: >-
      Oui, si le modèle de recherche IA est installé. Ajoutez `--mode hybrid` ou
      `--mode semantic` à `--search` ou à `--search-all`. Sans le modèle, la commande s'arrête avec
      `model_not_installed` et le code de sortie 1.
  - q: Comment utiliser les résultats dans un script ?
    a: >-
      Ajoutez `--json`. La commande écrit alors un seul document JSON sur la sortie standard, avec
      la même forme que l'outil MCP correspondant. Les erreurs vont sur la sortie d'erreur avec un
      code de sortie non nul.
---

Les commandes de lecture listent vos boîtes mail, les interrogent, comptent les résultats et
affichent des messages, des conversations, des libellés et des pièces jointes. Elles fonctionnent
pendant que l'application est ouverte et ne modifient jamais ses données. Elles lisent les index
construits par Mbox Viewer : indexez donc d'abord chaque boîte mail, dans l'application ou avec
[`--index`](/docs/command-line/index-mailboxes). [Utiliser Mbox Viewer depuis un
terminal](/docs/command-line/overview) explique comment lancer l'exécutable et comment désigner
une boîte mail.

## Quelles sont les commandes de lecture ?

| Commande | Arguments | Ce qu'elle affiche |
|---|---|---|
| `--list-mailboxes` | (aucun) | Chaque boîte mail de l'application avec son identifiant, son type, son statut, son nombre de messages, sa période et son chemin |
| `--search` | `<mailbox>`, puis une requête facultative | Une page de messages trouvés avec leurs identifiants |
| `--search-all` | Une requête facultative | Une page de messages trouvés dans toutes les boîtes mail prêtes, avec la boîte mail de chacun |
| `--count` | `<mailbox>`, puis une requête facultative | Le nombre de messages trouvés |
| `--message` | `<mailbox> <id>` | Les en-têtes, la liste des pièces jointes et le texte d'un message |
| `--thread` | `<mailbox> <id>` | Les messages de la conversation qui contient ce message |
| `--raw` | `<mailbox> <id>` | La source d'origine du message, ou le fichier où elle a été enregistrée |
| `--attachment-text` | `<mailbox> <id> <index>` | Le texte extrait d'une pièce jointe |
| `--save-attachment` | `<mailbox> <id> <index>` | Le chemin de la pièce jointe enregistrée, ou ses octets avec `--out -` |
| `--similar` | `<mailbox> <id>` | Les messages les plus proches de ce message |
| `--stats` | `<mailbox>`, puis une requête facultative | Le nombre de messages regroupés selon le critère que nomme `--group-by` |
| `--labels` | `<mailbox>` | Les libellés Gmail de la boîte mail avec leur nombre de messages |
| `--suggest-senders` | `<mailbox> <prefix>` | Les expéditeurs dont le nom ou l'adresse commence par le préfixe |
| `--tags-and-folders` | `<mailbox>` | Les tags et les dossiers de la boîte mail avec leur nombre de messages |

## Comment lister mes boîtes mail ?

```sh
mbox-viewer --list-mailboxes
```

```text
ID                NAME               KIND    STATUS  MESSAGES  FIRST       LAST        PATH
3f9a1c0d5b7e2a64  All mail           mbox    ready     48,213  2009-04-02  2024-11-28  /home/alex/Mail/All mail.mbox
a07c6e19d2f4b851  Thunderbird Inbox  mbox    stale      9,120                          /home/alex/Mail/Inbox.mbox
5d2e8b3f0a9c6714  invoices           folder  ready        312  2021-01-04  2024-10-30  /home/alex/Mail/invoices
```

Le statut indique si une boîte mail peut être lue :

| Statut | Signification |
|---|---|
| `ready` | L'index correspond au fichier : toutes les commandes fonctionnent sur la boîte mail. |
| `indexing` | L'application ou une commande indexe la boîte mail en ce moment. |
| `stale` | Le fichier a changé depuis l'indexation, ou le format de l'index est dépassé. Lancez `--update` ou `--reindex`. |
| `missing` | Le fichier ou le dossier n'est plus à son emplacement. |
| `error` | L'index est illisible, ou la dernière indexation a échoué. Lancez `--reindex`. |

Avec `--json`, la commande écrit le résultat de l'outil MCP `list_mailboxes`. Les champs vides sont
omis : `date_min`, `date_max` et `labels` n'apparaissent que si la boîte mail en a. Le même objet
de boîte mail figure dans les résultats de `--index`, `--update` et `--extract`, si bien qu'un seul
filtre `jq` les lit tous.

## Comment chercher dans une boîte mail ?

Donnez d'abord la boîte mail, puis la requête :

```sh
mbox-viewer --search "All mail" 'from:olivia has:attachment after:2024/01/01' --limit 3
```

```text
     ID  DATE              FROM                                SUBJECT
1834217  2024-03-14 09:12  Olivia Martin <olivia@example.com>  Mockups for the Atlas launch
1790544  2024-02-27 16:48  Olivia Martin <olivia@example.com>  Re: Brand guide, second draft
1722091  2024-01-09 11:03  Olivia Martin <olivia@example.com>  Signed contract
Messages 1 to 3 of 14. Use --offset 3 for the next page.
```

La colonne ID contient l'identifiant de message qu'acceptent les autres commandes. Plusieurs mots de
requête sans guillemets sont joints par des espaces, et l'absence de requête liste tous les
messages. Une requête peut compter jusqu'à 2000 caractères.

| Option | Valeurs | Effet |
|---|---|---|
| `--limit N` | 1 à 1000 | Elle fixe le nombre de résultats de la page. La valeur par défaut est 50. |
| `--offset N` | 0 à 10000 | Elle saute ce nombre de résultats pour afficher la page suivante. La valeur par défaut est 0. |
| `--sort ORDER` | `date_desc`, `date_asc` ou `relevance` | Elle trie les résultats. La valeur par défaut est `date_desc`, qui met le message le plus récent en premier. |
| `--mode MODE` | `keyword`, `semantic` ou `hybrid` | Elle choisit la façon de comparer la requête aux messages. La valeur par défaut est `keyword`. |

Avec `--json`, la commande écrit le résultat de l'outil MCP `search_messages`. `next_offset` vaut
`null` sur la dernière page. Quand la requête pose un problème que l'application signalerait par
un avertissement, comme un opérateur inconnu, l'avertissement va sur la sortie d'erreur sous la
forme `mbox-viewer: warning: <code>: <message>`. Le document JSON porte alors les mêmes
avertissements dans sa liste `warnings`.

`--search-all 'subject:"annual report"'` lance la requête sur chaque boîte mail `ready`. La commande
fusionne les résultats et place les plus récents en premier. Chaque ligne indique la boîte mail
d'où vient le message, et chaque élément JSON porte l'identifiant `mailbox` de celle-ci.

## Comment compter les messages qui correspondent à une requête ?

```sh
mbox-viewer --count "All mail" 'from:bank after:2024/01/01'
```

```text
482
```

`--count` écrit le nombre seul : un script shell peut donc le ranger avec
`n=$(mbox-viewer --count "All mail" 'from:bank')`. La commande accepte les mêmes requêtes que
`--search`, y compris `tag:` et `folder:`. Avec `--json`, elle écrit `{ "total": 482 }`, plus une
liste `warnings` quand la requête pose un problème. Un avertissement va aussi sur la sortie
d'erreur.

`--stats` compte plutôt par groupe. La commande regroupe les messages trouvés par expéditeur,
domaine, mois, libellé ou jour de la semaine, et `--group-by` est obligatoire :

```sh
mbox-viewer --stats "All mail" 'after:2024/01/01' --group-by sender --limit 10
```

Les mois s'écrivent `YYYY-MM`, et les jours de la semaine vont de `1` pour lundi à `7` pour
dimanche. Les deux sont comptés dans le fuseau horaire de l'ordinateur. [Statistiques et
filtres](/docs/search/statistics-and-filters) explique ces comptes.

## Comment lire un message ou une conversation ?

```sh
mbox-viewer --message "All mail" 1834217
```

```text
Id: 1834217
Date: 2024-03-14T09:12:40+01:00
From: Olivia Martin <olivia@example.com>
To: Alex Moreau <alex@example.com>
Subject: Mockups for the Atlas launch
Message-ID: a1b2c3@example.com
Labels: Projects/Atlas
Tags: Client Atlas
Attachments:
  0. atlas-mockups.pdf (application/pdf, 2.4 MB)

Here are the three mockups we discussed on Tuesday.
```

Le texte vient de la partie texte brut du message, ou de sa partie HTML convertie en texte.
`--max-chars` coupe un long texte entre 1000 et 20000 caractères, et une ligne à la fin le
signale. Les numéros de la liste des pièces jointes sont les index qu'acceptent
`--attachment-text` et `--save-attachment`.

`--thread "All mail" 1834217` affiche la conversation de ce message, un bloc par message dans
l'ordre des dates. La commande montre au plus 50 messages autour de celui que vous avez nommé, et
chaque texte est coupé à 2000 caractères. Relancez `--thread` avec le premier ou le dernier
identifiant affiché pour voir les messages plus anciens ou plus récents.

## Comment obtenir la source d'origine d'un message ?

```sh
mbox-viewer --raw "All mail" 1834217 > message.eml
mbox-viewer --raw "All mail" 1834217 --out ~/Desktop/message.eml
```

`--raw` écrit les octets du message exactement comme le fichier de messagerie les stocke, avec les
en-têtes et les pièces jointes encodées. Avec `--out`, la commande les écrit dans ce fichier et
affiche une ligne comme `Saved /Users/alex/Desktop/message.eml (479 B).`

- Quand la sortie standard est un terminal, les caractères de contrôle autres que la tabulation et
  les sauts de ligne s'affichent en `?`, pour qu'un message piégé ne puisse pas prendre la main sur
  le terminal. La sortie d'erreur indique combien ont été remplacés. Un tube ou une redirection
  reçoit les octets exacts.
- `--out` refuse un fichier qui existe (code de sortie 4), sauf si `--overwrite` est donné.
- `--out` refuse un fichier situé dans le dossier de données ou dans le dossier des journaux de
  l'application, ainsi que le fichier de messagerie de toute boîte mail.
- Avec `--json`, la commande écrit `{ "id", "size", "raw" }`, où `raw` contient la source en texte
  avec les octets non valides remplacés. Avec `--out` et `--json`, elle écrit
  `{ "id", "size", "path" }`.

## Comment lire ou enregistrer une pièce jointe ?

```sh
mbox-viewer --attachment-text "All mail" 1834217 0
mbox-viewer --save-attachment "All mail" 1834217 0 --out ~/Downloads
mbox-viewer --save-attachment "All mail" 1834217 0 --out - > mockups.pdf
```

`--attachment-text` extrait le texte d'une pièce jointe PDF, Office, OpenDocument ou texte avec le
lecteur dont se sert l'application pour l'indexer. `--max-chars` accepte de 1000 à 200000
caractères, et la valeur par défaut est 20000. [Chercher dans les pièces
jointes](/docs/search/attachments-content) liste les formats.

`--save-attachment` décode la pièce jointe et l'écrit dans le dossier que nomme `--out`. Le fichier
prend le nom de la pièce jointe, et `--file-name` en choisit un autre. La commande affiche
`Saved <path> (<size>).`, ou `{ "path", "file_name", "size" }` avec `--json`. Sur macOS, le fichier
est marqué comme téléchargé, comme un fichier enregistré depuis l'application. Ces règles
s'appliquent :

- `--out` doit être un dossier existant, hors du dossier de données et du dossier des journaux de
  l'application.
- Un fichier existant arrête la commande avec le code de sortie 4, sauf si `--overwrite` est donné.
- `--out -` écrit les octets sur la sortie standard. Cette forme refuse `--json`,
  `--file-name` et `--overwrite`.
- Un numéro de pièce jointe que le message n'a pas arrête la commande avec le code de sortie 1.

## Comment trouver des expéditeurs par préfixe ?

```sh
mbox-viewer --suggest-senders "All mail" bo
```

```text
ADDRESS                 NAME        COUNT
bob.dupont@example.com  Bob Dupont      2
```

La commande renvoie les expéditeurs dont le nom ou l'adresse commence par le préfixe, comme les
suggestions du champ de recherche de l'application, avec le nombre de messages de chacun. Avec
`--json`, elle écrit `{ "suggestions": [ { "value", "count" } ] }`, où `value` est l'adresse à
placer après `from:`.

## Comment lister les libellés, les tags et les dossiers ?

```sh
mbox-viewer --labels "All mail"
mbox-viewer --tags-and-folders "All mail"
```

```text
KIND     NAME          COUNT  DETAIL
tag      Client Atlas     12  color blue
folder   Invoices         48  query subject:invoice
dynamic  Unpaid            9  query folder:Invoices -tag:paid
```

`--labels` affiche une ligne par libellé Gmail avec son nombre de messages. `--tags-and-folders`
affiche les tags en premier et les dossiers ensuite. La colonne `KIND` indique `folder` pour un dossier
statique et `dynamic` pour un dossier dynamique, et `DETAIL` donne la requête enregistrée. Le
nombre d'un dossier dynamique est celui de sa dernière actualisation, par l'application ou par
`--refresh-folders`. [Étiqueter et classer des messages par
script](/docs/command-line/tags-and-folders) montre comment les modifier.

## Comment utiliser la recherche IA en ligne de commande ?

```sh
mbox-viewer --search "All mail" 'from:olivia contract renewal' --mode hybrid
mbox-viewer --search-all 'facture impayée' --mode semantic --sort relevance
mbox-viewer --similar "All mail" 1834217
```

`--mode` fonctionne avec `--search` et `--search-all`, et il a besoin du [modèle de recherche
IA](/docs/search/ai-search). La recherche elle-même ne télécharge jamais le modèle. Installez-le
avec `--install-model`, comme l'explique [Gérer les réglages et le modèle IA depuis un
terminal](/docs/command-line/settings-and-ai-model).

| Mode | Ce qu'affiche la commande |
|---|---|
| `keyword` | La commande affiche les messages qui contiennent les mots de la requête. C'est la valeur par défaut. |
| `semantic` | La commande affiche les messages dont le sujet est le plus proche de la requête. Écrivez celle-ci en langage courant. `--sort relevance` trie les messages par proximité. |
| `hybrid` | La commande fusionne les résultats par mots-clés et les résultats par le sens, comme le bouton **Recherche IA** de l'application. |

Les opérateurs comme `from:` et `after:` filtrent les résultats dans tous les modes. Avec `--json`,
un élément trouvé seulement par le sens porte `semantic_match: true`. Tant qu'une boîte mail est
encore en préparation, la commande écrit l'avertissement `semantic_index_incomplete` sur la sortie
d'erreur.

`--similar` affiche les messages les plus proches d'un message et place le plus proche en premier.
La commande laisse de côté le message lui-même et les autres messages de sa conversation. Quand le
modèle est installé et que la boîte mail est préparée, elle tient aussi compte des sujets. [Messages
similaires](/docs/reading/similar-messages) explique comment l'application compare les messages.

## Quelles erreurs une commande de lecture peut-elle renvoyer ?

| Texte après `mbox-viewer:` | Code de sortie |
|---|---|
| `mailbox not found: <argument>` | 1 |
| `mailbox_not_ready: mailbox "<name>" is not ready (<status>)` | 1 |
| `message not found: <id>` | 1 |
| `model_not_installed: The AI search model is not installed: install it in Settings` | 1 |
| `the tags and folders of mailbox "<name>" cannot be read.` | 1 |
| `"<argument>" matches several mailboxes:` suivi des candidates | 2 |
| `<path> already exists: pass --overwrite to replace it, or choose another name` | 4 |

Chaque erreur laisse la sortie standard vide : un script ne lit donc la sortie standard que si le
code de sortie vaut 0. La [référence](/docs/command-line/reference) donne le JSON de chaque
commande.
