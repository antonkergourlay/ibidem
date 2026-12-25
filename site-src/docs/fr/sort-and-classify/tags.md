---
title: Classer les messages avec des tags
description: Classez vos messages dans Mbox Viewer avec des tags de 16 couleurs, puis retrouvez-les d'un clic ou avec l'opérateur tag. Le fichier mbox reste intact.
section: sort-and-classify
order: 1
updated: 2026-12-06
related:
  - sort-and-classify/virtual-folders
  - sort-and-classify/multiple-selection
  - getting-started/keyboard-shortcuts
  - mcp/claude-desktop
  - command-line/tags-and-folders
screenshots:
  - file: tag-picker.png
    alt: Le sélecteur de tags est ouvert sous un message sélectionné et affiche un champ de filtre ainsi que les tags Client Atlas et To review.
    caption: La touche t ouvre le sélecteur de tags sur les messages sélectionnés.
  - file: context-menu.png
    alt: Le menu contextuel d'un message affiche le sous-menu Tags ouvert avec deux tags et l'élément New tag.
    caption: Le sous-menu Tags du menu contextuel affiche une case à cocher par tag.
  - file: sidebar.png
    alt: La barre latérale affiche les sections Mailboxes, Labels, Folders et Tags avec le nombre de messages à côté de chaque élément.
    caption: La section Tags de la barre latérale montre chaque tag avec sa couleur et son nombre de messages.
faq:
  - q: Qu'est-ce qu'un tag dans Mbox Viewer ?
    a: >-
      Un tag est un nom associé à une couleur, que vous posez sur des messages pour les classer. Un
      message peut porter plusieurs tags et chaque boîte mail possède sa propre liste. Le fichier
      mbox n'est jamais modifié.
  - q: Combien de couleurs sont proposées pour un tag ?
    a: >-
      La palette propose 16 couleurs qui vont de Rouge à Rose vif. Vous pouvez changer la couleur d'un tag
      à tout moment avec **Changer la couleur** dans son menu.
  - q: Comment afficher tous les messages qui portent un tag ?
    a: >-
      Cliquez sur le tag dans la section **Tags** de la barre latérale. L'application lance la
      recherche `tag:"Nom"` et affiche les messages correspondants. Vous pouvez aussi taper cet
      opérateur et le combiner avec n'importe quel autre.
  - q: Comment trouver les messages qui n'ont pas un tag donné ?
    a: >-
      Placez un signe moins devant l'opérateur. La recherche `-tag:"À revoir"` renvoie tous les
      messages qui ne portent pas ce tag.
  - q: Les tags sont-ils perdus quand je réindexe une boîte mail ?
    a: >-
      Non. Les tags sont enregistrés à part de l'index et rattachés à l'en-tête Message-ID de
      chaque message. Ils restent donc en place après une réindexation. Ils restent aussi en place
      quand le fichier change, par exemple quand de nouveaux messages arrivent avant les anciens.
  - q: Puis-je partager les mêmes tags entre plusieurs boîtes mail ?
    a: >-
      Non. Chaque boîte mail a ses propres tags, et un tag créé dans l'une n'apparaît pas dans les
      autres. Rien ne vous empêche de créer un tag du même nom dans chaque boîte mail.
  - q: Quels caractères un nom de tag peut-il contenir ?
    a: >-
      Un nom de tag peut contenir jusqu'à 60 caractères en comptant les espaces. Il ne peut contenir ni
      guillemets ni caractères de contrôle, et il doit être unique dans sa boîte mail sans tenir
      compte de la casse.
  - q: Que deviennent les messages quand je supprime un tag ?
    a: >-
      Les messages restent dans la boîte mail. Après votre confirmation, l'application retire le
      tag de tous les messages, et la fenêtre de confirmation indique combien de messages le
      portent.
  - q: Puis-je exporter mes tags ?
    a: >-
      Non, l'application ne propose pas d'export des tags, et un export de messages ne les contient
      pas. Ils sont enregistrés dans
      `annotations/<identifiant de la boîte mail>.json`, dans le dossier de données de
      l'application, et vous pouvez sauvegarder ce dossier.
  - q: Un agent IA peut-il ajouter des tags ?
    a: >-
      Oui, si vous l'y autorisez. Dans les **Paramètres**, la section **Serveur MCP (agents IA)**
      contient l'option **Autoriser les modifications des tags et des dossiers**. L'agent ne peut
      étiqueter des messages que lorsque cette option est cochée.
  - q: Puis-je poser des tags depuis un script ?
    a: >-
      Oui. La commande `--create-tag` crée un tag, et `--add-tag` le pose sur les messages qui
      correspondent à `--query`, sur une liste d'identifiants `--ids` ou sur les messages d'un
      dossier `--folder`. Lancez d'abord la commande avec `--dry-run` pour voir combien de messages
      correspondent. Ces commandes fonctionnent pendant que l'application est ouverte, qui affiche
      le changement à sa lecture suivante.
