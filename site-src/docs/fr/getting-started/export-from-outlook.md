---
title: Exporter depuis Outlook pour Windows et Mac
description: Enregistrez vos messages Outlook en .eml depuis le nouvel Outlook ou Outlook sur le web, ou exportez un compte entier avec Thunderbird.
section: getting-started
order: 6.1
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-outlook-com
  - getting-started/export-from-exchange-or-zimbra
  - getting-started/export-from-thunderbird
  - getting-started/open-eml-files-and-folders
faq:
  - q: Mbox Viewer peut-il ouvrir un fichier .pst ?
    a: >-
      Non. Un fichier `.pst` est une base de données dans un format propre à Outlook, pas une suite
      de messages standard, et le lire demanderait de réimplémenter ce format. Enregistrez plutôt
      les messages en fichiers `.eml` ou passez par Thunderbird.
  - q: Mbox Viewer peut-il ouvrir des fichiers .msg ?
    a: >-
      Non. Le `.msg` est un format d'Outlook. Téléchargez le message en `.eml` depuis Outlook sur le
      web, ou passez par Thunderbird pour des dossiers entiers.
  - q: Quel Outlook produit des fichiers .eml ?
    a: >-
      Outlook sur le web est celui que Microsoft documente : sa commande **Télécharger** enregistre un
      message en `.eml` ou en `.msg`. La page de Microsoft sur le nouvel Outlook pour Windows montre
      une commande **Enregistrer sous** sans nommer le format, et elle n'a pas de partie pour Outlook
      pour Mac. Thunderbird donne des fichiers mbox pour tout compte qu'il lit sur un serveur.
  - q: Comment exporter un compte Outlook entier ?
    a: >-
      Ajoutez le compte à Thunderbird, laissez-le télécharger les dossiers et exportez chaque dossier
      en fichier mbox. La méthode convient à tout compte qu'Outlook lit sur un serveur, comme
      Outlook.com, Microsoft 365 ou un compte IMAP.
  - q: Que faire d'une ancienne archive .pst dont le courrier n'est plus sur aucun serveur ?
    a: >-
      Ouvrez le fichier `.pst` dans Outlook classique, puis déplacez ses messages vers un compte que
      Thunderbird lit en IMAP, ou enregistrez-les en `.eml` depuis le nouvel Outlook. Mbox Viewer ne
      lit pas le fichier `.pst` lui-même.
  - q: Outlook pour Mac exporte-t-il en mbox ?
    a: >-
      Non. Microsoft ne documente que le format `.olm` pour les exports d'Outlook pour Mac
      (ancienne version), et Mbox Viewer ne le lit pas. Ajoutez plutôt le compte à Thunderbird et
      exportez ses dossiers en fichiers mbox.
  - q: Les catégories et les indicateurs d'Outlook sont-ils conservés ?
    a: >-
      Non. Un fichier `.eml` contient le message tel qu'il a été envoyé, sans les catégories, les
      indicateurs ni le dossier où il se trouvait. Utilisez les tags et les dossiers virtuels de Mbox
      Viewer pour classer de nouveau les messages.
  - q: Les pièces jointes accompagnent-elles les messages enregistrés ?
    a: >-
      Oui. Un fichier `.eml` contient le message entier avec ses pièces jointes. Mbox Viewer les
      liste dans le volet de lecture et indexe le texte des documents comme les PDF et les fichiers
      Word.
  - q: Faut-il qu'Outlook soit installé pour lire les fichiers ensuite ?
    a: >-
      Non. Une fois les messages en fichiers `.eml` ou mbox, Mbox Viewer les lit sans Outlook, sur
      macOS, Windows ou Linux.
---

Mbox Viewer lit les fichiers `.eml` et les fichiers mbox, pas les fichiers `.pst`, `.ost`, `.olm`
ou `.msg` d'Outlook. Pour quelques messages, enregistrez-les en fichiers `.eml`, rangez-les dans un
dossier et ouvrez ce dossier. Pour un compte entier, ajoutez-le à Thunderbird et exportez chaque
dossier en fichier mbox. La méthode dépend de la version d'Outlook que vous utilisez. Ce guide décrit Mbox Viewer {{version}}.

## Quelle version d'Outlook ai-je ?

| Outlook | Comment il enregistre un message | Méthode pour Mbox Viewer |
|---|---|---|
| Nouvel Outlook pour Windows | **Autres actions › Enregistrer sous** (Microsoft ne nomme pas le format) | Enregistrez les messages en `.eml` si c'est proposé, ou passez par Thunderbird |
| Outlook classique pour Windows | **Fichier › Enregistrer sous** dans un message ouvert | Passez par Thunderbird |
| Outlook pour Mac | Aucun export `.eml` documenté par Microsoft | Passez par Thunderbird |
| Outlook sur le web | **Autres actions › Télécharger**, en `.eml` ou en `.msg` | Voir [Exporter depuis Outlook.com](/docs/getting-started/export-from-outlook-com) |

