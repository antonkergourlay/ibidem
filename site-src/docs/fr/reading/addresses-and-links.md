---
title: Copier les adresses et ouvrir les liens
description: Copiez une adresse e-mail depuis un message ou depuis la liste dans Mbox Viewer, et voyez quels liens s'ouvrent dans le navigateur et lesquels sont ignorés.
section: reading
order: 4
updated: 2026-12-02
related:
  - reading/reading-pane
  - reading/threads
  - reading/attachments
screenshots:
  - file: context-menu.png
    alt: >-
      Menu contextuel d'un message dans la liste de Mbox Viewer (interface en anglais), avec le
      sous-menu Tags ouvert, le sous-menu Add to folder et la commande Copy sender address
    caption: >-
      Un clic droit sur un message ouvre son menu contextuel. La dernière commande copie l'adresse
      de l'expéditeur.
faq:
  - q: Comment copier une adresse e-mail dans Mbox Viewer ?
    a: >-
      Survolez l'adresse dans le champ **De**, **À**, **Cc**, **Cci** ou **Répondre à**, puis
      cliquez sur le bouton **Copier** qui apparaît à côté. Une notification intitulée « Adresse
      copiée » confirme la copie et affiche l'adresse.
  - q: Comment copier l'expéditeur d'un message sans l'ouvrir ?
    a: >-
      Faites un clic droit sur le message dans la liste et choisissez **Copier l'adresse de
      l'expéditeur**. Vous pouvez aussi sélectionner le message et appuyer sur `Maj+F10` ou sur la
      touche Menu pour ouvrir le même menu.
  - q: Que se passe-t-il quand je clique sur un lien mailto ?
    a: >-
      Mbox Viewer copie l'adresse dans le presse-papiers au lieu d'ouvrir un logiciel de messagerie.
      L'application n'envoie pas de courrier. La copie vous permet de coller l'adresse là où vous
      écrivez votre réponse.
  - q: Où s'ouvrent les liens web ?
    a: >-
      Les liens qui commencent par `http://` ou `https://` s'ouvrent dans votre navigateur par
      défaut, et seulement quand vous cliquez dessus. Le volet de lecture ne charge jamais une page
      web de lui-même.
  - q: Pourquoi un lien ne fait-il rien quand je clique dessus ?
    a: >-
      Mbox Viewer ouvre uniquement les liens web et copie uniquement les adresses mailto. Il ignore
      un lien vers une ancre de l'e-mail ou un lien relatif. Il refuse un lien de tout autre type,
      comme `tel:` ou `file:`, et affiche le plus souvent l'avis « Ce type de lien ne peut pas être
      ouvert depuis l'application ».
  - q: Les liens des e-mails en texte brut sont-ils cliquables ?
    a: >-
      Oui. Mbox Viewer repère dans les corps en texte brut les adresses qui commencent par
      `http://`, `https://` ou `www.` ainsi que les adresses e-mail, et les transforme en liens.
      Une adresse en `www.` s'ouvre en `https://`.
  - q: Cliquer sur un lien prévient-il l'expéditeur que j'ai lu l'e-mail ?
    a: >-
      C'est possible. Le navigateur contacte le site du lien, et beaucoup de lettres d'information
      ajoutent un identifiant de suivi à leurs liens. Mbox Viewer n'ouvre rien tant que vous ne
      cliquez pas. La simple lecture du message n'envoie donc aucune requête.
  - q: Pourquoi l'adresse copiée diffère-t-elle du texte du lien ?
    a: >-
      Mbox Viewer nettoie chaque adresse avant de la copier. Il retire les paramètres d'un lien
      mailto, comme `?subject=`, et supprime les caractères de contrôle et les caractères
      invisibles. Une adresse de plus de 2 048 octets n'est pas copiée.
---

Mbox Viewer vous permet de copier toute adresse e-mail affichée dans un message. Un bouton
**Copier** apparaît à côté de chaque adresse du volet de lecture, et le menu contextuel de la liste
propose **Copier l'adresse de l'expéditeur**. Les liens web s'ouvrent dans votre navigateur par
défaut quand vous cliquez dessus. Un lien `mailto:` copie son adresse au lieu d'ouvrir un logiciel
de messagerie, car Mbox Viewer n'envoie pas de courrier.

## Comment copier une adresse depuis le volet de lecture ?

