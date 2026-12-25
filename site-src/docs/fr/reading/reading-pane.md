---
title: Le volet de lecture
description: Le volet de lecture affiche le message choisi. Cette page explique comment le masquer, passer au suivant, bloquer les images distantes ou voir la source.
section: reading
order: 1
updated: 2026-12-02
related:
  - reading/attachments
  - reading/threads
  - reading/addresses-and-links
screenshots:
  - file: reading-pane.png
    alt: >-
      Mbox Viewer (interface en anglais) avec la liste des messages à gauche et le volet de lecture
      à droite, qui montre l'objet, un tag, les champs From, To et Date, le corps du message et une
      conversation de deux messages
    caption: >-
      Le volet de lecture affiche à droite de la liste le message sélectionné. Sa conversation
      apparaît sous le corps du message.
faq:
  - q: Comment masquer le volet de lecture ?
    a: >-
      Cliquez sur **Masquer le volet de lecture** dans la barre du haut, à côté du bouton
      **Ouvrir**. Le bouton devient alors **Afficher le volet de lecture** et fait revenir le volet.
      La case **Afficher le volet de lecture**, dans la section **Lecture** des **Paramètres**, a
      le même effet.
  - q: Comment ouvrir un message quand le volet de lecture est masqué ?
    a: >-
      Sélectionnez le message et appuyez sur `Entrée`, ou double-cliquez dessus. Le message prend
      alors toute la largeur de la fenêtre à la place de la liste. Appuyez sur `Échap` ou cliquez
      sur **Fermer (Échap)** pour revenir à la liste.
  - q: Quelles touches permettent de passer au message suivant ou précédent ?
    a: >-
      Appuyez sur `j` ou `↓` pour le message suivant et sur `k` ou `↑` pour le message précédent.
      Les flèches en haut à droite du volet font la même chose. Leurs infobulles indiquent
      **Message suivant (j)** et **Message précédent (k)**.
  - q: Ouvrir un message le marque-t-il comme lu ?
    a: >-
      Non. Mbox Viewer ouvre l'archive en lecture seule et ne modifie jamais le fichier `.mbox`.
      L'opérateur `is:unread` s'appuie sur les libellés Gmail enregistrés dans le fichier. Il
      renvoie donc les mêmes messages avant et après votre lecture.
  - q: Pourquoi les images d'un message HTML n'apparaissent-elles pas ?
    a: >-
      Mbox Viewer bloque les images distantes par défaut, car l'expéditeur peut s'en servir pour
      savoir que vous avez ouvert le message. Un bandeau indique le nombre d'images bloquées.
      Cliquez sur **Afficher les images** pour les charger dans ce message, ou sur **Toujours
      afficher les images** pour désactiver le blocage.
  - q: Un script contenu dans un e-mail peut-il s'exécuter dans Mbox Viewer ?
    a: >-
      Non. Le HTML de chaque message passe par DOMPurify, puis s'affiche dans un cadre isolé
      (sandbox) qui n'autorise pas les scripts. Une politique de sécurité du contenu (CSP) placée
      dans ce cadre les interdit aussi.
  - q: Comment voir la source brute d'un message ?
    a: >-
      Cliquez sur **Afficher la source** sous les champs d'en-tête. Le volet montre alors le message
      complet tel que le fichier mbox le stocke, et la source commence par la ligne d'enveloppe.
      Cliquez sur **Afficher le message** pour revenir à l'affichage normal.
  - q: Pourquoi un très gros message affiche-t-il un avertissement ?
    a: >-
      Mbox Viewer n'analyse que les 64 premiers Mio d'un message pour que l'application reste
      réactive. Au-delà de cette taille, le volet affiche le bandeau « Message très volumineux :
      seuls les 64 premiers Mio ont été analysés, le corps peut être incomplet ».
  - q: Puis-je répondre à un message ou le transférer depuis Mbox Viewer ?
    a: >-
      Non. Mbox Viewer n'envoie pas de courrier et ne gère aucun compte. Pour répondre, retrouvez
      le message dans votre messagerie habituelle, ou copiez l'adresse de l'expéditeur et écrivez
      un nouveau message depuis votre messagerie.
---

Le volet de lecture est la zone placée à droite de la liste des messages. Mbox Viewer y affiche le
message que vous sélectionnez, avec son objet, ses libellés, ses tags et ses dossiers, puis les
champs d'adresse, les pièces jointes, le corps et les autres messages de la même conversation.
Vous pouvez le masquer pour laisser toute la fenêtre à la liste. Rien de ce que vous faites dans
le volet ne modifie le fichier `.mbox`.

<!-- screenshot: reading-pane.png -->

## Que montre le volet de lecture ?

Le volet présente les parties d'un message de haut en bas, dans l'ordre où le tableau les liste.

