---
title: Exporter des messages
description: Exportez un dossier ou des messages sélectionnés de Mbox Viewer en fichier .mbox ou en zip de fichiers .eml. Un export contient 10 000 messages et 2 Gio.
section: sort-and-classify
order: 4
updated: 2026-12-06
published: 2026-12-03
related:
  - sort-and-classify/virtual-folders
  - sort-and-classify/dynamic-folders
  - sort-and-classify/multiple-selection
  - getting-started/open-eml-files-and-folders
  - about/command-line
  - command-line/extract-from-an-archive
screenshots:
  - file: folder-context-menu.png
    alt: >-
      Le menu contextuel du dossier dynamique Atlas files est ouvert dans la barre latérale
      (interface en anglais). Il propose Refresh, Edit query… et Rename en haut, les deux entrées
      d'export au milieu et Delete… en bas.
    caption: >-
      Les deux entrées d'export se trouvent au milieu du menu qu'ouvre un clic droit sur un dossier.
  - file: export-selection-menu.png
    alt: >-
      Deux messages sont sélectionnés dans la liste et leur menu contextuel est ouvert (interface en
      anglais). Le sous-menu Export selected messages affiche les entrées As .mbox… et As a zip of
      .eml… à côté du menu.
    caption: >-
      L'en-tête de la liste indique le nombre de messages sélectionnés, et le sous-menu les exporte
      tous dans un seul fichier.
faq:
  - q: Comment exporter un dossier ?
    a: >-
      Faites un clic droit sur le dossier dans la barre latérale et choisissez **Exporter en
      .mbox…** ou **Exporter en zip de .eml…**. Choisissez un nom et un emplacement dans la fenêtre
      d'enregistrement : l'application écrit tous les messages du dossier dans ce fichier.
  - q: Comment exporter seulement quelques messages ?
    a: >-
      Sélectionnez les messages dans la liste, faites un clic droit sur la sélection et ouvrez
      **Exporter les messages sélectionnés**. Choisissez l'un des deux formats, puis le fichier dans
      la fenêtre d'enregistrement.
  - q: L'export modifie-t-il ma boîte mail ?
    a: >-
      Non. L'application lit seulement le fichier de la boîte mail et écrit un nouveau fichier à
      l'endroit que vous choisissez. Votre fichier `.mbox`, son index, ses tags et ses dossiers
      restent tels quels.
  - q: Combien de messages un export peut-il contenir ?
    a: >-
      Un export contient au plus 10 000 messages et 2 Gio de messages. Un export plus gros est
      refusé et ne laisse aucun fichier : découpez le dossier ou la sélection et exportez chaque
      partie.
  - q: Quel format choisir ?
    a: >-
      Choisissez `.mbox` pour ouvrir les messages dans une autre application de messagerie ou de
      nouveau dans Mbox Viewer. Choisissez le zip de fichiers `.eml` pour partager des messages
      isolés ou les ouvrir un par un.
  - q: Mes tags et mes dossiers sont-ils exportés ?
    a: >-
      Non. L'export contient les messages tels qu'ils figurent dans le fichier de la boîte mail. Les
      tags et les dossiers virtuels vivent dans un fichier séparé de l'application et ne sont pas
      écrits dans l'export.
  - q: Puis-je ouvrir un mbox exporté dans Mbox Viewer ?
    a: >-
      Oui. Ouvrez le fichier `.mbox` comme n'importe quelle boîte mail : l'application l'indexe comme
      une nouvelle boîte. Décompressez un zip de fichiers `.eml`, puis ouvrez le dossier obtenu avec
      **Ouvrir un dossier de fichiers .eml**.
  - q: Pourquoi l'application refuse-t-elle ma destination ?
    a: >-
      Le fichier choisi est celui d'une boîte mail que l'application a ouverte, ou il se trouve dans
      un dossier de messages ouvert comme boîte mail ou dans le dossier de données de
      l'application. L'application n'y écrit jamais, et le message nomme la boîte mail concernée :
      choisissez un autre nom ou un autre dossier.
  - q: Puis-je exporter les résultats d'une recherche sans passer par un dossier ?
    a: >-
      Oui. Sélectionnez les résultats chargés et utilisez **Exporter les messages sélectionnés**, ou
      enregistrez la recherche dans un dossier et exportez ce dossier. La ligne de commande exporte
      aussi une requête avec `--export --query`.
  - q: Les messages sont-ils modifiés pendant l'export ?
    a: >-
      Non. Chaque message garde ses octets d'origine, ses en-têtes et ses pièces jointes. Le format
      `.mbox` ajoute la ligne `From ` qui sépare les messages, et les fichiers `.eml` contiennent
      chaque message sans elle.
  - q: Puis-je exporter les messages d'une archive sans l'ajouter à l'application ?
    a: >-
      Oui. La commande `mbox-viewer --extract takeout.zip --query 'from:bank' --out ~/Exports`
      indexe l'archive dans un dossier temporaire privé, écrit l'export puis supprime ce dossier.
      Elle fonctionne pendant que l'application est ouverte et ne laisse rien dans la liste des
      boîtes mail. La page [Extraire les messages qui correspondent à une
      recherche](/docs/command-line/extract-from-an-archive) détaille les options.
