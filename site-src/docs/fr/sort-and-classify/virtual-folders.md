---
title: Dossiers virtuels
description: Rangez les résultats d'une recherche dans un dossier virtuel de Mbox Viewer et ajoutez ou retirez des messages. Un dossier reçoit jusqu'à 500 000 résultats.
section: sort-and-classify
order: 2
updated: 2026-12-03
related:
  - sort-and-classify/dynamic-folders
  - sort-and-classify/export-messages
  - sort-and-classify/tags
  - sort-and-classify/multiple-selection
  - getting-started/keyboard-shortcuts
screenshots:
  - file: save-to-folder.png
    alt: Le menu Save to folder est ouvert après une recherche from:olivia et propose le dossier Trips ainsi que l'élément New folder.
    caption: Après une recherche, le menu Enregistrer dans un dossier ajoute tous les résultats à un dossier.
  - file: sidebar.png
    alt: La barre latérale affiche les sections Mailboxes, Labels, Folders et Tags avec le nombre de messages à côté de chaque élément.
    caption: La section Dossiers de la barre latérale liste chaque dossier avec son nombre de messages.
faq:
  - q: Qu'est-ce qu'un dossier virtuel ?
    a: >-
      Un dossier virtuel est un ensemble nommé de messages d'une même boîte mail. Les messages
      restent à leur place dans le fichier mbox, et un message peut appartenir à plusieurs dossiers
      à la fois.
  - q: Un dossier se met-il à jour quand de nouveaux messages correspondent à sa recherche ?
    a: >-
      Pas un dossier statique. Il garde les messages qu'il a reçus : relancez la recherche et
      enregistrez-la dans le même dossier pour y ajouter les nouveaux résultats. Un dossier
      dynamique suit sa requête et s'actualise après une réindexation ou une modification des tags
      ou des dossiers.
  - q: Combien de messages une recherche peut-elle enregistrer dans un dossier ?
    a: >-
      **Enregistrer dans un dossier** accepte jusqu'à 500 000 résultats. Au-delà, l'application
      affiche « Trop de résultats » et n'ajoute rien. Il faut alors affiner la recherche.
  - q: Enregistrer dans un dossier ajoute-t-il seulement les messages visibles ?
    a: >-
      Non. Le bouton ajoute tous les résultats de la recherche, y compris ceux que la liste n'a pas
      encore chargés. Avec **Nouveau dossier…**, la fenêtre indique le nombre de résultats qui
      seront ajoutés.
  - q: Comment retirer un message d'un dossier ?
    a: >-
      Ouvrez le dossier, faites un clic droit sur le message et choisissez **Retirer du dossier
      « Nom »**. Le message quitte le dossier et reste dans la boîte mail.
  - q: Supprimer un dossier supprime-t-il ses messages ?
    a: >-
      Non. La suppression ne concerne que le dossier lui-même. Tous les messages restent dans la
      boîte mail, et la fenêtre de confirmation indique combien de messages le dossier contient.
  - q: Un message peut-il se trouver dans plusieurs dossiers ?
    a: >-
      Oui. Un message peut appartenir à autant de dossiers que vous voulez. Le volet de lecture
      affiche les dossiers du message ouvert sous son objet.
  - q: Quelle différence entre un dossier et un tag ?
    a: >-
      Un tag a une couleur et apparaît sous forme de point sur chaque ligne de la liste. Un dossier
      n'a pas de couleur, mais il peut retenir la recherche qui l'a rempli. Les deux sont
      enregistrés hors du fichier mbox et fonctionnent tous deux dans les recherches.
  - q: Puis-je exporter les messages d'un dossier ?
    a: >-
      Oui. Faites un clic droit sur le dossier et choisissez **Exporter en .mbox…** ou **Exporter en
      zip de .eml…**. Un export contient au plus 10 000 messages, et la boîte mail elle-même n'est
      pas modifiée.
  - q: Les dossiers résistent-ils à une réindexation ?
    a: >-
      Oui. Les dossiers sont rattachés à l'en-tête Message-ID de chaque message et enregistrés à
      part de l'index. Ils restent intacts après une réindexation, un déplacement ou un changement
      de nom du fichier.
