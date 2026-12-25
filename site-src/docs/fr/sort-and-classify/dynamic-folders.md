---
title: Dossiers dynamiques
description: Un dossier dynamique de Mbox Viewer est une recherche enregistrée. Il suit sa requête et se met à jour après une réindexation ou un changement de ses tags.
section: sort-and-classify
order: 3
updated: 2026-12-06
published: 2026-12-03
related:
  - sort-and-classify/virtual-folders
  - search/save-a-search-as-a-folder
  - sort-and-classify/export-messages
  - search/operators
  - command-line/tags-and-folders
screenshots:
  - file: edit-query-dialog.png
    alt: >-
      La fenêtre de modification de la requête du dossier Atlas files (interface en anglais)
      contient une requête sur le libellé Projects/Atlas et l'expéditrice Olivia. Sous le champ, une
      ligne indique que deux messages correspondent.
    caption: >-
      Le nombre affiché sous la requête suit chaque modification, si bien que vous connaissez la
      taille du dossier avant de l'enregistrer.
  - file: dynamic-folder-row.png
    alt: >-
      La barre latérale de Mbox Viewer (interface en anglais) liste le dossier dynamique Atlas files
      au-dessus du dossier statique Trips. Le pointeur survole la ligne Atlas files, qui montre son
      bouton d'actualisation et son bouton de menu.
    caption: >-
      Un dossier dynamique a sa propre icône, et son bouton d'actualisation apparaît quand le
      pointeur survole sa ligne.
  - file: folder-context-menu.png
    alt: >-
      Le menu contextuel du dossier dynamique Atlas files est ouvert dans la barre latérale
      (interface en anglais). Il propose Refresh, Edit query… et Rename en haut, les deux entrées
      d'export au milieu et Delete… en bas.
    caption: >-
      Un clic droit sur un dossier dynamique ouvre le menu que décrit le tableau ci-dessus.
faq:
  - q: Qu'est-ce qu'un dossier dynamique ?
    a: >-
      Un dossier dynamique est un dossier virtuel défini par une requête de recherche. Il contient
      les résultats de cette requête lors de sa dernière actualisation, et l'application
      l'actualise quand ces résultats ont pu changer.
  - q: Quelle différence entre un dossier dynamique et un dossier statique ?
    a: >-
      Vous remplissez un dossier statique à la main, et il ne change jamais tout seul. Un dossier
      dynamique tire ses messages de sa requête : pour changer son contenu, vous modifiez la
      requête au lieu d'ajouter ou de retirer des messages.
  - q: Un dossier dynamique s'actualise-t-il à intervalles réguliers ?
    a: >-
      Non. Les résultats d'une requête ne changent qu'après une réindexation de la boîte mail ou
      une modification des tags ou des dossiers que nomme la requête. L'application surveille ces
      événements au lieu de relancer la recherche toutes les quelques minutes.
  - q: Comment actualiser un dossier dynamique à la main ?
    a: >-
      Cliquez sur le bouton d'actualisation de sa ligne dans la barre latérale, ou faites un clic
      droit dessus et choisissez **Actualiser**. Une actualisation manuelle relance toujours la
      requête, même quand rien ne semble avoir changé.
  - q: Pourquoi ne puis-je pas déposer de messages sur un dossier dynamique ?
    a: >-
      C'est la requête qui décide du contenu d'un dossier dynamique. L'application refuse donc le
      dépôt sur ce dossier. Dans **Ajouter au dossier**, un dossier dynamique apparaît grisé avec
      une explication. Modifiez la requête avec **Modifier la requête…** pour changer son contenu.
  - q: Combien de messages un dossier dynamique peut-il contenir ?
    a: >-
      Un dossier dynamique contient jusqu'à 500 000 messages. Quand sa requête en renvoie
      davantage, l'actualisation échoue avec « Trop de résultats » et le dossier garde les messages
      de sa dernière actualisation réussie.
  - q: Un dossier dynamique peut-il utiliser un autre dossier dans sa requête ?
    a: >-
      Oui. Une requête comme `folder:Factures -tag:payée` fonctionne, et l'application actualise
      d'abord les dossiers dont elle dépend. Une requête ne peut pas nommer son propre dossier, et
      deux dossiers dynamiques ne peuvent pas dépendre l'un de l'autre.
  - q: Pourquoi un dossier dynamique affiche-t-il une icône d'avertissement ?
    a: >-
      Sa dernière actualisation a échoué, ou son contenu n'est peut-être plus à jour. L'info-bulle
      de l'icône donne la raison, par exemple une requête qui renvoie trop de résultats, et
      **Actualiser** relance la requête.
  - q: Une requête avec newer_than se met-elle à jour chaque jour ?
    a: >-
      Non. L'application évalue `newer_than:` et `older_than:` à chaque actualisation, et le temps
      qui passe n'en déclenche aucune. Cliquez sur le bouton d'actualisation quand vous voulez que
      le dossier suive la date.
  - q: Un agent IA ou la ligne de commande voient-ils les dossiers dynamiques ?
    a: >-
      Oui. L'outil MCP `list_tags_and_folders`, la ressource `mbox://<id de la boîte>/folders` et la
      commande `--tags-and-folders` donnent le type et la requête de chaque dossier. Ils lisent les
      messages enregistrés lors de la dernière actualisation. Le serveur MCP n'actualise jamais un
      dossier, et la ligne de commande n'en actualise un que si vous lancez `--refresh-folders` ou
      si vous modifiez ce dossier avec elle.
  - q: Puis-je créer un dossier dynamique en ligne de commande ?
    a: >-
      Oui. Lancez `mbox-viewer --create-dynamic-folder "All mail" Factures --query
      'subject:facture'`. La commande `--set-folder-query` change la requête, et `--refresh-folders`
      actualise les dossiers périmés. Ces commandes fonctionnent pendant que
      l'application est ouverte.
