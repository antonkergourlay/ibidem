---
title: Sélectionner plusieurs messages et glisser-déposer
description: Sélectionnez plusieurs messages dans Mbox Viewer avec Cmd ou Ctrl, Maj ou Cmd+A, puis étiquetez-les ou déposez-les sur un dossier ou un tag.
section: sort-and-classify
order: 5
updated: 2026-12-03
related:
  - sort-and-classify/tags
  - sort-and-classify/virtual-folders
  - sort-and-classify/export-messages
  - getting-started/keyboard-shortcuts
screenshots:
  - file: context-menu.png
    alt: Le menu contextuel d'un message affiche le sous-menu Tags ouvert avec deux tags et l'élément New tag.
    caption: Un clic droit sur la sélection ouvre le menu avec Tags, Ajouter au dossier et Copier l'adresse de l'expéditeur.
faq:
  - q: Comment sélectionner plusieurs messages ?
    a: >-
      Maintenez `⌘` sur macOS ou `Ctrl` sur Windows et cliquez sur chaque message. Chaque clic
      ajoute un message à la sélection, ou l'en retire s'il y figurait déjà.
  - q: Comment sélectionner une plage de messages ?
    a: >-
      Cliquez sur le premier message, puis maintenez `Maj` et cliquez sur le dernier.
      L'application sélectionne tous les messages compris entre les deux.
  - q: Cmd+A sélectionne-t-il tous les résultats de la recherche ?
    a: >-
      Non. `⌘A` ou `Ctrl+A` sélectionne les messages déjà chargés dans la liste, qui les charge par
      lots de 50 pendant le défilement. Pour agir sur tous les résultats d'une recherche, utilisez
      **Enregistrer dans un dossier**, qui n'a pas cette limite.
  - q: Comment annuler la sélection ?
    a: >-
      Appuyez sur `Échap` ou cliquez sur la croix placée à côté du compteur de sélection dans
      l'en-tête de la liste. Le dernier message sélectionné reste sélectionné.
  - q: Puis-je déposer des messages sur un tag ?
    a: >-
      Oui. Déposez les messages sur un tag de la barre latérale et l'application leur applique ce
      tag à tous. Un dépôt ne retire jamais de tag.
  - q: Comment annuler un glisser-déposer en cours ?
    a: >-
      Appuyez sur `Échap` avant de relâcher le bouton, ou relâchez-le hors d'un dossier et hors
      d'un tag. Dans les deux cas, rien ne change.
  - q: Le glisser-déposer fonctionne-t-il sur un écran tactile ?
    a: >-
      Non. Le glisser-déposer des messages fonctionne avec une souris, un trackpad ou un stylet. Un
      toucher sur une ligne la sélectionne, et vous pouvez ensuite passer par le menu contextuel.
  - q: Puis-je faire glisser des messages vers une autre application ?
    a: >-
      Non. Les messages ne peuvent être déposés que sur les dossiers et les tags de la barre
      latérale. Pour copier des messages dans un fichier, faites un clic droit dessus et utilisez
      **Exporter les messages sélectionnés**.
  - q: Que fait un clic droit quand plusieurs messages sont sélectionnés ?
    a: >-
      Il ouvre un seul menu pour toute la sélection. Ses éléments de tags, de dossiers et de
      retrait agissent sur chaque message sélectionné. Les technologies d'assistance annoncent ce
      menu sous le titre « Actions pour 3 messages ».
---

Mbox Viewer vous permet de sélectionner plusieurs messages et d'agir sur tous à la fois. Maintenez
`⌘` sur macOS ou `Ctrl` sur Windows pour ajouter les messages un par un, maintenez `Maj` pour
sélectionner une plage, ou appuyez sur `⌘A` ou `Ctrl+A` pour sélectionner tous les messages chargés.
Vous pouvez ensuite étiqueter la sélection, l'ajouter à un dossier ou la déposer sur un dossier ou
un tag de la barre latérale.

## Comment sélectionner plusieurs messages ?

| Action | macOS | Windows |
|---|---|---|
| Sélectionner un message | Clic | Clic |
| Ajouter ou retirer un message | `⌘`-clic | `Ctrl`-clic |
| Sélectionner une plage | `Maj`-clic | `Maj`-clic |
| Sélectionner tous les messages chargés | `⌘A` | `Ctrl+A` |
| Annuler la sélection | `Échap` | `Échap` |