---

Mbox Viewer sait écrire les messages d'un dossier virtuel dans un nouveau fichier, et il fait de
même avec les messages que vous sélectionnez. Ce fichier est soit un fichier `.mbox`, soit un
fichier zip qui contient un fichier `.eml` par message. Vous choisissez son nom et son emplacement
dans la fenêtre d'enregistrement de votre système. L'application ne fait que lire votre boîte mail :
l'export ne la modifie jamais. L'export depuis l'application demande Mbox Viewer 0.7.0 ou une version ultérieure.

## Comment exporter un dossier ?

1. Faites un clic droit sur un dossier sous **Dossiers** dans la barre latérale, ou cliquez sur son
   bouton **…**.
2. Choisissez **Exporter en .mbox…** ou **Exporter en zip de .eml…**.
3. Dans la fenêtre d'enregistrement, vérifiez le nom du fichier et choisissez un dossier, puis
   cliquez sur **Enregistrer**.

L'export fonctionne de la même façon sur les dossiers statiques et dynamiques. Un dossier dynamique
exporte les messages de sa dernière actualisation : cliquez d'abord sur **Actualiser** si vous
voulez les résultats les plus récents. La page
[Dossiers dynamiques](/docs/sort-and-classify/dynamic-folders) explique les actualisations.

<!-- screenshot: folder-context-menu.png -->

## Comment exporter des messages sélectionnés ?

1. Sélectionnez les messages dans la liste. La page
   [Sélectionner plusieurs messages](/docs/sort-and-classify/multiple-selection) décrit `⌘`+clic,
   `Maj`+clic et `⌘A`.
2. Faites un clic droit sur la sélection.
3. Ouvrez **Exporter les messages sélectionnés** et choisissez **En .mbox…** ou **En zip de
   .eml…**.
4. Choisissez le fichier dans la fenêtre d'enregistrement.

La sélection ne contient que les messages chargés dans la liste. Pour exporter tous les résultats
d'une recherche, enregistrez-la dans un dossier avec **Enregistrer dans un dossier**, puis exportez
ce dossier.

<!-- screenshot: export-selection-menu.png -->

## Quel format choisir ?

| Format | Fichier | Contenu | Usage |
|---|---|---|---|
| `.mbox` | Un fichier `.mbox` | Chaque message avec ses octets d'origine, précédé d'une ligne de séparation `From ` (variante mboxrd) | Ouvrir les messages dans Mbox Viewer, Thunderbird, Apple Mail ou toute application qui lit le format mbox |
| Zip de `.eml` | Un fichier `.zip` | Un fichier `.eml` par message, nommé `<id>-<objet>.eml` et daté de la date de son message | Partager des messages isolés, les joindre à un ticket ou les ouvrir un par un |

Dans les deux formats, les messages gardent leurs en-têtes, leur corps et leurs pièces jointes.
Dans le format `.mbox`, une ligne du corps qui commence par `From ` reçoit un `>` devant elle, et
tout lecteur mbox le retire. Dans les noms des fichiers `.eml`, l'objet garde ses lettres, ses
chiffres et ses traits d'union, et les autres caractères deviennent `_`.

## Quelles sont les limites ?

