---
title: Libellés Gmail et libellés système
description: Cherchez les libellés Gmail d'un export Google Takeout avec les opérateurs label, is et in, ou filtrez-les depuis la section Libellés de la barre latérale.
section: search
order: 4
updated: 2026-12-02
related:
  - search/operators
  - search/search-basics
  - search/save-a-search-as-a-folder
screenshots:
  - file: sidebar.png
    alt: Barre latérale de l'interface anglaise avec la boîte mail All mail, la section Labels d'Inbox à Recruiting, un dossier Trips et deux tags
    caption: La section des libellés montre d'abord les libellés système. Vos propres libellés suivent par ordre alphabétique.
faq:
  - q: Mbox Viewer conserve-t-il mes libellés Gmail ?
    a: >-
      Oui. Un export Google Takeout écrit les libellés de chaque message dans un en-tête
      `X-Gmail-Labels`, que Mbox Viewer indexe. Ils apparaissent dans la section **Libellés** de la
      barre latérale et se cherchent avec `label:`.
  - q: Pourquoi mon fichier Thunderbird ou Apple Mail n'a-t-il pas de section Libellés ?
    a: >-
      Ces exports ne contiennent pas d'en-tête `X-Gmail-Labels`, donc la boîte mail n'a aucun
      libellé à afficher. Cherchez plutôt par expéditeur, objet, date ou texte, et regroupez les
      messages avec des tags ou des dossiers virtuels.
  - q: Comment chercher un libellé dont le nom contient un espace ?
    a: >-
      Mettez le nom entre guillemets. La requête `label:"Category Promotions"` trouve ce libellé.
      Vous pouvez aussi remplacer les espaces par des tirets et taper
      `label:category-promotions`.
  - q: Comment chercher un libellé imbriqué comme Projets/Atlas ?
    a: >-
      Tapez `label:Projets/Atlas` ou `label:projets-atlas`. Pour inclure tous les libellés rangés
      sous Projets, tapez `label:projets*`.
  - q: La requête label:Projets trouve-t-elle aussi Projets/Atlas ?
    a: >-
      Non. `label:` porte sur le libellé entier, donc `label:Projets` ne trouve que les messages
      libellés « Projets ». Ajoutez une étoile, comme dans `label:projets*`, pour trouver tous les
      libellés qui commencent par ce nom.
  - q: Mon compte Gmail était en français. La requête is:unread fonctionne-t-elle quand même ?
    a: >-
      Oui. `is:` et `in:` reconnaissent les noms anglais et français des libellés système de
      Gmail. Par exemple, `in:sent` trouve les messages libellés « Sent », « Envoyés » ou
      « Messages envoyés ».
  - q: Pourquoi le libellé Opened n'apparaît-il pas dans la barre latérale ?
    a: >-
      Mbox Viewer masque « Opened », car Gmail s'en sert comme d'un marqueur technique. Vous pouvez
      quand même le chercher avec `label:Opened`.
  - q: Comment afficher les messages de deux libellés à la fois ?
    a: >-
      Cliquez sur le premier libellé, puis maintenez `⌘` sur macOS ou `Ctrl` sur Windows et
      cliquez sur le second. La liste affiche alors les messages qui portent les deux libellés.
      Pour obtenir les messages qui portent l'un ou l'autre, tapez
      `label:Famille OR label:Recrutement`.
  - q: Peut-on créer ou renommer un libellé Gmail dans Mbox Viewer ?
    a: >-
      Non. Les libellés viennent du fichier mbox, que Mbox Viewer ne modifie jamais. Marquez
      vous-même les messages avec un tag, puis cherchez-le avec `tag:"Nom"`.
---

Mbox Viewer lit les libellés Gmail enregistrés dans un fichier mbox issu de Google Takeout. Il les
liste dans la section **Libellés** de la barre latérale avec le nombre de messages de chacun, et
vous les cherchez avec `label:`, `is:` et `in:`. La comparaison ignore la casse et les accents et
porte toujours sur le libellé entier. Les fichiers exportés de Thunderbird ou d'Apple Mail n'ont
pas de libellés, et la section n'apparaît pas pour eux.

<!-- screenshot: sidebar.png -->

## D'où viennent les libellés ?

Google Takeout écrit les libellés de chaque message dans un en-tête nommé `X-Gmail-Labels` et les
sépare par des virgules. Mbox Viewer lit cet en-tête pendant l'indexation et garde chaque libellé
tel qu'il est écrit. Les majuscules sont conservées. Les libellés comprennent ceux que vous avez
créés dans Gmail, comme « Projets/Atlas », et ceux que Gmail pose lui-même, comme « Inbox »,
« Sent » ou « Category Promotions ».

