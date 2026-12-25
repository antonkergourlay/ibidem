---
title: Référence des opérateurs
description: Cette page liste chaque opérateur de recherche de Mbox Viewer avec un exemple et explique comment OR, le signe moins et les parenthèses les associent.
section: search
order: 2
updated: 2026-12-02
related:
  - search/search-basics
  - search/dates-sizes-attachments
  - search/labels
  - search/save-a-search-as-a-folder
  - search/attachments-content
screenshots:
  - file: help-dialog.png
    alt: Fenêtre Search operators de l'interface anglaise, qui liste chaque opérateur avec un exemple et son effet, puis les raccourcis clavier
    caption: La touche ? ouvre la fenêtre des opérateurs de recherche, et un clic sur un exemple le lance.
faq:
  - q: Mbox Viewer utilise-t-il les mêmes opérateurs que Gmail ?
    a: >-
      Mbox Viewer reprend la plupart des opérateurs de Gmail. Il lit `from:`, `to:`, `subject:`,
      `label:`, `has:attachment`, `is:unread`, `after:`, `older_than:`, `larger:`, `OR`, `-` et
      `{ }` comme Gmail. Il ajoute `body:`, `attachment:`, `tag:` et `folder:`, et il ne gère pas
      `has:nouserlabels`.
  - q: Faut-il écrire OR en majuscules ?
    a: >-
      Oui. Seul `OR` en majuscules signifie « l'un ou l'autre », et Gmail applique la même règle.
      Un `or` en minuscules est cherché comme un mot ordinaire, et `|` sert de forme courte pour
      `OR`.
  - q: Comment exclure un mot d'une recherche ?
    a: >-
      Placez un signe moins directement devant le mot ou l'opérateur. `atlas -budget` trouve les
      messages qui contiennent « atlas » mais pas « budget ». `-from:noreply` écarte les messages
      envoyés depuis une adresse comme « noreply@example.com ».
  - q: Comment chercher une expression exacte ?
    a: >-
      Mettez l'expression entre guillemets. La requête `"compte rendu"` trouve ces deux mots côte à
      côte et dans cet ordre. Les guillemets droits, les guillemets courbes et les guillemets
      français « » fonctionnent tous.
  - q: Comment Mbox Viewer combine-t-il ET et OR ?
    a: >-
      `OR` lie plus fort que l'espace. La requête `a b OR c d` exige a, d et l'un des deux termes b
      ou c. Pour l'autre sens, ajoutez des parenthèses et écrivez `(a b) OR (c d)`.
  - q: Peut-on chercher le domaine d'un expéditeur ?
    a: >-
      Oui. `from:example.com` trouve tous les messages envoyés depuis une adresse de ce domaine.
      L'application indexe aussi chaque partie d'une adresse, si bien que `from:john` trouve
      « john.doe@example.com ».
  - q: Que se passe-t-il avec un opérateur qui n'existe pas ?
    a: >-
      Mbox Viewer le cherche comme du texte et affiche l'avertissement « Opérateur inconnu ». Un
      deux-points au milieu d'un mot, comme dans `12:30` ou dans une adresse web, reste dans le mot
      et ne déclenche aucun avertissement.
  - q: Où voir la liste des opérateurs dans l'application ?
    a: >-
      Appuyez sur `?` ou cliquez sur **Aide sur la recherche** en bas de la barre latérale. La
      fenêtre **Opérateurs de recherche** liste chaque opérateur avec un exemple, et un clic sur un
      exemple le lance.
  - q: Comment chercher dans le texte d'une pièce jointe ?
    a: >-
      Utilisez `attachment:`. La requête `attachment:facture` trouve « facture » dans le texte d'une
      pièce jointe PDF, Office, OpenDocument, RTF, texte ou HTML, et `attachment:"bon de commande"` trouve
      une expression. Un mot ordinaire cherche aussi dans ce texte, et classe ces correspondances
      après les autres.
  - q: La longueur d'une requête est-elle limitée ?
    a: >-
      Non. La barre de recherche de l'application accepte une requête de n'importe quelle
      longueur. L'outil MCP `search_messages` accepte au plus 2 000 caractères par requête.