| Élément | Limite |
|---|---|
| Messages par export | 10 000 |
| Taille des messages par export | 2 Gio |
| Destination | Tout dossier où vous pouvez écrire, sauf le fichier d'une boîte mail ouverte par l'application, un dossier de messages ouvert comme boîte mail et le dossier de données de l'application |

L'application vérifie le nombre de messages avant d'écrire, et la taille pendant l'écriture.
Au-delà d'une limite, elle affiche une erreur qui indique la limite, et aucun fichier ne reste. Un
dossier vide n'a rien à exporter, et l'application le signale. Découpez un gros dossier avec une
recherche plus étroite, par exemple par année avec `after:` et `before:`, et exportez chaque
partie.

## Où va le fichier, et que se passe-t-il pendant l'écriture ?

La fenêtre d'enregistrement s'ouvre sur votre dossier Téléchargements et propose un nom qui se
termine par `.mbox` ou `.zip`. Le fichier va là où vous l'enregistrez. Pendant l'écriture,
l'application indique qu'un export est en cours. Quand le fichier est complet, une notification
donne le nombre de messages et le chemin du fichier. Son bouton **Afficher dans le dossier** ouvre
le dossier qui contient le fichier dans le Finder ou l'Explorateur.

L'application écrit d'abord un fichier temporaire caché dans le même dossier. Elle ne lui donne son
nom définitif qu'une fois tous les messages écrits : un fichier qui porte ce nom est donc toujours
complet. Quand un export échoue, l'application supprime le fichier temporaire et laisse intact tout
fichier plus ancien du même nom.

> Remarque : L'application refuse d'écrire par-dessus le fichier d'une boîte mail qu'elle a
> ouverte, même si la fenêtre d'enregistrement a proposé de le remplacer. Un export ne peut donc
> jamais vous faire perdre du courrier.

Le refus nomme la boîte mail dont le courrier est en jeu. Une boîte mail ouverte depuis un dossier
de messages protège aussi tout ce dossier et ses sous-dossiers. Une boîte mail ouverte depuis
plusieurs fichiers `.eml` choisis ensemble ne protège que ces fichiers. Vous pouvez donc exporter à
côté d'eux, par exemple dans le dossier Téléchargements qui contient l'un d'eux.

## L'export modifie-t-il la boîte mail ?

Non. L'application ouvre votre boîte mail en lecture seule et y lit chaque message. L'export ne
déplace, ne supprime et ne marque aucun message. Vos tags, vos dossiers virtuels et votre index
restent tels quels, et les messages exportés restent dans la boîte mail.

Les tags et les dossiers virtuels ne sont pas écrits dans l'export, car ils vivent dans un fichier
séparé de l'application. Pour les conserver, sauvegardez le dossier `annotations` décrit dans
[Où sont stockées vos données](/docs/getting-started/where-your-data-lives).

## Comment rouvrir un fichier exporté ?

- Un fichier `.mbox` exporté s'ouvre comme n'importe quelle boîte mail. Cliquez sur **Ouvrir**, ou
  choisissez **Fichier › Ouvrir…**, et sélectionnez le fichier. L'application l'indexe comme une
  nouvelle boîte mail, qui n'a encore ni tags ni dossiers.
- Un zip de fichiers `.eml` doit d'abord être décompressé. Cliquez ensuite sur **Ouvrir un dossier
  de fichiers .eml**, ou choisissez **Fichier › Ouvrir un dossier…**, et sélectionnez le dossier
  décompressé. La page
  [Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders)
  explique l'import.

L'export garde les octets de chaque message, donc un message garde son en-tête Message-ID quand il
en a un. Un tag posé sur un tel message dans la nouvelle boîte mail reste attaché au message même
après une réindexation.

## Peut-on exporter depuis la ligne de commande ou un agent IA ?

Oui. La ligne de commande exporte une requête, une liste d'identifiants ou un dossier avec
`--export`, comme le montre la page [Ligne de commande](/docs/about/command-line). Un agent IA
utilise l'outil `export_messages` du serveur MCP, qui écrit uniquement dans le dossier d'export
choisi dans les Paramètres. La [Référence des outils](/docs/mcp/tools) le décrit. Les deux suivent
les mêmes limites que l'application.
