---
title: Enregistrer une recherche dans un dossier
description: Enregistrez les résultats d'une recherche dans un dossier virtuel. Une recherche ajoute jusqu'à 500 000 messages et le dossier garde sa requête.
section: search
order: 5
updated: 2026-12-03
related:
  - sort-and-classify/virtual-folders
  - sort-and-classify/dynamic-folders
  - search/operators
  - search/search-basics
  - search/labels
screenshots:
  - file: save-to-folder.png
    alt: Menu Save to folder de l'interface anglaise, ouvert au-dessus des résultats de from:olivia, avec le dossier existant Trips et l'entrée New folder
    caption: Après une recherche sur from:olivia, le menu propose le dossier Trips et la création d'un nouveau dossier.
faq:
  - q: Comment enregistrer une recherche dans Mbox Viewer ?
    a: >-
      Lancez la recherche, cliquez sur **Enregistrer dans un dossier** au-dessus de la liste et
      choisissez un dossier ou **Nouveau dossier…**. L'application ajoute tous les résultats au
      dossier. Ceux que la liste n'a pas encore chargés en font partie.
  - q: Le dossier se met-il à jour quand de nouveaux messages correspondent à la requête ?
    a: >-
      Pas un dossier statique. Il contient les messages qui correspondaient au moment de
      l'enregistrement : relancez la recherche et enregistrez-la dans le même dossier pour ajouter
      les nouveaux résultats. Choisissez plutôt **Enregistrer la recherche comme dossier dynamique…** si vous
      voulez que le dossier suive la requête.
  - q: Combien de messages une recherche peut-elle ajouter à un dossier ?
    a: >-
      Une recherche peut ajouter jusqu'à 500 000 messages à la fois. Au-delà, l'application affiche
      « Trop de résultats » avec le nombre exact et n'ajoute rien. Affinez alors la requête et
      enregistrez-la en plusieurs parties.
  - q: Pourquoi le bouton Enregistrer dans un dossier n'apparaît-il pas ?
    a: >-
      Le bouton n'apparaît que lorsqu'une recherche est active, terminée et qu'elle a renvoyé au
      moins un résultat. Une barre de recherche vide liste tous les messages et n'affiche pas ce
      bouton.
  - q: Peut-on relancer la recherche d'origine d'un dossier ?
    a: >-
      Oui, si le dossier a été créé à partir d'une recherche. Faites un clic droit sur le dossier
      dans la barre latérale et choisissez **Relancer la recherche d'origine**. La liste affiche
      alors les résultats actuels de la requête qui a créé le dossier.
  - q: Enregistrer une recherche modifie-t-il mon fichier mbox ?
    a: >-
      Non. L'application range les dossiers dans `annotations/<id de la boîte mail>.json`. Ce
      fichier se trouve dans son propre dossier de données et reste distinct du fichier mbox, qui
      est ouvert en lecture seule et n'est jamais modifié.
  - q: Un message peut-il appartenir à plusieurs dossiers ?
    a: >-
      Oui. Un message peut appartenir à autant de dossiers que vous le souhaitez. Enregistrer une
      recherche dans un second dossier ne change rien au premier.
  - q: Comment afficher les messages d'un dossier enregistré ?
    a: >-
      Cliquez sur le dossier sous **Dossiers** dans la barre latérale. La barre de recherche affiche
      alors `folder:"Nom"`, et vous pouvez y ajouter d'autres opérateurs. La requête
      `folder:Voyages has:attachment` liste les messages de Voyages qui ont des pièces jointes.
  - q: Peut-on enregistrer une recherche qui utilise des tags ou d'autres dossiers ?
    a: >-
      Oui. Une requête avec `tag:` ou `folder:` s'enregistre comme les autres.
      `folder:Factures -tag:payée` enregistre les factures qui ne portent pas encore le tag
      « payée ».
---

Une recherche devient un dossier virtuel en deux clics dans Mbox Viewer. Lancez la recherche,
cliquez sur **Enregistrer dans un dossier** au-dessus des résultats et choisissez un dossier ou
**Nouveau dossier…**. L'application ajoute tous les résultats au dossier. Une seule recherche peut
ajouter jusqu'à 500 000 messages, et le nouveau dossier retient la requête qui l'a créé. Le
dossier reste une liste fixe de messages : ceux qui correspondront plus tard n'y entrent pas
d'eux-mêmes. Pour garder la requête elle-même, choisissez **Enregistrer la recherche comme dossier dynamique…**
dans le même menu.

<!-- screenshot: save-to-folder.png -->

## Comment enregistrer une recherche dans un nouveau dossier ?

1. Tapez une requête comme `from:olivia` dans la barre de recherche et attendez les résultats.
2. Cliquez sur **Enregistrer dans un dossier**. Ce bouton se trouve en haut de la liste à côté de
   **Trier par** et porte une icône de dossier et une petite flèche.
