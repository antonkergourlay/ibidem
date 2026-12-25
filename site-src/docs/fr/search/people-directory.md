---
title: Annuaire des personnes
description: La vue Personnes liste tous vos correspondants, avec le nombre de messages, les dates et les conversations. Un clic sur une personne lance la recherche voulue.
section: search
order: 8
updated: 2026-12-09
published: 2026-12-09
related:
  - search/statistics-and-filters
  - search/operators
  - reading/addresses-and-links
  - mcp/tools
  - command-line/reference
screenshots:
  - file: people-directory.png
    alt: >-
      La vue People de Mbox Viewer (interface en anglais) liste les correspondants de la boîte All
      mail, avec le nombre de messages, les premier et dernier mois d'échange, les conversations et
      les pièces jointes. Olivia Bennett est sélectionnée, et sa fiche à droite montre ses chiffres
      et quatre boutons de recherche.
    caption: >-
      L'annuaire d'une boîte mail est trié par nombre de messages. Une personne est sélectionnée et sa
      fiche propose ses recherches.
faq:
  - q: Comment ouvrir l'annuaire des personnes ?
    a: >-
      Cliquez sur **Personnes** dans la barre latérale. L'entrée se trouve sous les libellés. La vue
      liste les personnes de la boîte mail ouverte, et **Retour aux messages** ramène à la liste des
      messages.
  - q: Qui apparaît dans l'annuaire ?
    a: >-
      Chaque adresse vue dans le champ De, À ou Cc d'un message de la boîte apparaît. Votre propre
      adresse en fait partie. Une adresse correspond à une personne, avec le nom le plus souvent vu à côté.
  - q: Que comptent les colonnes De et À ?
    a: >-
      De compte les messages envoyés par la personne. À compte les messages qu'elle a reçus en À ou
      en Cc. Messages compte chaque message où l'adresse apparaît. Ce nombre peut donc être
      inférieur à De plus À quand une personne est à la fois expéditrice et destinataire.
  - q: Comment retrouver vite une personne ?
    a: >-
      Tapez quelques mots dans **Filtrer les personnes**. La liste garde les personnes dont le nom,
      l'adresse ou le domaine contient chaque mot. Les majuscules et les accents ne comptent pas.
      Échap vide le filtre.
  - q: Comment voir tous les messages d'une personne ?
    a: >-
      Sélectionnez la personne, puis cliquez sur **Tous les messages** dans sa fiche. L'application
      lance la recherche, ferme l'annuaire et affiche les résultats dans la liste des messages.
      **De cette personne**, **À cette personne** et **Avec pièces jointes** lancent des recherches
      plus précises.
  - q: Comment copier l'adresse d'une personne ?
    a: >-
      Survolez l'adresse dans la fiche et cliquez sur l'icône de copie qui apparaît à côté. Toutes
      les adresses de l'application fonctionnent ainsi.
  - q: Pourquoi l'annuaire met-il un moment à s'afficher la première fois ?
    a: >-
      La première fois, l'application lit chaque message de la boîte pour compter les échanges, et
      une ligne montre sa progression. Le résultat est conservé, donc les ouvertures suivantes sont
      immédiates. Il est recalculé après une nouvelle indexation de la boîte.
  - q: L'annuaire modifie-t-il ma boîte mail ?
    a: >-
      Non. Il lit seulement les messages. Il n'écrit rien dans le fichier `.mbox`, les tags ou les
      dossiers virtuels.
  - q: Un agent IA ou un script peut-il lire l'annuaire ?
    a: >-
      Oui. L'outil MCP `list_people` et la commande `--people` renvoient la même liste. Ils comptent,
      trient et filtrent les personnes de la même façon que la vue.
---

La vue Personnes liste tous les correspondants d'une boîte mail. Pour chaque personne, elle
indique le nombre de messages échangés, combien elle en a envoyé et reçu, les premier et dernier
mois d'échange, le nombre de conversations et le nombre de pièces jointes. Un clic sur une personne
ouvre une fiche avec les recherches qui trouvent ses messages. L'annuaire demande
Mbox Viewer 0.13.0 ou une version ultérieure.

## Comment ouvrir l'annuaire ?

Cliquez sur **Personnes** dans la barre latérale. L'entrée se trouve sous les libellés, et le
nombre à côté indique combien de personnes compte la boîte mail ouverte. La vue remplace la liste
des messages, et **Retour aux messages** y ramène.