---

Un dossier dynamique est un dossier virtuel dont le contenu vient d'une recherche enregistrée.
Vous lui donnez un nom et une requête, par exemple `from:olivia has:attachment`, et le dossier
contient tous les messages qui correspondent à cette requête. L'application relance la requête
quand les résultats ont pu changer, c'est-à-dire après une réindexation de la boîte mail ou après
une modification d'un tag ou d'un dossier que nomme la requête. Vous pouvez aussi l'actualiser à la
main à tout moment. Les dossiers dynamiques demandent Mbox Viewer 0.7.0 ou une version ultérieure.

## Quelle différence avec un dossier statique ?

Chaque dossier d'une boîte mail est d'un des deux types. Les dossiers créés avant la version 0.7.0
sont des dossiers statiques.

| | Dossier statique | Dossier dynamique |
|---|---|---|
| Ce qui décide de son contenu | Vous, avec **Enregistrer dans un dossier**, le glisser-déposer ou **Ajouter au dossier** | Sa requête |
| Change tout seul | Jamais | Après une réindexation ou une modification des tags ou des dossiers que nomme sa requête |
| Ajout ou retrait de messages à la main | Oui | Non : modifiez la requête |
| Icône dans la barre latérale | L'icône de dossier | L'icône de dossier dynamique, avec un bouton d'actualisation sur la ligne |
| Fonctionne dans une recherche `folder:"Nom"` | Oui | Oui |
| Peut être renommé, exporté et supprimé | Oui | Oui |

Les deux types sont enregistrés de la même façon. L'application enregistre les messages d'un
dossier dynamique à chaque actualisation : `folder:"Nom"`, les nombres de la barre latérale, le
serveur MCP et la ligne de commande fonctionnent donc sur lui exactement comme sur un dossier
statique. La page [Dossiers virtuels](/docs/sort-and-classify/virtual-folders) décrit les dossiers
statiques.

## Comment créer un dossier dynamique ?

Vous pouvez partir de la barre latérale, avec ou sans recherche :

1. Cliquez sur le bouton **+** à côté de **Dossiers** dans la barre latérale.
2. Tapez le nom du dossier.
3. Passez le type de **Statique** à **Dynamique**.
4. Tapez la requête. `label:Factures -tag:payée` en est un exemple. La fenêtre compte les
   messages correspondants pendant la saisie.
5. Cliquez sur **Créer**.

Vous pouvez aussi partir d'une recherche :

1. Tapez une requête dans la barre de recherche et attendez les résultats.
2. Cliquez sur **Enregistrer dans un dossier** dans l'en-tête de la liste des messages.
3. Choisissez **Enregistrer la recherche comme dossier dynamique…**.
4. Vérifiez le nom proposé, puis cliquez sur **Créer**.

