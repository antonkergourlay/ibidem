---
title: Exporter depuis Apple Mail
description: Exportez une boîte aux lettres d'Apple Mail et ouvrez son fichier mbox, ou ouvrez directement les fichiers .emlx que Mail garde pour chaque message.
section: getting-started
order: 6
updated: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-icloud-mail
  - getting-started/open-your-first-mbox
  - getting-started/open-eml-files-and-folders
  - getting-started/export-from-gmail
  - getting-started/install-macos
  - mcp/claude-desktop
faq:
  - q: Comment exporter une boîte aux lettres depuis Apple Mail ?
    a: >-
      Sélectionnez la boîte aux lettres dans la barre latérale de Mail et choisissez
      **Boîte aux lettres › Exporter la boîte aux lettres…**. Choisissez un dossier de destination
      et confirmez. Mail crée un dossier qui porte le nom de la boîte suivi de `.mbox`.
  - q: Mbox Viewer peut-il ouvrir directement le dossier Nom.mbox exporté ?
    a: >-
      Oui. Déposez le dossier exporté sur la fenêtre de Mbox Viewer. L'application ouvre le fichier
      nommé `mbox` qu'il contient et donne à la boîte mail le nom du dossier. Un dossier nommé
      `Travail.mbox` donne une boîte mail nommée Travail.
  - q: Quel fichier prendre dans le dossier exporté ?
    a: >-
      Prenez le fichier nommé `mbox`, qui n'a pas d'extension. Il contient tous les messages de la
      boîte exportée. Laissez les autres fichiers du dossier à leur place.
  - q: Pourquoi faut-il renommer le fichier mbox ?
    a: >-
      Mbox Viewer n'ouvre que les fichiers dont le nom se termine par `.mbox` ou `.mbx`. Le nom
      choisi devant l'extension devient aussi le nom de la boîte mail dans la barre latérale.
  - q: Les pièces jointes sont-elles incluses dans un export Apple Mail ?
    a: >-
      Oui. Chaque message exporté garde ses pièces jointes dans le fichier. Mbox Viewer les liste
      dans le volet de lecture, où vous pouvez ouvrir ou enregistrer chacune d'elles.
  - q: Puis-je exporter un compte Gmail que j'utilise dans Apple Mail ?
    a: >-
      Oui, mais Mail exporte une boîte aux lettres à la fois. Google Takeout convient mieux pour
      Gmail, car il exporte tout le compte dans un seul fichier et conserve les libellés, l'état lu
      et les suivis.
  - q: L'export retire-t-il les messages d'Apple Mail ?
    a: >-
      Non. L'export écrit une copie de la boîte aux lettres et laisse les messages dans Mail. Mbox
      Viewer lit ensuite cette copie sans la modifier.
  - q: Puis-je exporter plusieurs boîtes aux lettres et les ouvrir toutes ?
    a: >-
      Oui. Exportez chaque boîte, sortez chaque fichier `mbox` et donnez à chaque copie un nom
      distinct. Sélectionnez toutes les copies dans la fenêtre d'ouverture de Mbox Viewer, et Mbox
      Viewer les indexe deux par deux.
  - q: Puis-je ouvrir les fichiers .emlx d'Apple Mail sans exporter ?
    a: >-
      Oui. Mbox Viewer ouvre un fichier `.emlx` isolé et importe tous les fichiers `.emlx` d'un
      dossier déposé sur sa fenêtre. Copiez d'abord le dossier de la boîte hors de `~/Library/Mail`,
      car macOS protège ce dossier et Mail le modifie sans cesse.
  - q: Puis-je compresser le fichier exporté avant de l'ouvrir ?
    a: >-
      Oui. Une copie compressée avec gzip s'ouvre directement quand son nom se termine par
      `.mbox.gz`. Mbox Viewer la décompresse dans son dossier de données, et le disque doit donc
      toujours avoir la place de la taille complète.
  - q: Pourquoi macOS demande-t-il une autorisation quand un agent IA lit le fichier ?
    a: >-
      macOS protège les dossiers Documents, Bureau et Téléchargements. Quand un client MCP lit une
      boîte mail rangée dans l'un d'eux, macOS pose la question au nom de ce client, Claude par
      exemple, et non au nom de Mbox Viewer.
