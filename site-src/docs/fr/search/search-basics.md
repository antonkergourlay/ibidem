---
title: Les bases de la recherche
description: Tapez des mots dans la barre de recherche pour retrouver un message dans un fichier mbox. Chaque mot doit figurer, et les accents et majuscules sont ignorés.
section: search
order: 1
updated: 2026-12-02
related:
  - search/operators
  - search/dates-sizes-attachments
  - search/labels
  - search/save-a-search-as-a-folder
screenshots:
  - file: advanced-search.png
    alt: Formulaire Advanced search de l'interface anglaise, avec From réglé sur olivia, Has the words sur mockups et la requête from:olivia mockups affichée en bas
    caption: Dans l'interface anglaise, le formulaire Advanced search écrit la requête et l'affiche avant que vous lanciez la recherche.
faq:
  - q: Comment chercher dans un fichier mbox avec Mbox Viewer ?
    a: >-
      Ouvrez le fichier, attendez la fin de l'indexation et tapez vos mots dans la barre
      **Rechercher dans les messages**. La liste se met à jour pendant la frappe, et **Entrée**
      lance la recherche tout de suite. La touche `/` place le curseur dans la barre depuis
      n'importe quel endroit de la fenêtre.
  - q: La recherche tient-elle compte des majuscules ?
    a: >-
      Non. La recherche ignore les majuscules et les accents : `resume` trouve « Résumé » et
      `REUNION` trouve « réunion ».
  - q: Pourquoi une recherche sur facture ne trouve-t-elle pas factures ?
    a: >-
      Mbox Viewer cherche des mots entiers et ne ramène pas les mots à leur racine. Tapez
      `factur*` pour trouver tous les mots qui commencent par « factur », ou cherchez les deux
      formes avec `facture OR factures`.
  - q: Où cherche un mot tapé sans opérateur ?
    a: >-
      Un mot sans opérateur est cherché dans l'objet, l'expéditeur, les destinataires À et Cc, le
      corps du message et les noms des pièces jointes. Pour limiter la recherche à un seul champ,
      utilisez un opérateur comme `subject:` ou `from:`.
  - q: Peut-on chercher pendant l'indexation du fichier ?
    a: >-
      Non. La barre de recherche reste désactivée jusqu'à la fin de l'indexation. Un fichier n'est
      indexé qu'une fois, et les ouvertures suivantes sont instantanées.
  - q: Mbox Viewer cherche-t-il aussi dans le spam et la corbeille ?
    a: >-
      Oui. Une recherche porte sur tous les messages de la boîte mail, et le spam et la corbeille
      en font partie. Ajoutez `-in:spam -in:trash` à la requête pour les écarter.
  - q: Comment revoir tous les messages ?
    a: >-
      Cliquez sur la croix de la barre de recherche pour effacer la recherche. Une requête vide
      affiche tous les messages de la boîte mail et place les plus récents en tête.
  - q: Mes recherches récentes sont-elles enregistrées ?
    a: >-
      Oui. L'application garde vos 10 dernières recherches sur cet ordinateur et les affiche sous
      **Recherches récentes** quand vous cliquez dans la barre. Une recherche entre dans la liste
      quand vous appuyez sur **Entrée** ou choisissez une suggestion.
  - q: Peut-on chercher dans plusieurs boîtes mail à la fois ?
    a: >-
      Pas dans la fenêtre. Une recherche porte sur la boîte mail sélectionnée dans la barre latérale :
      cliquez sur une autre boîte mail sous **Boîtes mail** pour y lancer la même requête. La
      commande `--search-all` et l'outil MCP `search_all_mailboxes` cherchent dans toutes les boîtes
      à la fois.
---

Mbox Viewer cherche dans la boîte mail sélectionnée pendant que vous tapez dans la barre
**Rechercher dans les messages** en haut de la fenêtre. Un message ne correspond que s'il contient
tous les mots tapés, et la recherche ignore les accents et les majuscules. L'application crée un
index plein texte du fichier à sa première ouverture. Une recherche lit donc cet index et ne relit
jamais le fichier mbox.

## Comment lancer une recherche ?

1. Sélectionnez une boîte mail dans la barre latérale et attendez la fin de son indexation.
2. Cliquez dans la barre **Rechercher dans les messages**, ou appuyez sur `/` n'importe où dans
   la fenêtre.
3. Tapez un ou plusieurs mots. La liste se rafraîchit 250 ms après votre dernière frappe.
4. Appuyez sur **Entrée** pour lancer la recherche immédiatement et l'ajouter aux
   **Recherches récentes**.

En tête de liste, l'application affiche le nombre de résultats et la durée de la recherche en
millisecondes. La croix de la barre efface la recherche et affiche de nouveau tous les messages.

## Comment se combinent plusieurs mots ?

Les mots séparés par des espaces doivent tous figurer dans le message. Ils n'ont pas besoin de se
suivre ni d'être dans le même champ. `atlas budget` trouve un message dont l'objet contient
« Atlas » et dont le corps contient « budget ».