Dans les deux cas, l'application crée le dossier, lance la requête une fois et range ses résultats
dans le dossier. La boîte mail doit être prête, c'est-à-dire que son indexation doit être terminée.
Le dossier apparaît ensuite sous **Dossiers** dans la barre latérale et affiche son nombre de
messages. **Enregistrer dans un dossier** › **Nouveau dossier…** ouvre la même fenêtre que le
bouton **+**, avec la requête de la recherche déjà remplie.

## Comment modifier la requête ?

1. Faites un clic droit sur le dossier dynamique dans la barre latérale, ou cliquez sur son
   bouton **…**.
2. Choisissez **Modifier la requête…**.
3. Modifiez la requête. La fenêtre compte les messages correspondants pendant la saisie.
4. Cliquez sur **Enregistrer**.

L'application actualise aussitôt le dossier avec la nouvelle requête. La requête accepte tous les
opérateurs de la barre de recherche, et la [liste des opérateurs](/docs/search/operators) les
décrit. Elle suit trois règles :

- La requête ne peut pas nommer le dossier lui-même, ni avec `folder:"Son nom"` ni par son
  identifiant. L'application la refuse avec un message qui nomme le dossier.
- Une requête peut nommer d'autres dossiers, statiques ou dynamiques. Quand deux dossiers
  dynamiques dépendraient l'un de l'autre, directement ou par une chaîne, l'application refuse la
  requête et nomme un dossier de la boucle. Un changement de nom qui fermerait une telle boucle
  est refusé de la même façon.
- La requête ne peut pas être vide, elle compte au plus 2 000 caractères, et elle peut renvoyer au
  plus 500 000 messages. Une requête qui en trouve davantage est refusée : le dossier n'est alors
  ni créé ni modifié.

Quand la requête nomme le dossier lui-même, la fenêtre affiche le refus à la place du nombre de
messages, et le bouton **Enregistrer** ou **Créer** reste désactivé.

<!-- screenshot: edit-query-dialog.png -->

## Quand un dossier dynamique s'actualise-t-il ?

Un dossier dynamique ne s'actualise que lorsque ses résultats ont pu changer. À chaque
actualisation, l'application note avec le dossier la génération de l'index, qui change quand la
boîte mail est réindexée. Elle note aussi les tags et les dossiers que nomment les termes `tag:` et
`folder:` de la requête, ainsi que l'heure de l'actualisation.

Quand vous sélectionnez une boîte mail, après une réindexation et après chaque modification d'un
tag ou d'un dossier, l'application compare chaque dossier dynamique avec ce qu'elle a noté. Un
dossier dont les entrées ont changé est périmé, et l'application relance sa requête. Les autres
dossiers gardent leurs messages, et aucune recherche n'est lancée. La propre actualisation d'un
dossier ne le rend jamais périmé.

Ces événements rendent un dossier dynamique périmé :

- la boîte mail est réindexée, par exemple après **Index à reconstruire** ou après une
  modification du fichier ;
- un tag ou un dossier que nomme la requête gagne ou perd des messages, par exemple quand vous
  posez ce tag sur un message ;
- un terme `tag:` ou `folder:` de la requête désigne désormais un autre tag ou un autre dossier,
  parce que l'un d'eux a été créé, renommé ou supprimé.

Les autres modifications ne touchent pas le dossier. Une requête comme `tag:Travail` reste à jour
quand vous posez un autre tag sur un message ou créez un dossier d'un autre nom. Une requête sans
`tag:` ni `folder:` ne dépend que de l'index. Quand un dossier dynamique en nomme un autre,
l'application actualise d'abord cet autre dossier, si bien qu'une chaîne de dossiers dynamiques est
toujours actualisée dans le bon ordre. Une boîte mail qui n'est pas prête, parce qu'elle est en
cours d'indexation ou que son fichier a disparu, affiche ses dossiers sans les actualiser.

## Pourquoi aucune actualisation automatique à intervalles réguliers ?

Le fichier `.mbox` est ouvert en lecture seule, et l'index ne change que lorsque vous réindexez la
boîte mail. Les tags et les dossiers ne changent que lorsque vous, ou un agent IA, les modifiez.
Entre deux de ces événements, une requête donne toujours les mêmes messages. Une minuterie
relancerait donc la même recherche pour rien. Sur une boîte mail de plusieurs gigaoctets, chaque
recherche inutile peut aussi prendre du temps et consommer de la batterie.

