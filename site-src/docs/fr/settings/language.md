---
title: Langue et préférences
description: Passez Mbox Viewer en français ou en anglais, affichez ou masquez le volet de lecture et choisissez si les images distantes se chargent dans les e-mails.
section: settings
order: 1
updated: 2026-12-02
related:
  - settings/reference
  - reading/reading-pane
  - mcp/claude-desktop
screenshots:
  - file: settings-language-fr.png
    alt: Fenêtre Paramètres de Mbox Viewer avec les choix de langue Langue du système, English et Français, suivis des options de la section Lecture
    caption: Les sections Langue et Lecture occupent le haut de la fenêtre Paramètres.
faq:
  - q: Dans quelles langues Mbox Viewer est-il disponible ?
    a: >-
      Mbox Viewer existe en français et en anglais. La section **Langue** des Paramètres propose
      trois choix, **Langue du système**, **English** et **Français**.
  - q: Comment Langue du système choisit-elle la langue ?
    a: >-
      Elle prend le français quand la langue de votre système commence par `fr`, et l'anglais
      dans tous les autres cas. Un système réglé en allemand ou en espagnol affiche donc
      l'application en anglais.
  - q: Faut-il redémarrer l'application après un changement de langue ?
    a: >-
      Non. La nouvelle langue s'applique dès que vous cliquez sur l'option. L'interface, les menus
      natifs et les boîtes de dialogue du système changent tous en même temps.
  - q: Le réglage de langue traduit-il mes e-mails ?
    a: >-
      Non. Il change l'interface de l'application et le format des dates et des nombres. L'objet,
      le corps et les pièces jointes de chaque message restent tels qu'ils ont été écrits.
  - q: Où le choix de langue est-il enregistré ?
    a: >-
      Il est enregistré dans `settings.json`, dans le dossier de données de l'application. Sur
      macOS, ce dossier est `~/Library/Application Support/com.mboxviewer.viewer/`, et sur Windows
      il s'agit de `%LOCALAPPDATA%\com.mboxviewer.viewer\`.
  - q: Les opérateurs de recherche changent-ils quand l'interface est en français ?
    a: >-
      Non. Les opérateurs comme `from:`, `subject:` ou `has:attachment` gardent le même nom dans
      les deux langues. Les libellés système acceptent aussi les noms anglais et français, si bien
      que `in:sent` trouve également les messages rangés dans Envoyés.
  - q: Pourquoi les images de mes e-mails ne s'affichent-elles pas ?
    a: >-
      Mbox Viewer bloque par défaut les images chargées depuis Internet pour protéger votre vie
      privée. Cliquez sur **Afficher les images** au-dessus d'un message pour les charger dans ce
      message, ou cochez **Toujours afficher les images distantes** dans les Paramètres pour
      lever le blocage partout.
  - q: Comment retrouver le volet de lecture après l'avoir masqué ?
    a: >-
      Cochez **Afficher le volet de lecture** dans la section **Lecture** des Paramètres. Le bouton
      **Afficher le volet de lecture** de la barre du haut produit le même effet.
  - q: Existe-t-il un mode sombre ?
    a: >-
      Oui. Mbox Viewer suit l'apparence claire ou sombre de votre système d'exploitation.
      L'application n'a pas de réglage de thème à part, et c'est dans les réglages du système que
      vous changez l'apparence.
  - q: Les options de lecture sont-elles aussi dans settings.json ?
    a: >-
      Non. **Afficher le volet de lecture** et **Toujours afficher les images distantes** sont
      conservées dans le stockage local de la fenêtre de l'application. Seuls la langue et les
      options du serveur MCP vont dans `settings.json`.
---

Mbox Viewer affiche son interface en français ou en anglais. Il suit par défaut la langue de
votre système d'exploitation, et la section **Langue** des **Paramètres** permet d'imposer l'une
des deux. La même fenêtre regroupe deux préférences de lecture. La première affiche ou masque le
volet de lecture, et la seconde décide si les images distantes se chargent dans les e-mails HTML.

## Comment ouvrir les Paramètres ?

Trois chemins mènent à la fenêtre **Paramètres**.

- Cliquez sur le bouton en forme d'engrenage, tout à droite de la barre du haut.
- Sur macOS, choisissez **Mbox Viewer › Préférences…** ou appuyez sur `⌘,`.
- Sur Windows, choisissez **Fichier › Paramètres…** ou appuyez sur `Ctrl+,`.

Pour refermer la fenêtre, appuyez sur `Échap` ou cliquez sur le bouton **Fermer** en haut à
droite. Chaque option est enregistrée dès que vous la modifiez, et la fenêtre n'a donc pas de
bouton Enregistrer.

<!-- screenshot: settings-language-fr.png -->