---

Un tag est une étiquette de couleur que vous posez sur des messages pour les classer sans toucher
au fichier mbox. Chaque tag a un nom et l'une des 16 couleurs de la palette, et un message peut en
porter plusieurs. Vous créez et appliquez les tags depuis la barre latérale, le menu contextuel
d'un message, le sélecteur de tags (touche `t`) ou le volet de lecture. Un clic sur un tag dans la
barre latérale affiche tous les messages qui le portent.

## Comment créer un tag ?

Quatre endroits permettent de créer un tag, et le résultat est le même dans tous les cas.

| Où | Ce que vous faites |
|---|---|
| Barre latérale | Cliquez sur le bouton **+** de la section **Tags** (son info-bulle indique **Nouveau tag**). Tapez le nom, choisissez une couleur dans la grille et appuyez sur `Entrée`. |
| Menu contextuel | Faites un clic droit sur un message, ouvrez **Tags** et choisissez **Nouveau tag…**. La fenêtre **Nouveau tag** demande un nom et une couleur, puis applique le tag aux messages sélectionnés. |
| Sélecteur de tags | Sélectionnez des messages et appuyez sur `t`. Tapez un nom qui n'existe pas encore et choisissez **Créer le tag « Nom »**. |
| Volet de lecture | Cliquez sur **Ajouter un tag** sous l'objet, puis tapez le nouveau nom dans le sélecteur. |

Le sélecteur donne à un nouveau tag la première couleur qu'aucun autre tag n'utilise. Vous pourrez
la changer ensuite.

Les noms obéissent à trois règles :

- Un nom compte au plus 60 caractères.
- Un nom est unique dans sa boîte mail et la casse ne compte pas. « Atlas » et « atlas » entrent
  donc en conflit.
- Un nom ne contient ni guillemets ni caractères de contrôle. Ainsi, `tag:"Nom"` reste toujours
  une recherche valide.

Vous pouvez créer des tags pendant la toute première indexation d'une boîte mail. Pour les
appliquer, il faut attendre que la boîte mail soit prête.

## Comment étiqueter des messages ?

1. Sélectionnez un message. Pour en sélectionner plusieurs, maintenez `⌘` ou `Ctrl` en cliquant,
   comme l'explique la page [Sélectionner plusieurs messages](/docs/sort-and-classify/multiple-selection).
2. Appuyez sur `t`, ou faites un clic droit sur la sélection et ouvrez **Tags**.
3. Cochez chaque tag voulu. Le menu reste ouvert, ce qui permet d'en cocher plusieurs à la suite.

<!-- screenshot: tag-picker.png -->

Le sélecteur de tags contient un champ **Rechercher ou créer un tag**. Tapez quelques lettres pour
filtrer la liste, déplacez-vous avec les flèches et appuyez sur `Entrée` pour cocher ou décocher le
tag en surbrillance. `Échap` ferme le sélecteur.

Quand une partie seulement des messages sélectionnés porte un tag, sa case affiche un tiret. Le
choisir ajoute alors le tag à tous les messages sélectionnés.