---

Mbox Viewer comprend les opérateurs de recherche de Gmail et en ajoute quelques-uns. Un opérateur
est un mot suivi d'un deux-points, comme `from:`, et sa valeur suit le deux-points sans espace.
Vous pouvez associer librement les opérateurs à des mots, à `OR`, au signe moins et aux
parenthèses. La touche `?` affiche la même liste dans l'application.

<!-- screenshot: help-dialog.png -->

## Quels opérateurs cherchent dans les adresses ?

| Opérateur | Exemple | Trouve |
|---|---|---|
| `from:` | `from:liam` | l'expéditeur, par son nom ou son adresse |
| `to:` | `to:emma.carter@gmail.com` | un destinataire À |
| `cc:` | `cc:olivia` | un destinataire en Cc |
| `bcc:` | `bcc:jack` | un destinataire en Cci, quand l'en-tête figure dans le fichier |

L'application indexe chaque adresse par morceaux. Pour « john.doe@example.com », elle indexe
`john`, `doe`, `example.com` et l'adresse complète. C'est pourquoi `from:john`,
`from:example.com` et `from:john.doe@example.com` trouvent tous le même message. Sans guillemets,
une adresse complète trouve aussi les adresses plus longues qui finissent par les mêmes morceaux.
Elle trouve par exemple `jane.john.doe@example.com`. Entre guillemets, `from:"john.doe@example.com"` trouve
seulement cette adresse exacte.

## Quels opérateurs cherchent dans le texte ?

| Opérateur | Exemple | Trouve |
|---|---|---|
| mots | `facture électricité` | tous ces mots, dans l'objet, les adresses, le corps, les noms ou le texte des pièces jointes |
| `"…"` | `"compte rendu"` | l'expression exacte |
| `subject:` | `subject:résumé` | des mots de l'objet |
| `body:` | `body:budget` | des mots du corps du message |
| `filename:` | `filename:pdf` | un nom ou une extension de pièce jointe |
| `attachment:` | `attachment:"bon de commande"` | des mots dans le texte d'une pièce jointe |
| `*` | `factur*` | les mots qui commencent par « factur » |

Un mot ordinaire trouve aussi le texte des pièces jointes. Avec le tri par pertinence, les messages
qui correspondent par leur objet, leurs adresses ou leur corps passent avant les messages trouvés
seulement par une pièce jointe. `attachment:` cherche seulement dans ce texte, et la page
[Chercher dans les pièces jointes](/docs/search/attachments-content) liste les formats lus.

Une valeur qui contient des espaces se met entre guillemets. Tapez `subject:"rapport hebdo"` pour
chercher un objet de deux mots. Une recherche par préfixe trouve tous les mots correspondants de
la boîte mail. Le surlignage se limite aux correspondances les plus fréquentes, et l'application
le signale par un avertissement.

## Quels opérateurs filtrent par état, libellé, tag ou dossier ?

| Opérateur | Exemple | Trouve |
|---|---|---|
| `has:attachment` | `has:attachment from:sophie` | les messages qui ont au moins une pièce jointe |
| `label:` | `label:"Category Promotions"` | un libellé Gmail |
| `is:` | `is:unread` | les messages non lus, lus, suivis ou importants |
| `in:` | `in:sent` | boîte de réception, envoyés, brouillons, spam, corbeille ou partout |
| `tag:` | `tag:"Client Atlas"` | les messages qui portent ce tag |
| `folder:` | `folder:Voyages` | les messages de ce dossier virtuel |
| `thread:` | `thread:<id>` | les messages d'une conversation |

La page [Libellés Gmail et libellés système](/docs/search/labels) explique en détail `label:`,
`is:` et `in:`. La page [Enregistrer une recherche dans un dossier](/docs/search/save-a-search-as-a-folder)
traite de `folder:`.

