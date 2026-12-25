---
title: Ouvrir votre premier fichier mbox
description: Ouvrez un fichier .mbox, .mbox.gz ou un zip Takeout dans Mbox Viewer, suivez l'indexation unique et découvrez ce que montre la barre latérale.
section: getting-started
order: 3
updated: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-gmail
  - getting-started/export-from-thunderbird
  - getting-started/export-from-apple-mail
  - getting-started/open-eml-files-and-folders
  - getting-started/where-your-data-lives
  - reading/reading-pane
screenshots:
  - file: sidebar.png
    alt: >-
      Barre latérale de Mbox Viewer, en anglais, avec la section des boîtes mail qui affiche All mail
      avec 45 messages et 20 Mo, puis les sections des libellés, des dossiers et des tags avec leurs
      nombres de messages
    caption: >-
      La barre latérale affiche chaque boîte mail ouverte avec son nombre de messages et sa taille.
      Les libellés, les dossiers et les tags de la boîte sélectionnée apparaissent en dessous.
  - file: reading-pane.png
    alt: >-
      Fenêtre principale de Mbox Viewer, en anglais, avec la barre latérale à gauche, la liste de 45
      messages au centre et un message ouvert dans le volet de lecture à droite
    caption: >-
      À la fin de l'indexation, la liste affiche tous les messages du plus récent au plus ancien. Un
      clic ouvre un message dans le volet de lecture.
faq:
  - q: Quels types de fichiers Mbox Viewer ouvre-t-il ?
    a: >-
      Mbox Viewer ouvre directement les fichiers `.mbox` et `.mbx`. Il copie aussi dans un fichier
      mbox qui lui appartient les fichiers `.mbox.gz` et `.mbx.gz`, les archives `.zip` qui
      contiennent des fichiers `.mbox`, les fichiers `.eml` et `.emlx` isolés, les dossiers qui en
      contiennent et les dossiers Maildir. Un fichier avec
      une autre extension, ou sans extension, est refusé. Renommez donc un fichier mbox sans
      extension avant de l'ouvrir.
  - q: Puis-je ouvrir un fichier mbox compressé ?
    a: >-
      Oui. Un fichier `.mbox.gz` ou `.mbx.gz` s'ouvre directement, tout comme une archive `.zip` qui
      contient des fichiers `.mbox`. Mbox Viewer vérifie l'espace disque libre, puis décompresse le
      courrier dans son dossier de données.
  - q: Combien de temps dure l'indexation ?
    a: >-
      L'indexation lit tout le fichier une fois, et sa durée augmente donc avec la taille de
      l'archive. L'objectif de conception est d'au moins 50 Mo par seconde sur un Mac Apple Silicon,
      soit environ 30 secondes pour 1 Go. La barre de progression affiche le nombre de messages lus
      et un pourcentage.
  - q: Faut-il attendre l'indexation à chaque ouverture du fichier ?
    a: >-
      Non. Mbox Viewer garde l'index sur le disque. Quand le fichier a la même taille et la même
      date de modification que la fois précédente, la boîte mail s'ouvre aussitôt.
  - q: Mbox Viewer modifie-t-il mon fichier mbox ?
    a: >-
      Non. L'application ouvre le fichier en lecture seule. L'index, les tags et les dossiers
      virtuels sont enregistrés dans le dossier de données de l'application. Rien n'est écrit dans
      le fichier mbox.
  - q: Puis-je ouvrir plusieurs boîtes mail en même temps ?
    a: >-
      Oui. Chaque fichier ouvert apparaît dans la section **Boîtes mail** de la barre latérale. Si
      vous ouvrez plusieurs fichiers d'un coup, ils sont indexés deux par deux, dans l'ordre
      d'ouverture, et les suivants affichent **En attente**.
  - q: Que se passe-t-il si je déplace ou renomme le fichier mbox ?
    a: >-
      La barre latérale affiche **Fichier introuvable** pour l'ancien emplacement. Ouvrez le fichier
      à son nouvel emplacement et Mbox Viewer récupère ses tags et ses dossiers virtuels, car il
      retrouve la même taille et la même date de modification. Retirez ensuite l'ancienne entrée
      avec **Retirer de la liste**.
  - q: Que signifie Fichier modifié dans la barre latérale ?
    a: >-
      Un autre programme, Thunderbird par exemple, a modifié le fichier après son indexation.
      Choisissez **Réindexer** dans le menu de la boîte mail pour chercher dans la version actuelle.
      Les tags et les dossiers suivent leurs messages, car ils sont rattachés au Message-ID.
  - q: Puis-je arrêter l'indexation ?
    a: >-
      Oui. Cliquez sur **Annuler** sous la barre de progression, ou choisissez **Annuler
      l'indexation** dans le menu de la boîte mail. L'index partiel est supprimé, et la boîte mail
      reste dans la liste jusqu'à ce que vous la réindexiez ou la retiriez.
  - q: Retirer de la liste supprime-t-il mon fichier ?
    a: >-
      Non. **Retirer de la liste** supprime l'index de cette boîte mail et ne touche pas au fichier
      mbox. Ses tags et ses dossiers sont mis de côté et reviennent si vous rouvrez le même fichier.
  - q: Pourquoi un très gros message est-il incomplet ?
    a: >-
      Mbox Viewer analyse les 64 premiers Mio de chaque message. Au-delà, un avertissement s'affiche
      et le corps peut être tronqué. Jusqu'à 256 Mio, toutes les pièces jointes du message sont
      listées. Au-delà, seules celles des 64 premiers Mio le sont.