1. Ouvrez le message.
2. Survolez une adresse dans le champ **De**, **À**, **Cc**, **Cci** ou **Répondre à**.
3. Cliquez sur le bouton **Copier** qui apparaît à droite de l'adresse.

Une notification intitulée « Adresse copiée » affiche l'adresse copiée. Le bouton copie l'adresse
seule, comme `jack.turner@gmail.com`, et laisse de côté le nom affiché. Vous pouvez aussi atteindre le bouton
avec la touche `Tab`, car il devient visible dès qu'il reçoit le focus clavier.

Le même bouton **Copier** se trouve à deux autres endroits.

- Il suit chaque expéditeur dans la section **Conversation**, qui se trouve en bas du volet de lecture.
- Il suit chaque adresse e-mail que Mbox Viewer repère dans un corps en texte brut.

## Comment copier l'expéditeur depuis la liste des messages ?

Faites un clic droit sur un message de la liste et choisissez **Copier l'adresse de
l'expéditeur**. C'est la dernière commande du menu. Le menu s'ouvre aussi avec `Maj+F10` ou la
touche Menu sur le message sélectionné. La commande copie la première adresse du champ **De**.
Elle est grisée quand le message n'a pas d'adresse d'expéditeur.

<!-- screenshot: context-menu.png -->

## Que se passe-t-il quand je clique sur un lien ?

Mbox Viewer traite chaque lien selon son schéma. Le volet de lecture ne suit jamais un lien de
lui-même.

| Lien | Ce qui se passe au clic |
|---|---|
| `http://…` ou `https://…` | La page s'ouvre dans votre navigateur par défaut. |
| `mailto:…` | L'adresse est copiée dans le presse-papiers. L'infobulle « Cliquer pour copier l'adresse » l'annonce. |
| Ancre (`#…`) ou lien relatif | Il ne se passe rien. |
| Tout autre schéma (`tel:`, `file:`, `javascript:` et les autres) | Le lien est refusé. Le plus souvent, un avis indique « Ce type de lien ne peut pas être ouvert depuis l'application ». |

Les mêmes règles s'appliquent quand vous appuyez sur `Entrée` sur un lien qui a le focus clavier.
Dans un e-mail HTML, Mbox Viewer ouvre l'adresse vers laquelle pointe vraiment le lien et ignore le
texte affiché. Un lien qui affiche « mabanque.fr » mais pointe ailleurs ouvre sa vraie cible.
Vérifiez donc l'adresse dans votre navigateur avant d'y saisir quoi que ce soit.

> Attention : Un lien dans un e-mail archivé peut mener à une page d'hameçonnage ou porter un
> identifiant de suivi. Mbox Viewer ne contacte aucun site tant que vous ne cliquez pas, mais votre
> navigateur le fait dès que vous cliquez.

## Quels liens Mbox Viewer repère-t-il dans les e-mails en texte brut ?

Un corps en texte brut ne contient pas de vrais liens. Mbox Viewer y cherche donc des motifs et les
transforme en liens.

| Motif | Exemple | Lien créé |
|---|---|---|
| Adresse web avec un schéma | `https://example.com/report` | Le lien s'ouvre tel quel. |
| Adresse web qui commence par `www.` | `www.example.com` | Le lien s'ouvre en `https://www.example.com`. |
| Adresse e-mail | `olivia@example.com` | Un clic copie l'adresse, et un bouton **Copier** se trouve à côté. |

Mbox Viewer écarte la ponctuation qui suit souvent un lien dans une phrase. Un point final, une
virgule ou un guillemet fermant restent en dehors du lien. Mbox Viewer garde une parenthèse
fermante quand le lien contient la parenthèse ouvrante correspondante. Les adresses de Wikipédia
se terminent souvent de cette façon.

## Qu'est-ce qui est copié exactement ?

Mbox Viewer nettoie chaque adresse avant de la placer dans le presse-papiers. Les règles suivantes
valent pour tous les endroits où vous pouvez copier une adresse.

- Les paramètres d'un lien `mailto:`, comme `?subject=` ou `?cc=`, sont supprimés.
- Les caractères encodés en pourcentage d'un lien `mailto:` sont décodés.
- Les sauts de ligne, les caractères de contrôle et les caractères de mise en forme invisibles sont retirés.
- Les espaces aux deux extrémités sont supprimés.
- Une adresse de plus de 2 048 octets n'est pas copiée du tout.

Ces règles empêchent un e-mail piégé de glisser des caractères cachés ou des lignes en trop dans
ce que vous collez.