Les libellés font partie du fichier mbox. Mbox Viewer ouvre ce fichier en lecture seule, donc vous
ne pouvez ni renommer, ni ajouter, ni retirer un libellé dans l'application. Pour vos propres
marques, utilisez les [tags](/docs/sort-and-classify/tags).

## Comment filtrer par libellé depuis la barre latérale ?

- Un clic sur un libellé n'affiche que les messages qui le portent. La barre de recherche montre
  alors la requête `label:` correspondante.
- Un second clic sur le même libellé efface le filtre quand ce libellé forme toute la requête, et
  tous les messages réapparaissent.
- `⌘`+clic sur macOS, `Ctrl`+clic sur Windows ou `Maj`+clic ajoute un libellé à la requête en
  cours, ou l'en retire s'il y figure déjà. Tous les libellés sélectionnés doivent correspondre.

Les mêmes clics fonctionnent sur les tags et les dossiers virtuels, et vous pouvez les combiner.
Un libellé et un tag sélectionnés ensemble affichent les messages qui portent les deux.

## Comment écrire une requête de libellé ?

| Requête | Trouve |
|---|---|
| `label:Factures` | les messages libellés « Factures » |
| `label:"Category Promotions"` | un libellé dont le nom contient un espace |
| `label:category-promotions` | le même libellé, écrit avec des tirets |
| `label:Projets/Atlas` | le libellé imbriqué « Projets/Atlas » |
| `label:projets-atlas` | le même libellé imbriqué, écrit avec des tirets |
| `label:projets*` | tous les libellés dont le nom commence par « projets » |
| `-label:Factures` | les messages qui ne portent pas le libellé « Factures » |

`label:` porte sur le libellé entier, et `label:Projets` ne trouve pas « Projets/Atlas ». La forme
avec tirets remplace chaque suite d'espaces, de barres obliques ou d'autres signes par un seul
tiret. Gmail écrit les libellés de la même façon dans sa propre recherche. La casse et les accents
sont ignorés dans les deux formes.

## Quels libellés système peut-on chercher avec `is:` et `in:` ?

`is:` et `in:` sont des raccourcis pour les libellés que Gmail pose lui-même. Ils reconnaissent les
noms anglais et français, car Takeout écrit les libellés dans la langue du compte.

| Requête | Noms de libellé reconnus |
|---|---|
| `is:unread` | Unread, Non lus |
| `is:read` | les messages qui n'ont ni Unread ni Non lus |
| `is:starred` | Starred, Suivis |
| `is:important` | Important |
| `in:inbox` | Inbox, Boîte de réception |
| `in:sent` | Sent, Envoyés, Messages envoyés |
| `in:drafts` | Drafts, Draft, Brouillons |
| `in:spam` | Spam |
| `in:trash` | Trash, Corbeille |
| `in:anywhere` | tous les messages |

`in:` suivi d'un autre nom fonctionne comme `label:`. La requête `in:Factures` donne le même
résultat que `label:Factures`. Une valeur de `is:` absente du tableau, comme `is:archived`, est
ignorée avec un avertissement qui commence par « Valeur non prise en charge ».

> Remarque : Mbox Viewer cherche par défaut dans le spam et la corbeille, ce que Gmail ne fait
> pas. Ajoutez `-in:spam -in:trash` à une requête pour les écarter.

## Pourquoi certains libellés s'affichent-ils autrement dans la liste ?

La barre latérale présente d'abord les libellés système dans un ordre fixe. Inbox vient en tête,
suivie de Starred, Important, Sent, Drafts, Unread, Spam et Trash. Vos propres libellés suivent
par ordre alphabétique.

Dans la liste des messages et le volet de lecture, des pastilles de couleur montrent vos propres
libellés et la plupart des catégories Gmail. L'application n'y affiche ni les libellés système,
ni « Archived », ni « Category Personal ». Le libellé « Opened » est un marqueur technique que
l'application masque partout, mais `label:Opened` le trouve quand même.

## Peut-on enregistrer une vue par libellé ?

Oui. Lancez la requête de libellé, puis utilisez **Enregistrer dans un dossier** au-dessus de la
liste. La page [Enregistrer une recherche dans un dossier](/docs/search/save-a-search-as-a-folder)
décrit les étapes. Quand la requête se résume à un seul terme `label:`, l'application propose le
nom du libellé comme nom de dossier.