---

Pour ouvrir un fichier mbox, cliquez sur **Ouvrir** dans la barre du haut, appuyez sur `⌘O` sur
macOS ou `Ctrl+O` sur Windows, ou déposez le fichier sur la fenêtre. Mbox Viewer lit et indexe le
fichier une seule fois. À la fin de l'indexation, tous les messages sont listés et consultables, et
les ouvertures suivantes du même fichier sont instantanées.

## Où trouver un fichier mbox ?

Un fichier mbox contient de nombreux messages placés les uns à la suite des autres. La plupart des
services et des logiciels de messagerie savent en produire un :

| Source | Comment obtenir le fichier |
|---|---|
| Gmail | Export avec Google Takeout ([guide](/docs/getting-started/export-from-gmail)) |
| Thunderbird | Copie d'un fichier de dossier du profil ([guide](/docs/getting-started/export-from-thunderbird)) |
| Apple Mail | Commande **Boîte aux lettres › Exporter la boîte aux lettres…** ([guide](/docs/getting-started/export-from-apple-mail)) |
| Outlook, Outlook.com, iCloud, Proton Mail, Fastmail, Yahoo, Exchange, Zimbra | Voir [Choisir votre méthode d'export](/docs/getting-started/choose-your-export-path) |

L'application ouvre les fichiers dont le nom se termine par `.mbox` ou `.mbx`, les mêmes noms
suivis de `.gz` et les archives `.zip`. Thunderbird produit des fichiers sans extension. Renommez
donc la copie avant de l'ouvrir.

Les messages enregistrés en fichiers `.eml`, les fichiers `.emlx` d'Apple Mail, les dossiers qui en
contiennent et les dossiers Maildir s'ouvrent aussi. Mbox Viewer les importe d'abord dans une copie
mbox, comme l'explique la page
[Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders).

## Comment ouvrir le fichier ?

Chacune de ces méthodes fonctionne, et la fenêtre d'ouverture accepte plusieurs fichiers à la fois :

| Méthode | Action |
|---|---|
| Écran d'accueil | Cliquez sur **Ouvrir des fichiers mbox, eml, zip ou gz** ou déposez le fichier sur la fenêtre |
| Barre du haut | Cliquez sur **Ouvrir** |
| Barre latérale | Cliquez sur **+** à côté de **Boîtes mail** |
| Menu | Choisissez **Fichier › Ouvrir…** (`⌘O` sur macOS, `Ctrl+O` sur Windows) |
| Finder ou Explorateur de fichiers | Double-cliquez sur un fichier `.mbox` |

Pour ouvrir un dossier de fichiers `.eml` ou `.emlx`, cliquez sur **Ouvrir un dossier de fichiers
.eml** sur l'écran d'accueil ou dans le menu de la flèche à côté de **Ouvrir**. Vous pouvez aussi
choisir **Fichier › Ouvrir un dossier…** (`⌘⇧O` sur macOS, `Ctrl+Maj+O` sur Windows) ou déposer le
dossier sur la fenêtre. Plusieurs fichiers `.eml` sélectionnés ou déposés ensemble donnent une seule
boîte mail.

L'écran d'accueil liste aussi jusqu'à 8 fichiers sous **Ouverts récemment**. Un clic sur l'un
d'eux le rouvre.

## Comment ouvrir un fichier .gz ou une archive zip ?

Ouvrez-le comme un fichier mbox, avec **Ouvrir**, le menu ou un dépôt sur la fenêtre. La fenêtre
d'ouverture liste les fichiers `.gz` et `.zip` à côté des fichiers mbox.

| Ce que vous ouvrez | Ce que fait Mbox Viewer |
|---|---|
| Fichier `.mbox.gz` ou `.mbx.gz`, ou fichier `.gz` sans autre extension | Il décompresse le fichier dans une copie mbox de son dossier `imports`, puis indexe la copie |
| Archive `.zip` avec un seul fichier `.mbox`, `.mbx`, `.mbox.gz` ou `.mbx.gz` | Il extrait ce fichier dans une copie mbox, puis l'indexe |
| Archive `.zip` qui en contient plusieurs | Il ouvre chacun d'eux dans sa propre boîte mail, l'un après l'autre |
| Plusieurs fichiers zip Takeout sélectionnés ensemble | Il réunit les parties numérotées d'un export scindé en une seule boîte mail, comme l'explique [Exporter depuis Gmail](/docs/getting-started/export-from-gmail) |

Avant d'écrire la copie, Mbox Viewer compare la taille décompressée à l'espace libre du disque qui
contient son dossier de données. Il refuse de commencer quand la copie et une marge de 5 % ne
tiennent pas, et le message indique l'espace nécessaire et l'espace disponible. Un fichier gzip
n'enregistre sa taille décompressée de façon exacte que jusqu'à 4 Gio. L'application vérifie donc
aussi l'espace libre pendant l'écriture. Si le disque se remplit, l'application s'arrête,
supprime la copie partielle et affiche une erreur. Des données abîmées au milieu d'une entrée
comptent pour une erreur dans la boîte mail, et les messages lus avant restent consultables. La
même vérification a lieu avant un **Réindexer**.

Le fichier `.gz` ou `.zip` d'origine est seulement lu. La boîte mail affiche **Fichier modifié**
quand sa taille ou sa date de modification change, et **Réindexer** l'extrait alors de nouveau.

## Que se passe-t-il pendant l'indexation ?

La zone principale affiche **Indexation de « nom »** avec une barre de progression, le nombre de
messages lus et un pourcentage. L'indexation passe par trois phases :

1. **Lecture du fichier**
2. **Indexation des messages**
3. **Finalisation de l'index**

La barre latérale affiche **Indexation… N %** à côté de la boîte mail. À la fin, une notification
annonce **« nom » est prêt : N messages**. La recherche devient disponible à ce moment-là.

Le nom de la boîte mail reprend le nom du fichier sans son extension. Un export Gmail nommé
`All mail Including Spam and Trash.mbox` apparaît donc sous le nom « All mail Including Spam and
Trash ». Renommez le fichier avant de l'ouvrir si vous préférez un nom plus court.

> Remarque : Mbox Viewer n'écrit jamais dans le fichier mbox. Un message qu'il ne parvient pas à
> décoder entièrement est quand même indexé avec ce qui a pu être lu, et **Afficher la source**
> dans le volet de lecture montre son texte brut.

## Que montre la fenêtre quand la boîte mail est prête ?

<!-- screenshot: sidebar.png -->

La barre latérale liste les boîtes mail ouvertes avec leur nombre de messages et leur taille. Sous
la boîte sélectionnée, elle affiche ses **Libellés** (pour les exports Gmail), ses **Dossiers**
virtuels et ses **Tags**. Chaque entrée indique son nombre de messages. Le bouton **Aide sur la
recherche**, en bas, ouvre la liste des opérateurs de recherche.

<!-- screenshot: reading-pane.png -->

La liste affiche tous les messages du plus récent au plus ancien. Un clic ouvre le message dans le
volet de lecture. La barre de recherche, en haut, accepte des mots et des opérateurs comme `from:`
ou `has:attachment`. La page [Le volet de lecture](/docs/reading/reading-pane) décrit l'affichage
des messages.

## Comment gérer une boîte mail ouverte ?

Cliquez sur le bouton **…** d'une boîte mail dans la barre latérale pour ouvrir son menu :

| Commande | Effet |
|---|---|
| **Réindexer** | Relit le fichier et reconstruit son index |
| **Annuler l'indexation** | Arrête une indexation en cours et supprime l'index partiel |
| **Retirer de la liste** | Supprime l'index et retire la boîte mail de la barre latérale. Le fichier reste sur le disque. |

Une boîte mail peut afficher l'un de ces états dans la barre latérale :

| État | Signification et solution |
|---|---|
| **En attente** | Deux autres boîtes mail sont en cours d'indexation. Elle démarre dès que l'une d'elles se termine. |
| **Fichier modifié** | Le fichier a changé après l'indexation. Choisissez **Réindexer**. |
| **Index à reconstruire** | L'index vient d'une version précédente ou d'une indexation interrompue. La reconstruction démarre à l'ouverture de la boîte mail. |
| **Fichier introuvable** | Le fichier a été déplacé, renommé ou supprimé. Remettez-le en place, ou ouvrez-le à son nouvel emplacement et retirez l'ancienne entrée. |
| **Erreur** | L'indexation a échoué. Essayez **Réindexer**. |

## Quelles sont les limites ?

| Élément | Limite |
|---|---|
| Extensions ouvertes directement | `.mbox` et `.mbx` |
| Fichiers compressés décompressés dans une copie mbox | `.mbox.gz`, `.mbx.gz` et les archives `.zip` qui contiennent des fichiers `.mbox` ou `.mbox.gz` |
| Extensions importées dans une copie mbox | `.eml` et `.emlx`, seuls ou dans un dossier |
| Dossiers importés dans une copie mbox | Les dossiers de fichiers `.eml` et `.emlx`, et les dossiers Maildir |
| Espace disque libre pour une copie décompressée | La taille décompressée plus 5 % |
| Fichiers de messages dans un dossier importé | 500 000 |
| Fichiers associés à l'application | `.mbox` |
| Partie analysée de chaque message | Les 64 premiers Mio |
| Pièces jointes listées dans un très gros message | Toutes jusqu'à 256 Mio, puis celles des 64 premiers Mio |
| Fichiers sous **Ouverts récemment** | 8 |

Les exports Google Takeout de plusieurs gigaoctets font partie des usages prévus. Le fichier est lu
en flux continu : sa taille n'est donc limitée que par l'espace disque et ne dépend
pas de la mémoire.