---

Un dossier virtuel regroupe sous un nom des messages d'une même boîte mail. Les messages ne sont
ni déplacés ni copiés. On le remplit en général depuis une recherche avec **Enregistrer dans un dossier**, qui
ajoute tous les résultats d'un coup. Vous pouvez ensuite ajouter ou retirer des messages à la main.
Un message peut se trouver dans plusieurs dossiers. Le dossier conserve les messages qu'il a reçus
et retient la recherche qui l'a créé.

Cette page décrit les dossiers statiques, ceux que vous remplissez vous-même. Un
[dossier dynamique](/docs/sort-and-classify/dynamic-folders) est l'autre type de dossier. Il tire
ses messages d'une requête enregistrée, et l'application l'actualise quand les résultats ont pu
changer.

## Comment enregistrer une recherche dans un dossier ?

1. Lancez une recherche, par exemple `from:olivia` ou `label:Factures after:2026`.
2. Dans l'en-tête de la liste des messages, cliquez sur **Enregistrer dans un dossier** (l'icône de
   dossier avec une petite flèche).
3. Choisissez un dossier existant, ou choisissez **Nouveau dossier…** pour en créer un.

<!-- screenshot: save-to-folder.png -->

Avec **Nouveau dossier…**, la fenêtre propose un nom. Si la recherche se compose d'un seul terme
`label:`, `tag:` ou `folder:`, elle reprend ce nom. Pour toute autre recherche, elle reprend le texte
de la recherche. La fenêtre précise aussi combien de résultats seront ajoutés. Quand le
dossier est rempli, l'application affiche une notification avec son nom.

Le bouton ajoute tous les résultats de la recherche, jusqu'à 500 000 messages, même ceux que vous
n'avez pas fait défiler. Une recherche qui en renvoie davantage est refusée et rien n'est ajouté.
Le bouton n'apparaît que lorsqu'une recherche est active et renvoie au moins un résultat.

## Comment créer un dossier vide ?

Cliquez sur le bouton **+** de la section **Dossiers** de la barre latérale (son info-bulle indique
**Nouveau dossier**). La fenêtre **Nouveau dossier** s'ouvre avec le type **Statique** sélectionné.
Tapez le nom et cliquez sur **Créer**, ou appuyez sur `Échap` pour annuler. Un dossier créé ainsi ne
retient aucune recherche. Dans la même fenêtre, le type **Dynamique** crée plutôt un
[dossier dynamique](/docs/sort-and-classify/dynamic-folders) à partir d'une requête.

Les noms de dossier suivent les mêmes règles que les noms de tag :

- Un nom compte au plus 60 caractères.
- Un nom est unique dans sa boîte mail et la casse ne compte pas.
- Un nom ne contient ni guillemets ni caractères de contrôle.
- Un nom ne peut pas ressembler à l'identifiant d'un tag ou d'un dossier. L'application refuse par
  exemple `f_3a9c01`.

## Comment ajouter des messages à la main ?

Sélectionnez d'abord les messages, comme l'explique la page
[Sélectionner plusieurs messages](/docs/sort-and-classify/multiple-selection). Deux méthodes
permettent ensuite de les ranger :

- Faites un clic droit sur la sélection, ouvrez **Ajouter au dossier** et choisissez un dossier.
  L'élément **Nouveau dossier…**, en bas de ce sous-menu, crée un dossier qui contient la
  sélection. Les dossiers dynamiques apparaissent grisés dans ce sous-menu, car leur requête décide
  de leurs messages.
- Faites glisser la sélection sur un dossier de la barre latérale.

L'application confirme avec le nom du dossier et le nombre de messages ajoutés. Ajouter un message
qui se trouve déjà dans le dossier ne change rien.

## Comment retirer des messages d'un dossier ?