| Partie | Ce que vous voyez |
|---|---|
| Objet | L'objet s'affiche en grands caractères et les termes recherchés y sont surlignés. Un message sans objet affiche « (sans objet) ». |
| Libellés | Le volet montre jusqu'à 8 pastilles de libellés Gmail. Il les lit dans l'en-tête `X-Gmail-Labels`. |
| Tags | Chaque tag a sa pastille avec un bouton pour le retirer. Le bouton **Ajouter un tag** suit les pastilles. |
| Dossiers | Chaque dossier virtuel qui contient le message a sa pastille. Un clic sur la pastille affiche ce dossier. |
| Champs d'adresse | Les champs **De**, **À**, **Cc**, **Cci** et **Répondre à** ne s'affichent que si le message les contient. |
| Date | La date complète s'affiche dans votre langue. Survolez-la pour lire l'en-tête `Date` brut. |
| **Afficher la source** | Ce bouton bascule vers la source brute du message. |
| Pièces jointes | La liste donne la taille de chaque fichier et ses boutons **Ouvrir** et **Enregistrer…**. |
| Corps | La version HTML s'affiche quand le message en a une. Sinon, le volet affiche la version texte. |
| Conversation | Les autres messages du même fil apparaissent quand le fil en compte au moins deux. |

Les pages [Pièces jointes](/docs/reading/attachments) et
[Conversations et fils de discussion](/docs/reading/threads) détaillent ces deux parties.

## Comment afficher ou masquer le volet de lecture ?

Deux commandes font la même chose.

- Le bouton **Masquer le volet de lecture** se trouve dans la barre du haut, à côté de **Ouvrir**.
  Il devient **Afficher le volet de lecture** quand le volet est masqué.
- La case **Afficher le volet de lecture** se trouve dans la section **Lecture** des **Paramètres**.

Quand le volet est visible, un message s'ouvre dès que vous le sélectionnez dans la liste. Quand
il est masqué, la liste occupe toute la fenêtre et la sélection n'ouvre plus le message. Appuyez
sur `Entrée` ou double-cliquez sur le message pour l'ouvrir en pleine largeur, puis appuyez sur
`Échap` pour revenir à la liste. Mbox Viewer mémorise votre choix d'un lancement à l'autre.

## Comment passer d'un message à l'autre ?

| Action | Clavier | Bouton du volet |
|---|---|---|
| Message suivant | `j` ou `↓` | **Message suivant (j)** |
| Message précédent | `k` ou `↑` | **Message précédent (k)** |
| Ouvrir le message sélectionné | `Entrée` | |
| Fermer le message | `Échap` | **Fermer (Échap)** |

Le message suivant et le message précédent suivent l'ordre de la liste. Ils respectent donc la
recherche et le tri en cours. Quand vous atteignez le dernier message chargé, Mbox Viewer charge la
page de résultats suivante avant de continuer.

## Pourquoi les images distantes sont-elles bloquées ?

Un e-mail HTML peut charger des images depuis le serveur de l'expéditeur. Cette requête apprend à
l'expéditeur que vous avez ouvert le message, et à quel moment. Mbox Viewer bloque donc les images
distantes par défaut et affiche un bandeau du type « 3 images distantes ont été bloquées pour
protéger votre vie privée ». Le bandeau propose deux boutons.

- **Afficher les images** charge une fois les images distantes du message que vous lisez.
- **Toujours afficher les images** désactive le blocage pour tous les messages.

Pour bloquer de nouveau ces images, décochez **Toujours afficher les images distantes** dans la
section **Lecture** des **Paramètres**. Les images jointes au message lui-même (images `cid:`)
n'ont pas besoin d'Internet, et Mbox Viewer les affiche toujours.

> Remarque : Mbox Viewer nettoie le HTML de chaque message avec DOMPurify et l'affiche dans un
> cadre isolé où aucun script ne s'exécute. Les formulaires, les cadres intégrés et les éléments
> audio ou vidéo sont retirés avant l'affichage.

## Comment voir la source d'un message ?

Cliquez sur **Afficher la source** sous les champs d'en-tête. La zone du corps montre alors le
message exactement tel qu'il est stocké dans le fichier mbox, avec tous ses en-têtes et toutes ses
parties MIME. Cliquez sur **Afficher le message** pour revenir à l'affichage normal. La source
sert quand vous cherchez un en-tête que le volet n'affiche pas, comme `Message-ID`, `References`
ou `X-GM-THRID`.

## Que se passe-t-il avec les très gros messages ?

Mbox Viewer applique des limites pour qu'un message énorme ne bloque pas l'application.

| Cas | Limite | Ce que fait le volet |
|---|---|---|
| Message de plus de 64 Mio | Seuls les 64 premiers Mio sont analysés | Un bandeau prévient que le corps peut être incomplet. Jusqu'à 256 Mio, toutes les pièces jointes du message sont listées. Au-delà, seules celles des 64 premiers Mio le sont. |
| Corps de plus de 8 Mio | Le texte ou le HTML est coupé | Le corps se termine par le marqueur `[… content truncated …]`. |
| Corps HTML de plus de 5 Mo | Le HTML n'est pas affiché automatiquement | Le volet affiche la version texte et propose le bouton **Afficher le HTML (peut être lent)**. |
| Images intégrées | 2 Mo par image, et 200 images ou 20 Mo par message | Les images au-delà de ces limites ne s'affichent pas dans le corps et restent dans la liste des pièces jointes. |

## Quels termes de recherche sont surlignés ?

Après une recherche, Mbox Viewer surligne les mots trouvés dans l'objet et dans les corps en texte
brut. Les corps HTML s'affichent sans surlignage. Comme la recherche elle-même, le surlignage
ignore les accents et la casse.