La première fois, l'application lit chaque message de la boîte pour compter les échanges. Une ligne
montre sa progression, et le reste de l'application reste utilisable pendant ce temps. Les
ouvertures suivantes sont immédiates, et l'annuaire est recalculé après une nouvelle indexation de
la boîte. Une boîte encore en cours d'indexation montre ses personnes une fois l'indexation
terminée.

<!-- screenshot: people-directory.png -->

## Que signifient les colonnes ?

Chaque personne correspond à une adresse vue dans le champ De, À ou Cc d'au moins un message. Le
nom affiché est celui que l'on voit le plus souvent avec cette adresse. La fiche liste les autres
noms sous **Aussi vue sous le nom de**.

| Colonne | Ce qu'elle compte |
|---|---|
| **Messages** | Les messages où l'adresse apparaît en De, À ou Cc |
| **De** | Les messages envoyés par la personne |
| **À** | Les messages reçus par la personne en À ou en Cc |
| **Premier** et **Dernier** | Les mois du plus ancien et du plus récent de ces messages |
| **Conversations** | Les conversations auxquelles appartiennent ces messages |
| **Pièces jointes** | Les pièces jointes de ces messages |

Un message qu'une personne s'est envoyé à elle-même compte une seule fois dans **De**. Une personne
peut être l'expéditrice de certains messages et la destinataire d'autres, donc **Messages** peut
être inférieur à **De** plus **À**.

## Comment trier et filtrer la liste ?

Cliquez sur l'en-tête d'une colonne pour trier selon cette colonne, et cliquez de nouveau pour
inverser l'ordre. La liste commence par les personnes avec qui vous avez échangé le plus de
messages. Les nombres placent les plus grands en premier, les dates placent les plus récentes en
premier, et les noms et les adresses suivent l'ordre alphabétique.

Tapez quelques mots dans **Filtrer les personnes** pour garder les personnes dont le nom, l'adresse
ou le domaine contient chaque mot. Les majuscules et les accents ne comptent pas, donc `celine`
trouve Céline. Le nombre en haut indique combien de personnes correspondent. Échap vide le filtre,
et un second Échap ferme l'annuaire.

Les flèches Haut et Bas déplacent la sélection dans la liste, et la fiche suit.

## Comment trouver les messages d'une personne ?

Sélectionnez une personne pour ouvrir sa fiche à droite. La fiche reprend les chiffres avec les
dates exactes du premier et du dernier message, et propose quatre recherches :

| Bouton | Requête lancée |
|---|---|
| **Tous les messages** | `{from:"<adresse>" to:"<adresse>" cc:"<adresse>"}` |
| **De cette personne** | `from:"<adresse>"` |
| **À cette personne** | `{to:"<adresse>" cc:"<adresse>"} -from:"<adresse>"` |
| **Avec pièces jointes** | `{from:"<adresse>" to:"<adresse>" cc:"<adresse>"} has:attachment` |

L'application place la requête dans la barre de recherche, l'ajoute à l'historique des recherches
et revient à la liste des messages avec les résultats. Vous pouvez ensuite affiner la requête comme
n'importe quelle recherche. La [référence des opérateurs](/docs/search/operators) décrit chaque opérateur. Un
bouton est grisé quand il ne trouverait rien. C'est le cas de **De cette personne** pour quelqu'un
qui ne vous a jamais écrit.

Pour copier l'adresse d'une personne, survolez-la dans la fiche et cliquez sur l'icône de copie qui
apparaît à côté.

## Un agent IA ou un script peut-il lire l'annuaire ?

Oui. L'outil MCP `list_people` renvoie la même liste et les mêmes chiffres que la vue. Son
paramètre `query` filtre les personnes comme le champ **Filtrer les personnes**, et `sort` et
`order` les trient comme les en-têtes de colonnes. La commande `--people` affiche la même liste
dans un terminal :

```sh
mbox-viewer --people "All mail" --query brightline --sort last
```

La [référence des outils](/docs/mcp/tools) liste chaque paramètre de `list_people`, et la
[référence des commandes](/docs/command-line/reference) décrit `--people`.

## À quoi sert l'annuaire ?

- Retrouvez les personnes à qui vous avez le plus écrit au fil des années, et quand les échanges
  ont commencé et cessé.
- Rassemblez en un clic tous les messages qu'une personne a envoyés ou reçus.
- Tapez un domaine comme `brightline.example` dans le filtre pour lister toutes les personnes d'une
  entreprise.
- Repérez les correspondants qui ont envoyé le plus de pièces jointes avant de
  [chercher dans leur contenu](/docs/search/attachments-content).