La seule exception est une requête qui dépend de la date du jour, comme `newer_than:30d` ou
`older_than:1y`. L'application évalue la date à chaque actualisation, et l'horloge seule n'en
déclenche aucune. Actualisez un tel dossier à la main quand vous voulez qu'il suive la date.

## Comment actualiser un dossier dynamique à la main ?

Deux méthodes existent :

- Cliquez sur le bouton d'actualisation de la ligne du dossier dans la barre latérale. Ce bouton
  n'apparaît que sur les dossiers dynamiques.
- Faites un clic droit sur le dossier et choisissez **Actualiser**.

Une actualisation manuelle relance toujours la requête, même quand le dossier n'est pas périmé. Le
nombre de messages du dossier change à la fin de l'actualisation.

<!-- screenshot: dynamic-folder-row.png -->

## Que signifie l'icône d'avertissement sur un dossier ?

Une icône d'avertissement apparaît sur un dossier dynamique dans deux cas. Survolez-la pour lire la
raison.

| Cas | Info-bulle | Que faire |
|---|---|---|
| La dernière actualisation a échoué | L'erreur, par exemple « Trop de résultats (612 000) pour un dossier (max 500 000) » | Resserrez la requête avec **Modifier la requête…**, puis enregistrez-la. |
| Le dossier est périmé et n'a pas encore été actualisé | Le contenu n'est peut-être plus à jour | Cliquez sur le bouton d'actualisation. |

Après un échec, le dossier garde les messages de sa dernière actualisation réussie. L'erreur
disparaît à la prochaine actualisation réussie.

## Que peut-on faire d'un dossier dynamique ?

| Élément du menu contextuel | Effet |
|---|---|
| **Actualiser** | La requête est relancée et le contenu du dossier est mis à jour. |
| **Modifier la requête…** | La requête s'ouvre avec le nombre de messages correspondants, qui change pendant la saisie. |
| **Renommer** | Le nom devient modifiable sur place. Les requêtes des autres dossiers qui le mentionnent sont réécrites. |
| **Exporter en .mbox…** | Les messages du dossier sont écrits dans un fichier `.mbox`. |
| **Exporter en zip de .eml…** | Chaque message est écrit dans un fichier `.eml`, et le tout dans un fichier zip. |
| **Supprimer…** | L'application demande une confirmation, puis supprime le dossier. Les messages restent dans la boîte mail. |

L'application refuse le dépôt de messages sur un dossier dynamique, avec un message qui invite à
modifier la requête. Dans **Ajouter au dossier** et **Enregistrer dans un dossier**, un dossier
dynamique apparaît grisé avec la même explication. Dans un dossier dynamique, le menu contextuel
d'un message ne propose pas **Retirer du dossier « Nom »**. La page
[Exporter des messages](/docs/sort-and-classify/export-messages) décrit les deux formats d'export.

<!-- screenshot: folder-context-menu.png -->

## Où les dossiers dynamiques sont-ils enregistrés ?

Les dossiers dynamiques sont enregistrés dans le même fichier que les dossiers statiques et les
tags. Ce fichier s'appelle `annotations/<identifiant de la boîte mail>.json` et se trouve dans le
dossier de données de l'application. Il contient la requête, le type, les messages de la dernière
actualisation et ce que l'application a noté lors de cette actualisation. Votre fichier `.mbox`
n'est jamais modifié.

Tant qu'une boîte mail a un dossier dynamique, son fichier utilise la version 2 du format. Les
versions antérieures à 0.7.0 ne lisent pas ce format, si bien qu'elles ne peuvent pas effacer par
erreur les requêtes de vos dossiers dynamiques. Une extension Claude Desktop exportée par une version
antérieure indique que les tags et les dossiers de cette boîte mail sont indisponibles : exportez de
nouveau l'extension depuis Mbox Viewer 0.7.0 ou une version ultérieure. La
[page des limites](/docs/about/limits) décrit ce qui se passe si vous revenez à une version
antérieure.

> Attention : Sauvegardez le dossier `annotations` si vos dossiers comptent pour vous. Un dossier
> dynamique peut être rempli de nouveau depuis sa requête, mais la requête elle-même n'existe que
> dans ce fichier.