| Vous tapez | Mbox Viewer trouve |
|---|---|
| `facture électricité` | les messages qui contiennent les deux mots |
| `"compte rendu"` | l'expression exacte, avec les mots dans cet ordre |
| `atlas OR budget` | les messages qui contiennent l'un des deux mots |
| `atlas -budget` | les messages qui contiennent « atlas » mais pas « budget » |
| `factur*` | les mots qui commencent par « factur » |

`OR` s'écrit en majuscules. La page [Référence des opérateurs](/docs/search/operators) liste tous
les opérateurs et les règles pour les regrouper.

## Où cherche un mot tapé sans opérateur ?

Un mot sans opérateur est cherché à cinq endroits. Avec le tri **Pertinence**, une correspondance
dans l'objet pèse le plus lourd et une correspondance dans l'expéditeur vient ensuite.

- L'objet
- Le nom et l'adresse de l'expéditeur
- Les destinataires À et Cc
- Le corps du message
- Les noms des pièces jointes

La recherche porte sur des mots entiers. Elle ne ramène pas les mots à leur racine, donc `facture`
ne trouve pas « factures ». Ajoutez une `*` à la fin d'un mot pour chercher tous les mots qui
commencent ainsi.

## Comment sont traités les accents et les majuscules ?

L'index range chaque mot en minuscules et sans accents. `resume` trouve « Résumé », `reunion`
trouve « Réunion » et `ZURICH` trouve « Zürich ». La même règle vaut pour tous les opérateurs.
`from:` et `subject:` la suivent aussi.

## Comment trier les résultats ?

Le menu **Trier par**, au-dessus de la liste, propose trois ordres.

| Option | Ordre |
|---|---|
| **Plus récents** | le message le plus récent en premier (par défaut) |
| **Plus anciens** | le message le plus ancien en premier |
| **Pertinence** | la meilleure correspondance en premier, avec plus de poids pour l'objet et l'expéditeur |

La liste charge 50 messages à la fois et charge les 50 suivants quand vous la faites défiler. Les
mots trouvés apparaissent en gras dans l'expéditeur, l'objet et l'extrait affiché dessous.

## Comment utiliser le formulaire Recherche avancée ?

Cliquez sur le chevron à droite de la barre de recherche pour ouvrir **Recherche avancée**.
Remplissez les champs utiles et cliquez sur **Rechercher**. Le formulaire écrit la requête dans la
barre, ce qui permet d'en apprendre la syntaxe.

<!-- screenshot: advanced-search.png -->

| Champ | Requête écrite |
|---|---|
| **De** | `from:olivia` |
| **À** | `to:jack` |
| **Objet** | `subject:"rapport hebdo"` |
| **Contient les mots** | les mots tels que vous les avez tapés |
| **Ne contient pas** | chaque mot précédé d'un `-`, par exemple `-newsletter` |
| **Taille** avec **supérieure à** ou **inférieure à** | `larger:2M` ou `smaller:500K` |
| **Après le** et **Avant le** | `after:2026/03/01 before:2026/04/01` |
| **Contenant une pièce jointe** | `has:attachment` |

**Effacer les critères** vide tous les champs. Le formulaire met entre guillemets une valeur qui
contient un espace : **Objet** réglé sur « rapport hebdo » devient `subject:"rapport hebdo"`.

## À quoi servent les suggestions d'expéditeurs et les recherches récentes ?

Quand vous tapez `from:` suivi de quelques lettres, la barre propose jusqu'à 10 expéditeurs sous
**Expéditeurs**. Chaque suggestion indique le nombre de messages reçus de cet expéditeur.
Choisissez-en une avec les flèches et **Entrée**, ou cliquez dessus.

Quand vous cliquez dans la barre vide, **Recherches récentes** affiche vos 10 dernières
recherches. Elles sont gardées sur cet ordinateur uniquement et toutes vos boîtes mail les
partagent.

## Que signifie un avertissement de recherche ?

Mbox Viewer ne refuse jamais une requête. Quand une partie est inutilisable, l'application exécute
le reste et affiche un avertissement sous la barre de recherche. Voici quelques exemples.

| Avertissement | Ce qui s'est passé |
|---|---|
| Opérateur inconnu « `foo:` » (recherché comme texte) | `foo:` n'est pas un opérateur, l'application a donc cherché le texte |
| Guillemets non fermés (l'expression court jusqu'à la fin de la requête) | un `"` n'a pas de guillemet fermant |
| Date invalide pour after : « 2026/13/01 » | la date n'existe pas et l'opérateur a été ignoré |
| Tag inconnu : « Clients » | aucun tag ne porte ce nom dans cette boîte mail |

Corrigez la partie citée dans l'avertissement et relancez la recherche. La page
[Référence des opérateurs](/docs/search/operators) liste les autres avertissements.

## Un agent IA peut-il utiliser la même recherche ?

Oui. Le serveur MCP de Mbox Viewer accepte le même langage de requête dans son outil
`search_messages`. Un agent comme Claude peut envoyer `from:olivia has:attachment` et obtenir les
mêmes résultats que l'application. La page
[Configurer Claude Desktop avec Mbox Viewer](/docs/mcp/claude-desktop) explique comment en
brancher un.