## Quels opérateurs filtrent par date et par taille ?

| Opérateur | Exemple | Trouve |
|---|---|---|
| `after:` | `after:2026/03/01` | les messages à partir de ce jour (inclus) |
| `before:` | `before:2026/04/01` | les messages antérieurs à ce jour (exclu) |
| `newer_than:` | `newer_than:7d` | les messages de moins de 7 jours |
| `older_than:` | `older_than:1y` | les messages de plus de 365 jours |
| `larger:` | `larger:2M` | les messages de plus de 2 Mo |
| `smaller:` | `smaller:500K` | les messages de moins de 500 Ko |

Les formats, les unités et les cas particuliers sont décrits dans la page
[Dates, tailles et pièces jointes](/docs/search/dates-sizes-attachments).

## Comment combiner des termes ?

| Syntaxe | Exemple | Sens |
|---|---|---|
| espace | `atlas budget` | les deux termes doivent correspondre |
| `OR` ou `\|` | `from:sophie OR from:jack` | l'un ou l'autre terme correspond |
| `-` | `atlas -budget` | le terme ne doit pas correspondre |
| `( )` | `subject:(atlas budget)` | regroupe des termes |
| `{ }` | `{from:sophie from:jack}` | au moins un des termes correspond |

Le mot `AND` est accepté puis ignoré, car un espace veut déjà dire « et ». Deux signes moins
s'annulent. La requête `--atlas` donne donc le même résultat que `atlas`.

`OR` lie plus fort que l'espace, et Gmail suit la même règle. La requête `a b OR c d` se lit
« a, et b ou c, et d ». Elle ne veut pas dire « a b, ou c d ». Pour ce second sens, écrivez
`(a b) OR (c d)`.

## Comment un opérateur s'applique-t-il à un groupe ?

Un opérateur placé devant des parenthèses s'applique à chaque mot nu qu'elles contiennent.
`subject:(atlas budget)` trouve les messages dont l'objet contient les deux mots.
`from:{sophie jack}` trouve les messages envoyés par Sophie ou par Jack. Un opérateur écrit dans le
groupe garde son propre sens, si bien que `subject:(atlas from:olivia)` cherche « atlas » dans
l'objet et Olivia comme expéditrice.

Les groupes s'imbriquent sur 32 niveaux au plus. Au-delà, l'application aplatit les niveaux
suivants et l'indique par un avertissement.

## Que signifient les avertissements de recherche ?

Mbox Viewer ne refuse jamais une requête. Il exécute ce qu'il peut et liste les problèmes sous la
barre de recherche. Une recherche affiche au plus 20 avertissements.

| Avertissement | Cause |
|---|---|
| Opérateur inconnu « `foo:` » (recherché comme texte) | le mot avant le deux-points n'est pas un opérateur |
| Valeur manquante après `from:` (opérateur ignoré) | rien ne suit le deux-points |
| Valeur non prise en charge pour is : « archived » (ignorée) | l'opérateur n'accepte pas cette valeur |
| Date invalide pour after : « 2026/13/01 » | la date n'existe pas ou son format est faux |
| Durée invalide pour newer_than : « 7 » | l'unité `d`, `w`, `m` ou `y` manque |
| Taille invalide pour larger : « 1.5M » | une taille doit être un nombre entier |
| Tag inconnu : « Clients » | aucun tag ne porte ce nom dans cette boîte mail |
| Dossier inconnu : « Impôts » | aucun dossier ne porte ce nom dans cette boîte mail |
| Parenthèse non fermée | une `(` n'a pas de `)` correspondante |
| Guillemets non fermés (l'expression court jusqu'à la fin de la requête) | un `"` n'a pas de guillemet fermant |
| OR sans opérande à droite (ignoré) | rien ne suit `OR` |

`has:nouserlabels` n'est pas pris en charge. L'application l'ignore et le signale par un
avertissement.