3. Choisissez **Nouveau dossier…** en bas du menu.
4. Vérifiez le nom proposé dans le champ **Nom** et cliquez sur **Créer**.

La fenêtre **Nouveau dossier** indique combien de messages elle va ajouter. Pour deux résultats,
elle annonce que les 2 résultats de « from:olivia » y seront ajoutés. Une fois le dossier créé,
l'application affiche « Résultats de la recherche enregistrés dans “from:olivia” ».

Le nom proposé reprend la requête telle quelle, mais l'application en retire les guillemets. Quand
la requête se limite à un seul terme `label:`, `tag:` ou `folder:`, l'application propose la
valeur à la place, si bien que `label:"Recruiting"` donne « Recruiting ».

## Comment ajouter une recherche à un dossier existant ?

Lancez la recherche, cliquez sur **Enregistrer dans un dossier** et choisissez le dossier par son
nom dans le menu. Le menu présente tous les dossiers de la boîte mail par ordre alphabétique. Les
messages déjà présents dans le dossier ne sont pas ajoutés une seconde fois.

Ajouter une recherche à un dossier existant ne modifie pas la requête enregistrée avec ce dossier.
Le dossier garde la requête qui a servi à le créer.

## Le dossier se met-il à jour tout seul ?

Pas un dossier statique. C'est une liste de messages, qui ne se comporte pas comme une requête
enregistrée. Quand vous ouvrez un export plus récent de la même boîte mail, les nouveaux messages
qui correspondent à la requête n'y sont pas ajoutés d'eux-mêmes.

Pour mettre à jour un dossier créé à partir d'une recherche, faites un clic droit dessus dans la
barre latérale et choisissez **Relancer la recherche d'origine**. Enregistrez ensuite les
résultats dans le même dossier. La page [Dossiers virtuels](/docs/sort-and-classify/virtual-folders)
décrit les autres façons d'ajouter des messages à un dossier ou de les en retirer.

Pour obtenir un dossier qui suit la requête, choisissez **Enregistrer la recherche comme dossier dynamique…**
dans le menu **Enregistrer dans un dossier**. Un
[dossier dynamique](/docs/sort-and-classify/dynamic-folders) retient la requête et la relance après
une réindexation de la boîte mail ou une modification des tags ou des dossiers.

## Quelles sont les limites ?

| Élément | Limite |
|---|---|
| Messages ajoutés par une recherche | 500 000 |
| Longueur du nom de dossier | 60 caractères |
| Noms de dossier | uniques dans une boîte mail, majuscules et minuscules confondues |
| Caractères refusés dans un nom | guillemets et caractères de contrôle |

Quand une recherche renvoie plus de 500 000 messages, l'application affiche l'erreur
« Trop de résultats (612 000) pour un dossier (max 500 000) » avec le nombre réel et n'ajoute
rien. Découpez la requête, par exemple par année avec `after:` et `before:`, et enregistrez chaque
partie dans le même dossier.

## Comment ouvrir un dossier enregistré ?

Cliquez sur le dossier sous **Dossiers** dans la barre latérale. La barre de recherche affiche
`folder:"Nom"` et la liste montre les messages du dossier. Vous pouvez ajouter des opérateurs à la
suite pour chercher à l'intérieur du dossier.

| Requête | Affiche |
|---|---|
| `folder:Voyages` | les messages du dossier Voyages |
| `folder:Voyages has:attachment` | les messages de Voyages qui ont des pièces jointes |
| `-folder:Voyages` | les messages qui ne sont pas dans Voyages |
| `folder:Voyages tag:"À relire"` | les messages de Voyages qui portent le tag À relire |

Un nom de dossier qui contient un espace se met entre guillemets. Tapez `folder:"Impôts 2025"`
pour un dossier nommé Impôts 2025. Quand vous renommez un dossier, l'application réécrit aussi les
requêtes de dossier enregistrées qui mentionnent l'ancien nom.

## Où les dossiers enregistrés sont-ils stockés ?

Les dossiers et les tags sont stockés hors du fichier mbox et hors de l'index. Ils se trouvent dans
le dossier `annotations` des données de l'application.

| Système | Emplacement |
|---|---|
| macOS | `~/Library/Application Support/com.mboxviewer.viewer/annotations/` |
| Windows | `%LOCALAPPDATA%\com.mboxviewer.viewer\annotations\` |

Chaque message est identifié par son en-tête Message-ID, ou par une empreinte de son contenu s'il
n'en a pas, ce qui permet aux dossiers de survivre à une réindexation du fichier. Sauvegardez le
dossier `annotations` si vos dossiers comptent pour vous, car l'application ne peut pas les
reconstruire à partir du fichier mbox.