## Comment changer de langue ?

1. Ouvrez les **Paramètres**.
2. Dans la section **Langue**, cliquez sur **English** ou sur **Français**.
3. Toute l'application change de langue aussitôt, et vous n'avez rien à redémarrer.

Pour revenir à la détection automatique, cliquez sur **Langue du système**. Entre parenthèses,
l'option indique la langue que le système donne en ce moment. Sur un Mac réglé en français, elle
affiche **Langue du système (Français)**.

D'après le texte placé sous les options, le choix s'applique immédiatement à toute
l'application et à ses menus. Il est enregistré dans `settings.json` et vous le retrouvez à la
prochaine ouverture de l'application.

## Que change le réglage de langue ?

Il change tous les textes que l'application écrit elle-même.

| Partie de l'application | Ce qui change |
|---|---|
| Interface | Les boutons, les menus de la fenêtre, les boîtes de dialogue, l'aide et les messages d'erreur passent dans la langue choisie. |
| Menus natifs | La barre des menus est reconstruite dans la nouvelle langue. Sur macOS, **Preferences…** devient **Préférences…**, et sur Windows **Settings…** devient **Paramètres…**. |
| Boîtes de dialogue natives | La fenêtre qui ouvre les fichiers mbox affiche son titre dans la langue choisie. |
| Dates et nombres | Les dates, les heures et les nombres suivent les conventions de la langue choisie. |

D'autres éléments ne dépendent jamais de la langue de l'interface. Le contenu de vos messages
reste tel qu'il a été écrit. Les libellés Gmail gardent le nom qu'ils avaient dans l'export. Les
opérateurs de recherche comme `from:` et `label:` portent le même nom en français et en anglais.

> Remarque : Les libellés système comprennent les deux langues, quelle que soit celle de l'interface.
> La requête `in:sent` trouve les messages rangés dans Sent, Envoyés ou Messages envoyés, et
> `in:trash` trouve Trash et Corbeille.

## Comment Langue du système choisit-elle ?

**Langue du système** lit la langue préférée de votre système d'exploitation. Quand cette langue
commence par `fr` (par exemple `fr-FR` ou `fr-CA`), l'application passe en français. Dans tous
les autres cas, elle reste en anglais. Les menus natifs suivent la même règle que la fenêtre.

Si votre système est en français et que vous préférez l'application en anglais, choisissez
**English** dans les Paramètres. Un choix explicite l'emporte toujours sur la langue du système.

## Comment afficher ou masquer le volet de lecture ?

La section **Lecture** des Paramètres contient la case **Afficher le volet de lecture**. Cette
case est cochée par défaut.

- Quand la case est cochée, la liste des messages et le volet de lecture se partagent la
  fenêtre. Le message que vous sélectionnez s'ouvre à droite.
- Quand elle est décochée, la liste occupe toute la largeur. Ouvrir un message remplace la
  liste, et `Échap` la fait revenir.

Le bouton placé à côté de **Ouvrir** dans la barre du haut bascule la même préférence. Son
infobulle indique **Masquer le volet de lecture** ou **Afficher le volet de lecture**.
La page [Le volet de lecture](/docs/reading/reading-pane) décrit ce que le volet affiche.

## Faut-il autoriser les images distantes ?

Laissez les images distantes bloquées tant que vous n'en avez pas besoin. Les e-mails HTML
chargent souvent des images depuis Internet, et l'expéditeur peut s'en servir pour savoir que
vous avez ouvert le message.

Par défaut, le volet de lecture bloque ces images et affiche un avertissement avec deux boutons.

- **Afficher les images** charge les images du message affiché et de lui seul.
- **Toujours afficher les images** désactive le blocage pour tous les messages. Le bouton coche
  **Toujours afficher les images distantes** dans les Paramètres.

> Attention : Quand **Toujours afficher les images distantes** est coché, ouvrir une vieille
> newsletter ou un e-mail publicitaire peut encore contacter le serveur de suivi de l'expéditeur.
> Décochez l'option dans les Paramètres pour bloquer de nouveau les images distantes.

Les images jointes au message lui-même ne sont pas distantes. Elles s'affichent toujours, car
elles proviennent du fichier mbox et ne demandent aucune connexion réseau.

## Où ces préférences sont-elles enregistrées ?

La langue est enregistrée dans `settings.json` avec les options du serveur MCP. Ce fichier se
trouve dans le dossier de données de l'application. Les deux préférences de lecture vivent dans le stockage local de la
fenêtre de l'application et n'apparaissent donc pas dans `settings.json`. La page
[Référence des paramètres](/docs/settings/reference#ou-sont-enregistres-les-parametres) liste
chaque emplacement et chaque champ.