Microsoft décrit le nouvel Outlook, Outlook classique et Outlook sur le web dans
[Enregistrer un message en tant que fichier](https://support.microsoft.com/fr-fr/office/enregistrer-un-message-en-tant-que-fichier-4821bcd4-7687-4d6d-a486-b89a291a56e2).
Cette page donne les chemins de menu à jour. Elle n'a pas de partie pour Outlook pour Mac.

## Comment enregistrer des messages depuis le nouvel Outlook pour Windows ?

1. Sélectionnez le message dans la liste.
2. Cliquez sur **Autres actions** (les trois points à côté de **Répondre**), puis sur
   **Enregistrer sous**. Un clic droit sur le message dans la liste propose aussi
   **Enregistrer sous**.
3. Si Outlook propose un choix de format, choisissez EML. La page de Microsoft ne nomme pas le
   format qu'écrit **Enregistrer sous** : vérifiez que le fichier enregistré se termine par `.eml`.
4. Choisissez un dossier comme `Documents/Export Outlook` et enregistrez.

Répétez ces étapes pour chaque message et enregistrez chaque fichier dans le même dossier.
Déposez ensuite le dossier sur la fenêtre de Mbox Viewer, ou choisissez **Fichier › Ouvrir un
dossier…**. L'application importe chaque fichier `.eml` du dossier dans une boîte mail qui porte le
nom du dossier. Si les fichiers se terminent par `.msg`, passez par Thunderbird comme ci-dessous.

## Comment sortir des messages d'Outlook pour Mac ?

Passez par Thunderbird comme ci-dessous. Le seul format d'export que Microsoft documente pour
Outlook pour Mac est le `.olm`, dans
[Exporter des éléments vers un fichier d'archive dans Outlook pour Mac](https://support.microsoft.com/fr-fr/office/281a62bf-cc42-46b1-9ad5-6bda80ca3106),
et Mbox Viewer ne lit pas les fichiers `.olm`.

Des guides d'éditeurs tiers, comme le
[guide de CodeTwo sur l'enregistrement des e-mails en fichiers](https://www.codetwo.com/kb/export-email-to-file/)
(en anglais), indiquent qu'un glisser des messages de la liste d'Outlook pour Mac vers un dossier
du Finder écrit un fichier `.eml` par message. Microsoft ne le documente pas, et le résultat peut
dépendre de la version d'Outlook pour Mac. Si cela fonctionne sur votre Mac, déposez ce dossier sur
la fenêtre de Mbox Viewer.

## Que faire avec Outlook classique pour Windows ?

Outlook classique enregistre un message en fichier `.msg` quand vous le faites glisser vers un
dossier. Sa commande **Fichier › Enregistrer sous** propose le format de message Outlook, le HTML
et le texte. Aucun de ces formats n'est le `.eml`. Deux méthodes fonctionnent :

- Suivez la méthode Thunderbird ci-dessous, qui exporte des dossiers entiers d'un coup.
- Ouvrez le même compte dans le nouvel Outlook pour Windows et enregistrez les messages en suivant
  les étapes ci-dessus, s'il les enregistre en `.eml`.

## Comment exporter un compte entier avec Thunderbird ?

Thunderbird est un client de messagerie gratuit qui range chaque dossier dans un fichier mbox. Il
lit le compte sur le serveur. La méthode convient donc à Outlook.com, à Microsoft 365, à Exchange
quand l'IMAP est activé et à tout compte IMAP.

1. Installez Thunderbird et ajoutez le compte. Thunderbird trouve les paramètres du serveur pour la
   plupart des fournisseurs. Le [site d'assistance de Thunderbird](https://support.mozilla.org/fr/products/thunderbird)
   donne les étapes à jour pour ajouter un compte.
2. Laissez Thunderbird télécharger les dossiers. Activez l'option qui conserve les messages du
   compte sur cet ordinateur, dans les paramètres de synchronisation et d'espace disque du compte,
   pour que chaque dossier contienne tous ses messages.
3. Installez le module [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng).
   Faites un clic droit sur un dossier, ouvrez **ImportExportTools NG**, puis choisissez
   **Exporter les dossiers (mbox)** et **Sous forme de fichier mbox**.
4. Ouvrez le fichier exporté dans Mbox Viewer. S'il n'a pas d'extension, ajoutez d'abord `.mbox` à
   son nom.

La page [Exporter depuis Thunderbird](/docs/getting-started/export-from-thunderbird) présente les
autres façons d'obtenir les fichiers mbox. Vous pouvez par exemple copier les fichiers depuis le
profil.

## Pourquoi Mbox Viewer ne lit-il pas les fichiers .pst ?

Un fichier `.pst` est une base de données dans un format propre à Outlook, pas une suite de
messages standard, et le lire demanderait de réimplémenter ce format dans une application conçue
pour les fichiers mbox. Les méthodes ci-dessus transforment le même courrier en fichiers `.eml` ou
mbox, qui gardent chaque message et ses pièces jointes.

## Que montre Mbox Viewer des messages Outlook ?

| Élément | Dans Mbox Viewer |
|---|---|
| En-têtes, texte et corps HTML | Affichés dans le volet de lecture, avec les images distantes bloquées par défaut |
| Pièces jointes | Listées dans le volet de lecture et indexées pour la recherche |
| Conversations | Regroupées grâce aux en-têtes `References` et `In-Reply-To` |
| Dossiers Outlook | Perdus dans les fichiers `.eml`. Un export par Thunderbird donne une boîte mail par dossier |
| Catégories et indicateurs | Non conservés |

Classez de nouveau les messages avec les [tags](/docs/sort-and-classify/tags) et les
[dossiers virtuels](/docs/sort-and-classify/virtual-folders).