---

Apple Mail exporte une boîte aux lettres sous la forme d'un dossier nommé `Nom.mbox`, qui contient
un fichier nommé `mbox`. Choisissez **Boîte aux lettres › Exporter la boîte aux lettres…** dans
Mail, puis déposez le dossier exporté sur la fenêtre de Mbox Viewer. Vous pouvez aussi copier le
fichier `mbox` hors du dossier exporté, renommer la copie avec l'extension `.mbox` et l'ouvrir dans
Mbox Viewer. Vous pouvez aussi vous passer de l'export et
ouvrir les fichiers `.emlx` que Mail garde pour chaque message, comme le montre la fin de cette
page.

## Comment exporter la boîte aux lettres depuis Mail ?

1. Dans Apple Mail, sélectionnez la boîte aux lettres dans la barre latérale. L'exemple de cette
   page utilise un dossier nommé Travail.
2. Choisissez **Boîte aux lettres › Exporter la boîte aux lettres…**. La même commande se trouve
   aussi dans le menu qui s'ouvre d'un Contrôle-clic sur la boîte.
3. Choisissez un dossier de destination, le Bureau par exemple, et confirmez.

Mail crée un dossier nommé `Travail.mbox` à l'emplacement choisi. Les messages se trouvent dans le
fichier nommé `mbox` à l'intérieur. Apple décrit l'export dans
[Importer ou exporter des boîtes aux lettres dans Mail sur Mac](https://support.apple.com/fr-fr/guide/mail/mlhlp1030/mac).
Quand vous exportez de nouveau une boîte, Mail ne remplace pas le paquet précédent. Il ajoute un
numéro au nom du nouveau, ce qui donne un nom comme `Travail 3.mbox`.

## Comment sortir le fichier mbox ?

Déposer le dossier exporté `Travail.mbox` sur la fenêtre de Mbox Viewer ouvre le fichier `mbox`
qu'il contient, et la boîte mail s'appelle Travail. Sortez le fichier quand vous voulez en garder
une copie ailleurs. La fenêtre d'ouverture liste les fichiers dont le nom se termine par `.mbox` ou
`.mbx` : la copie doit donc porter l'une de ces extensions.

1. Ouvrez le dossier exporté `Travail.mbox` dans le Finder. Si le Finder l'affiche comme un seul
   élément, faites un Contrôle-clic dessus et choisissez **Afficher le contenu du paquet**.
2. Copiez le fichier nommé `mbox` dans un autre dossier. Documents convient bien.
3. Renommez la copie en `Travail.mbox`. Le Finder vous demande si vous voulez ajouter l'extension,
   et vous confirmez.
4. Ouvrez la copie dans Mbox Viewer en suivant la page
   [Ouvrir votre premier fichier mbox](/docs/getting-started/open-your-first-mbox).

Une seule commande dans le Terminal fait les étapes 1 à 3 :

```sh
cp ~/Desktop/Travail.mbox/mbox ~/Documents/Travail.mbox
```

Dans le Terminal, le Bureau s'appelle `~/Desktop`, même quand macOS est en français.

> Remarque : Le nom de la copie devient le nom de la boîte mail dans la barre latérale de Mbox
> Viewer. Si vous avez plusieurs exports, donnez à chaque copie un nom distinct, comme
> `Travail 2025.mbox` et `Personnel.mbox`.

## Que montre Mbox Viewer d'un export Apple Mail ?

| Élément | Dans Mbox Viewer |
|---|---|
| En-têtes, texte et corps HTML | Le volet de lecture les affiche et bloque par défaut les images distantes. |
| Pièces jointes | Le volet de lecture les liste avec **Ouvrir** et **Enregistrer…**. |
| Photos insérées dans le texte d'un message | Elles apparaissent comme pièces jointes et peuvent être enregistrées. |
| Structure des boîtes aux lettres | Chaque boîte exportée donne un fichier mbox. |
| Drapeaux et couleurs posés dans Mail | Mbox Viewer ne les lit pas. Utilisez plutôt les tags de Mbox Viewer. |

L'export ne contient aucun libellé Gmail, et `label:` n'y trouve donc rien. Classez les messages
avec des [tags](/docs/sort-and-classify/tags) et des
[dossiers virtuels](/docs/sort-and-classify/virtual-folders).

## Où garder le fichier exporté ?

Gardez la copie à un emplacement stable. Mbox Viewer mémorise chaque boîte mail par son emplacement
et affiche **Fichier introuvable** si le fichier est déplacé. Rouvrir le fichier à son nouvel
emplacement ramène ses tags et ses dossiers.

Si vous comptez laisser un agent IA lire la boîte mail, évitez `~/Documents`, `~/Desktop` et
`~/Downloads`. Vous pouvez aussi autoriser le client dans **Réglages Système › Confidentialité et
sécurité › Fichiers et dossiers** quand macOS le demande. La page
[Configurer Claude Desktop](/docs/mcp/claude-desktop) explique la mise en place.

## Puis-je garder l'export compressé ?

Oui. Une copie du fichier `mbox` compressée avec gzip s'ouvre directement quand son nom se termine
par `.mbox.gz` ou `.mbx.gz`. Cette commande du Terminal compresse la copie et garde l'original :

```sh
gzip -k ~/Documents/Travail.mbox
```

Ouvrez `Travail.mbox.gz` dans Mbox Viewer. L'application le décompresse dans son dossier `imports`
avant de l'indexer. Le disque du dossier de données doit donc avoir la place de la taille
décompressée. Comme pour un fichier mbox, la boîte mail affiche **Fichier modifié** quand le
fichier compressé change.

## Puis-je ouvrir directement les fichiers .emlx de Mail ?

Oui. Apple Mail range chaque message dans un fichier `.emlx` sous `~/Library/Mail/`, à l'intérieur
d'un dossier dont le nom commence par `V` suivi d'un numéro qui dépend de la version de macOS.
Chaque boîte aux lettres y est un dossier qui porte son nom suivi de `.mbox`. Ses fichiers `.emlx`
se trouvent dans des sous-dossiers `Messages` placés plus bas dans l'arborescence. Mbox Viewer ouvre ces fichiers
sans passer par un export :

1. Dans le Finder, choisissez **Aller › Aller au dossier…** et saisissez `~/Library/Mail`.
2. Repérez le dossier de la boîte, par exemple `Travail.mbox`, et copiez-le dans Documents.
3. Déposez la copie sur la fenêtre de Mbox Viewer.

Mbox Viewer importe tous les fichiers `.emlx` de la copie, sous-dossiers compris, dans un fichier
mbox qui lui appartient, puis l'indexe. Un fichier `.emlx` isolé s'ouvre de la même façon. Les
règles de l'import sont décrites dans
[Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders).

> Remarque : travaillez sur une copie. macOS protège `~/Library/Mail`, et l'application risque de
> ne pas avoir le droit de le lire. Mail modifie en outre ses fichiers en permanence, ce qui
> marquerait la boîte **Fichier modifié** à répétition.

Un fichier `.emlx` se termine par une liste de propriétés qui contient entre autres les drapeaux
posés dans Mail.
Mbox Viewer ignore cette liste et ne lit que le message. Mail range parfois à part les pièces
jointes d'un message et nomme alors le fichier du message `.partial.emlx`. Un tel message est
importé sans les pièces jointes rangées à part.