1. Cliquez sur le dossier dans la barre latérale, pour que la recherche contienne `folder:"Nom"`.
2. Sélectionnez les messages à retirer.
3. Faites un clic droit dessus et choisissez **Retirer du dossier « Nom »**.

Cet élément n'apparaît que si la recherche en cours contient ce dossier, et jamais pour un dossier
dynamique. Les messages restent dans la boîte mail et dans leurs autres dossiers.

## Comment ouvrir un dossier ?

Cliquez sur le dossier dans la section **Dossiers** de la barre latérale. La barre de recherche
contient alors `folder:"Nom"`. Un second clic sur le même dossier réaffiche tous les messages. Les
pastilles de dossier affichées sous l'objet, dans le volet de lecture, ouvrent elles aussi le
dossier.

<!-- screenshot: sidebar.png -->

L'opérateur `folder:` se combine avec tous les autres opérateurs :

| Recherche | Résultat |
|---|---|
| `folder:Voyages` | Messages du dossier Voyages |
| `folder:"Factures 2026" -tag:payée` | Messages du dossier qui ne portent pas le tag payée |
| `-folder:Voyages from:olivia` | Messages d'Olivia qui ne sont pas dans le dossier |
| `folder:Voyages has:attachment` | Messages du dossier qui ont une pièce jointe |

## Comment compléter un dossier avec les nouveaux résultats ?

Un dossier créé depuis une recherche retient cette recherche. Faites un clic droit sur le dossier
et choisissez **Relancer la recherche d'origine**. La liste affiche alors les résultats actuels de
la recherche et le dossier n'est pas modifié. Pour ajouter les nouveaux résultats, cliquez sur
**Enregistrer dans un dossier** et choisissez le même dossier. Les messages qui s'y trouvent déjà
n'y figurent qu'une fois.

> Remarque : Un dossier statique ne se met jamais à jour tout seul. C'est un ensemble fixe de
> messages, ce qui garde votre classement stable quand l'archive change. Choisissez un
> [dossier dynamique](/docs/sort-and-classify/dynamic-folders) si vous voulez que le dossier suive
> sa requête.

## Comment renommer, exporter ou supprimer un dossier ?

Faites un clic droit sur le dossier dans la barre latérale, ou cliquez sur son bouton **…**, qui
apparaît au survol de la ligne.

| Élément | Effet |
|---|---|
| **Renommer** | Le nom devient modifiable sur place. `Entrée` enregistre et `Échap` annule. |
| **Relancer la recherche d'origine** | La recherche enregistrée est relancée. L'élément n'apparaît que pour un dossier statique créé depuis une recherche. |
| **Exporter en .mbox…** | Les messages du dossier sont écrits dans un fichier `.mbox` que vous nommez dans la fenêtre d'enregistrement. |
| **Exporter en zip de .eml…** | Chaque message est écrit dans un fichier `.eml`, et le tout dans un fichier zip que vous nommez dans la fenêtre d'enregistrement. |
| **Supprimer…** | L'application demande une confirmation, puis supprime le dossier. Les messages restent dans la boîte mail. |

Renommer un dossier réécrit aussi les recherches enregistrées des autres dossiers qui le
mentionnent. La page [Exporter des messages](/docs/sort-and-classify/export-messages) décrit les
deux formats d'export et leurs limites.

## Où les dossiers sont-ils enregistrés ?

Les dossiers sont enregistrés dans le même fichier que les tags. Ce fichier s'appelle
`annotations/<identifiant de la boîte mail>.json` et se trouve dans le dossier de données de
l'application. Sur macOS, il s'agit de `~/Library/Application Support/com.mboxviewer.viewer/annotations/`.
Sur Windows, il s'agit de `%LOCALAPPDATA%\com.mboxviewer.viewer\annotations\`. La page
[Tags](/docs/sort-and-classify/tags) explique comment l'application les rattache à chaque message.

> Attention : Sauvegardez le dossier `annotations` si vos dossiers virtuels comptent pour vous.
> L'application sait reconstruire un index, mais elle ne peut pas reconstruire vos dossiers.