Vous pouvez aussi faire glisser des messages sur un tag de la barre latérale. L'application
applique le tag et affiche une confirmation avec le nom du tag et le nombre de messages.

<!-- screenshot: context-menu.png -->

## Comment retirer un tag d'un message ?

Décochez le tag dans le sous-menu **Tags** ou dans le sélecteur. Dans le volet de lecture, chaque
tag apparaît sous l'objet sous forme de pastille colorée. Cliquez sur la petite croix d'une
pastille pour retirer ce tag du message.

## Comment retrouver les messages étiquetés ?

Cliquez sur un tag dans la section **Tags** de la barre latérale. La barre de recherche contient
alors `tag:"Nom"` et la liste n'affiche que les messages qui portent ce tag. Un second clic sur le
même tag réaffiche tous les messages.

Pour combiner plusieurs éléments, maintenez `⌘` sur macOS, `Ctrl` sur Windows ou `Maj` pendant le
clic. L'application ajoute l'élément à la recherche en cours, et un message doit alors satisfaire
tous les critères. Vous pouvez aussi taper l'opérateur vous-même :

| Recherche | Résultat |
|---|---|
| `tag:"Client Atlas"` | Messages qui portent le tag Client Atlas |
| `-tag:"À revoir"` | Messages qui ne portent pas le tag À revoir |
| `tag:"Client Atlas" has:attachment` | Messages étiquetés qui ont une pièce jointe |
| `tag:"Client Atlas" tag:"À revoir"` | Messages qui portent les deux tags |
| `tag:Factures OR tag:Reçus` | Messages qui portent l'un ou l'autre tag |

Un nom qui contient une espace doit être placé entre guillemets droits. Si aucun tag ne porte le
nom tapé, l'application affiche l'avertissement « Tag inconnu » et la recherche ne renvoie aucun
message.

Dans la liste des messages, chaque ligne affiche jusqu'à 3 points de couleur pour ses tags. Un
« +n » suit ces points quand le message en porte davantage.

<!-- screenshot: sidebar.png -->

## Comment renommer, recolorer ou supprimer un tag ?

Faites un clic droit sur le tag dans la barre latérale, ou cliquez sur son bouton **…**, qui
apparaît au survol de la ligne. Le menu propose trois éléments :

| Élément | Effet |
|---|---|
| **Renommer** | Le nom devient modifiable sur place. `Entrée` enregistre et `Échap` annule. |
| **Changer la couleur** | La grille des 16 couleurs s'ouvre et la couleur actuelle y est cochée. |
| **Supprimer…** | L'application demande une confirmation, puis retire le tag de tous les messages. |

Renommer un tag met aussi à jour la recherche enregistrée de chaque dossier virtuel qui le
mentionne. **Relancer la recherche d'origine** continue donc de fonctionner. Supprimer un tag ne
supprime aucun message.

## Où les tags sont-ils enregistrés ?

Les tags sont enregistrés hors du fichier mbox et hors de l'index, dans un fichier JSON par boîte
mail :

| Système | Dossier |
|---|---|
| macOS | `~/Library/Application Support/com.mboxviewer.viewer/annotations/` |
| Windows | `%LOCALAPPDATA%\com.mboxviewer.viewer\annotations\` |

L'application reconnaît un message à son en-tête Message-ID. Un message qui n'en a pas reçoit à la
place une empreinte calculée sur son contenu. Les tags restent donc attachés aux messages après une
réindexation, un déplacement ou un changement de nom du fichier. Deux messages qui partagent le même Message-ID
partagent aussi leurs tags.

> Attention : L'index peut toujours être reconstruit, mais le dossier `annotations` ne le peut
> pas. Sauvegardez-le si vos tags comptent pour vous.

Quand vous retirez une boîte mail de la barre latérale, l'application met ses tags de côté dans
`annotations/removed/`. Ils reviennent si vous rouvrez le même fichier.
