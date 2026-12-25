---
title: Raccourcis clavier
description: Cette page présente les raccourcis clavier de Mbox Viewer sur macOS et Windows pour la recherche, la liste, la sélection, les tags, les menus et les fenêtres.
section: getting-started
order: 9
updated: 2026-12-08
moved_from:
  - sort-and-classify/keyboard-shortcuts
related:
  - sort-and-classify/multiple-selection
  - sort-and-classify/tags
  - sort-and-classify/virtual-folders
screenshots:
  - file: help-dialog.png
    alt: La fenêtre Search operators affiche un tableau d'opérateurs avec un exemple et une explication pour chacun.
    caption: La touche ? ouvre la fenêtre d'aide, dont la dernière partie liste les raccourcis clavier.
faq:
  - q: Comment afficher les raccourcis dans l'application ?
    a: >-
      Appuyez sur `?` ou cliquez sur **Aide sur la recherche** en bas de la barre latérale. La
      fenêtre **Opérateurs de recherche** présente d'abord les opérateurs. Les raccourcis clavier
      viennent ensuite.
  - q: Comment aller directement au champ de recherche ?
    a: >-
      Appuyez sur `/`. Le focus passe dans le champ **Rechercher dans les messages** et vous pouvez
      taper une requête tout de suite.
  - q: Comment passer d'un message à l'autre sans la souris ?
    a: >-
      Appuyez sur `j` ou `↓` pour le message suivant et sur `k` ou `↑` pour le précédent. Quand le
      volet de lecture est masqué, `Entrée` ouvre le message sélectionné.
  - q: À quoi sert la touche Échap ?
    a: >-
      `Échap` ferme d'abord ce qui est au premier plan. Elle ferme un menu, le sélecteur de tags,
      une fenêtre ou l'aide. Elle annule ensuite une sélection multiple, puis elle ferme le message
      ouvert.
  - q: Quelle touche ouvre le sélecteur de tags ?
    a: >-
      La touche `t` ouvre le sélecteur de tags sur les messages sélectionnés. Vous pouvez y
      filtrer, cocher ou créer des tags au clavier.
  - q: Comment ouvrir le menu contextuel au clavier ?
    a: >-
      Appuyez sur `Maj+F10` ou sur la touche Menu quand un message est sélectionné. Le menu s'ouvre
      sous ce message et les flèches permettent de le parcourir.
  - q: Pourquoi un raccourci ne fait-il rien ?
    a: >-
      Les raccourcis d'une seule lettre comme `j`, `k`, `t` et `/` sont ignorés pendant la saisie
      dans un champ de texte. Appuyez sur `Échap` ou cliquez dans la liste des messages, puis
      réessayez.
  - q: Puis-je modifier les raccourcis ?
    a: >-
      Non. Les raccourcis sont fixes et aucun réglage ne permet de les changer. Les mêmes touches
      fonctionnent en français et en anglais.
  - q: Quel est le raccourci des Paramètres ?
    a: >-
      Le raccourci est `⌘,` sur macOS et `Ctrl+,` sur Windows. L'élément de menu s'appelle
      **Préférences…** dans le menu de l'application sur macOS, et **Paramètres…** dans le menu
      **Fichier** sur Windows.
---

Mbox Viewer se pilote au clavier. La touche `/` lance une recherche, `j` et `k` parcourent la
liste, `t` étiquette la sélection et `?` affiche l'aide. Le modificateur est `⌘` sur macOS et
`Ctrl` sur Windows. Les tableaux ci-dessous regroupent tous les raccourcis selon la partie de la
fenêtre sur laquelle ils agissent.

## Quels raccourcis fonctionnent partout ?

| Touche (macOS) | Touche (Windows) | Action |
|---|---|---|
| `⌘O` | `Ctrl+O` | Ouvre un fichier mbox. |
| `⌘,` | `Ctrl+,` | Ouvre les Paramètres. |
| `/` | `/` | Place le focus dans le champ de recherche. |
| `?` | `?` | Ouvre l'aide avec les opérateurs et les raccourcis. |
| `Échap` | `Échap` | La touche ferme d'abord l'aide. Elle annule ensuite une sélection multiple ou ferme le message. |
| (aucune) | `F11` | Active ou quitte le plein écran. |