Dès que deux messages ou plus sont sélectionnés, l'en-tête de la liste affiche un compteur comme
« 3 sélectionnés », suivi d'une croix qui annule la sélection. Une plage va du dernier message
cliqué jusqu'à celui sur lequel vous faites `Maj`-clic.

`⌘A` et `Ctrl+A` ne fonctionnent que lorsque le focus n'est pas dans un champ de texte. La liste
charge les messages par lots de 50 pendant le défilement, et ces touches sélectionnent donc les
messages chargés jusque-là. Faites d'abord défiler la liste jusqu'au bout si vous voulez tous les
sélectionner.

> Remarque : Pour ranger tous les résultats d'une recherche, ne sélectionnez rien. Cliquez plutôt
> sur **Enregistrer dans un dossier** dans l'en-tête de la liste. Ce bouton ajoute tous les
> résultats, jusqu'à 500 000, comme l'explique la page
> [Dossiers virtuels](/docs/sort-and-classify/virtual-folders).

## Que peut-on faire de la sélection ?

Faites un clic droit sur l'un des messages sélectionnés, ou appuyez sur `Maj+F10` ou sur la touche
Menu. Le menu agit sur toute la sélection.

| Élément du menu | Effet |
|---|---|
| **Tags** | Coche ou décoche un tag sur chaque message sélectionné. **Nouveau tag…** crée un tag et l'applique. |
| **Ajouter au dossier** | Ajoute la sélection à un dossier statique. **Nouveau dossier…** crée un dossier qui la contient. |
| **Retirer du dossier « Nom »** | Retire la sélection du dossier affiché. L'élément n'apparaît qu'à l'intérieur d'un dossier statique. |
| **Exporter les messages sélectionnés** | Écrit la sélection dans un fichier `.mbox` ou dans un zip de fichiers `.eml`. La page [Exporter des messages](/docs/sort-and-classify/export-messages) le détaille. |
| **Copier l'adresse de l'expéditeur** | Copie l'adresse de l'expéditeur du message sur lequel vous avez fait le clic droit. |

<!-- screenshot: context-menu.png -->

Si vous faites un clic droit sur un message hors de la sélection, ce message devient la nouvelle
sélection, comme dans le Finder ou l'Explorateur. Appuyez sur `t` pour ouvrir le sélecteur de tags
sur la sélection sans passer par le menu. La page [Tags](/docs/sort-and-classify/tags) décrit ce
sélecteur.

## Comment déposer des messages sur un dossier ou un tag ?

1. Sélectionnez les messages.
2. Appuyez sur le bouton de la souris sur l'un d'eux et déplacez le pointeur. Une petite étiquette
   suit le pointeur et indique le nombre de messages.
3. Passez au-dessus de la section **Dossiers** ou **Tags** de la barre latérale. Le dossier ou le
   tag sous le pointeur passe en surbrillance.
4. Relâchez le bouton.

Un dépôt sur un dossier y ajoute les messages, et un dépôt sur un tag leur applique ce tag. Dans
les deux cas, l'application affiche une confirmation avec le nom et le nombre de messages. Un dépôt
ne retire jamais de tag. Il ne sort pas non plus un message d'un dossier.

Un [dossier dynamique](/docs/sort-and-classify/dynamic-folders) refuse le dépôt, car c'est sa
requête qui décide de ses messages. L'application affiche alors un message qui invite à modifier la
requête.

Si vous commencez à faire glisser un message hors de la sélection, seul ce message est déplacé. Le
glissement ne démarre qu'après un déplacement de 5 pixels, et un simple clic continue donc de
sélectionner. Appuyez sur `Échap` pendant le glissement pour l'annuler.

> Remarque : Le glisser-déposer ne fonctionne qu'à l'intérieur de l'application. Mbox Viewer ouvre
> le fichier mbox en lecture seule, et un dépôt ne modifie donc jamais le fichier lui-même.

## La barre latérale permet-elle aussi de sélectionner ?

La barre latérale a sa propre façon de combiner les éléments. Un clic sur un libellé, un tag ou un
dossier n'affiche que cet élément. Un `⌘`-clic, un `Ctrl`-clic ou un `Maj`-clic ajoute l'élément à
la recherche en cours, et les messages doivent alors correspondre à tous les éléments. Ce geste
combine des recherches et ne sélectionne aucun message. La page
[Raccourcis clavier](/docs/getting-started/keyboard-shortcuts) liste les touches de ces deux
gestes.