Sur macOS, l'élément **Plein écran** se trouve dans le menu **Affichage** et utilise le raccourci
standard du système.

## Comment parcourir la liste des messages ?

| Touche | Action |
|---|---|
| `j` ou `↓` | Sélectionne le message suivant. |
| `k` ou `↑` | Sélectionne le message précédent. |
| `Entrée` | Ouvre le message sélectionné. |
| `Échap` | Ferme le message ouvert. |

Quand le volet de lecture est affiché, déplacer la sélection ouvre aussi le message à droite. Quand
vous arrivez au bout des messages chargés, la liste charge les 50 suivants. Les flèches de l'en-tête du volet de
lecture rappellent ces touches dans leurs info-bulles **Message précédent (k)** et **Message
suivant (j)**.

## Comment sélectionner et classer au clavier ?

| Touche (macOS) | Touche (Windows) | Action |
|---|---|---|
| `⌘`-clic | `Ctrl`-clic | Ajoute un message à la sélection ou l'en retire. |
| `Maj`-clic | `Maj`-clic | Sélectionne une plage de messages. |
| `⌘A` | `Ctrl+A` | Sélectionne tous les messages chargés. |
| `t` | `t` | Ouvre le sélecteur de tags sur la sélection. |
| `Maj+F10` ou touche Menu | `Maj+F10` ou touche Menu | Ouvre le menu contextuel de la sélection. |
| `Échap` | `Échap` | Annule une sélection multiple. |

La page [Sélectionner plusieurs messages](/docs/sort-and-classify/multiple-selection) explique ce
que la sélection permet de faire avec les tags et les dossiers.

## Quelles touches fonctionnent dans les menus et le sélecteur de tags ?

Les menus contextuels, le menu **Enregistrer dans un dossier** et les menus de la barre latérale
acceptent les touches suivantes :

| Touche | Action |
|---|---|
| `↓` et `↑` | Passent à l'élément suivant ou précédent. |
| `Début` et `Fin` | Vont au premier ou au dernier élément. |
| `→` | Ouvre un sous-menu, comme **Tags** ou **Ajouter au dossier**. |
| `←` | Ferme le sous-menu et revient au menu parent. |
| `Entrée` ou `Espace` | Active l'élément. |
| `Échap` | La touche ferme d'abord le sous-menu, puis elle ferme le menu. |
| `Tab` | Ferme le menu. |

Dans le sélecteur de tags, tapez du texte pour filtrer les tags. `↓` et `↑` déplacent la
surbrillance, `Entrée` coche ou décoche le tag en surbrillance et `Échap` ferme le sélecteur. Quand
le texte ne correspond à aucun tag, `Entrée` sur **Créer le tag « Nom »** crée le tag et
l'applique.

<!-- screenshot: help-dialog.png -->

## Quelles touches fonctionnent dans la barre latérale et les fenêtres ?

| Où | Touche | Action |
|---|---|---|
| Élément de la barre latérale | `Entrée` ou `Espace` | N'affiche que ce libellé, ce tag ou ce dossier. |
| Élément de la barre latérale | `⌘` ou `Ctrl` avec `Entrée` ou `Espace` | Ajoute l'élément à la recherche en cours. `Maj` fonctionne aussi. |
| Champ de nom (tag ou dossier nouveau ou renommé) | `Entrée` | Enregistre le nom. |
| Champ de nom | `Échap` | Annule la saisie. |
| Grille des couleurs | Flèches | Parcourent les 16 couleurs. |
| Fenêtre | `Tab` | Passe d'un champ à l'autre sans sortir de la fenêtre. |
| Fenêtre | `Échap` | Ferme la fenêtre. |
| Champ de recherche avec suggestions | `↓`, `↑` et `Entrée` | Choisissent une recherche récente ou un expéditeur. |

Un clic sur un tag, un dossier ou un libellé a le même effet que ces touches. Un premier clic
n'affiche que cet élément et un second clic réaffiche tous les messages.

> Remarque : Les raccourcis `j`, `k`, `t`, `/` et `?` sont sans effet quand le focus est dans un
> champ de texte. Vous pouvez donc taper ces caractères dans une recherche ou dans un nom.
