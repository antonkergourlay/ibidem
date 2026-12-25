---
title: Exporter depuis Mail iCloud
description: Exportez votre courrier iCloud avec Apple Mail sur un Mac ou avec Thunderbird en IMAP, puis ouvrez les fichiers mbox dans Mbox Viewer.
section: getting-started
order: 6.3
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-apple-mail
  - getting-started/export-from-thunderbird
  - getting-started/open-eml-files-and-folders
faq:
  - q: Puis-je exporter Mail iCloud depuis iCloud.com ?
    a: >-
      Non. Les pages d'aide d'Apple ne décrivent aucun export d'une boîte entière depuis iCloud.com.
      Utilisez Apple Mail sur un Mac, ou Thunderbird sur macOS, Windows ou Linux.
  - q: Quelle est la méthode la plus simple sur un Mac ?
    a: >-
      Apple Mail est la plus simple. Sélectionnez la boîte iCloud dans la barre latérale de Mail,
      choisissez **Boîte aux lettres › Exporter la boîte aux lettres** et déposez le paquet
      `Nom.mbox` exporté sur la fenêtre de Mbox Viewer.
  - q: Comment exporter Mail iCloud sous Windows ou Linux ?
    a: >-
      Ajoutez le compte iCloud à Thunderbird en IMAP avec un mot de passe pour app, laissez-le
      télécharger les dossiers et exportez-les en fichiers mbox avec le module ImportExportTools NG.
  - q: Pourquoi Thunderbird refuse-t-il le mot de passe de mon compte Apple ?
    a: >-
      Mail iCloud exige un mot de passe pour app dans les autres applications de messagerie. Apple
      explique comment le créer, et Thunderbird l'accepte à la place de votre mot de passe habituel.
  - q: La copie des données d'Apple contient-elle mon courrier ?
    a: >-
      Oui. La page d'Apple sur la copie de vos données cite les e-mails parmi les données iCloud et
      indique que le courrier est fourni dans des formats tels que `.eml`. Mbox Viewer ouvre un
      dossier de fichiers `.eml`, et cette copie convient donc aussi.
  - q: Puis-je exporter plusieurs boîtes iCloud à la fois depuis Apple Mail ?
    a: >-
      Oui. Apple Mail exporte chaque boîte sélectionnée dans son propre paquet `.mbox`. Ouvrez chaque
      paquet dans Mbox Viewer, et chacun devient une boîte mail.
  - q: Mes dossiers iCloud sont-ils conservés ?
    a: >-
      Oui. Chaque boîte exportée ou chaque dossier de Thunderbird devient une boîte mail dans la
      barre latérale de Mbox Viewer.
  - q: L'export supprime-t-il quelque chose dans iCloud ?
    a: >-
      Non. Apple Mail et Thunderbird écrivent une copie et laissent le courrier sur le serveur. Mbox
      Viewer lit cette copie et ne se connecte jamais à iCloud.
  - q: Puis-je compresser le fichier exporté pour gagner de la place ?
    a: >-
      Oui. Une copie du fichier `mbox` compressée avec gzip et nommée `Nom.mbox.gz` s'ouvre
      directement. Mbox Viewer la décompresse dans son propre dossier de données avant de
      l'indexer.
---

Les pages d'aide d'Apple ne décrivent aucun export d'une boîte entière depuis iCloud.com. Sur un
Mac, Apple Mail exporte une boîte iCloud avec **Boîte aux lettres › Exporter la boîte aux
lettres**, et Mbox Viewer ouvre directement le paquet exporté. Sous Windows ou Linux, ajoutez le
compte iCloud à Thunderbird en IMAP avec un mot de passe pour app, puis exportez ses dossiers en
fichiers mbox. Les deux méthodes conservent chaque message et ses pièces jointes. Ce guide décrit Mbox Viewer {{version}}.

## Comment exporter avec Apple Mail sur un Mac ?

Le compte iCloud doit d'abord être configuré dans Mail. Le
[guide d'utilisation d'iCloud](https://support.apple.com/fr-fr/guide/icloud/mmdd8d1d47) d'Apple
donne les étapes à jour. Suivez ensuite les étapes qu'Apple donne dans
[Importer ou exporter des boîtes aux lettres dans Mail sur Mac](https://support.apple.com/fr-fr/guide/mail/mlhlp1030/mac) :

1. Dans Mail, sélectionnez une ou plusieurs boîtes iCloud dans la barre latérale.
2. Choisissez **Boîte aux lettres › Exporter la boîte aux lettres**.
3. Choisissez un dossier ou créez-en un nouveau, puis cliquez sur **Choisir**.

Mail écrit un paquet `.mbox` par boîte. Une boîte nommée Travail donne un paquet nommé
`Travail.mbox`. Déposez le paquet sur la fenêtre de Mbox Viewer. L'application ouvre le fichier
`mbox` qu'il contient et donne à la boîte mail le nom du paquet. La page
[Exporter depuis Apple Mail](/docs/getting-started/export-from-apple-mail) détaille ce paquet.

## Comment exporter avec Thunderbird sous Windows ou Linux ?

1. Créez un mot de passe pour app pour votre compte Apple, comme l'explique Apple dans
   [Réglages du serveur Mail iCloud pour les autres applications client de messagerie](https://support.apple.com/fr-fr/102525).
2. Ajoutez le compte iCloud à Thunderbird avec votre adresse iCloud et ce mot de passe. Si
   Thunderbird ne trouve pas les réglages, saisissez les valeurs du tableau ci-dessous.
3. Activez l'option qui conserve les messages du compte sur cet ordinateur, dans les paramètres de
   synchronisation et d'espace disque du compte. Attendez que les dossiers soient téléchargés.
4. Installez le module [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng).
   Faites un clic droit sur un dossier, ouvrez **ImportExportTools NG**, puis choisissez
   **Exporter les dossiers (mbox)** et **Sous forme de fichier mbox**.
5. Ouvrez le fichier exporté dans Mbox Viewer. S'il n'a pas d'extension, ajoutez d'abord `.mbox` à
   son nom.

| Réglage du serveur | Valeur donnée par Apple |
|---|---|
| Serveur IMAP | `imap.mail.me.com` |
| Port | 993 |
| Protocole SSL | Obligatoire |
| Nom d'utilisateur | En général la partie de votre adresse placée avant le @ |
| Mot de passe | Un mot de passe pour app |

La même méthode fonctionne sur un Mac si vous préférez Thunderbird à Apple Mail.

## Puis-je utiliser la copie de mes données fournie par Apple ?

Apple vous permet de demander une copie des données associées à votre compte Apple depuis sa page
Données et confidentialité. La page d'Apple
[Obtenir une copie des données associées à votre compte Apple](https://support.apple.com/fr-fr/102208)
cite les e-mails parmi les données iCloud. Elle indique aussi que le courrier est fourni dans des
formats tels que `.eml`. Une fois le téléchargement décompressé, ouvrez dans Mbox Viewer le dossier
qui contient les fichiers `.eml`. L'application importe chaque fichier `.eml` du dossier et de ses
sous-dossiers. Apple prépare la copie après avoir vérifié votre identité, et le téléchargement
reste disponible 14 jours.

## Qu'est-ce que j'obtiens dans Mbox Viewer ?

| Élément | Dans Mbox Viewer |
|---|---|
| Messages et pièces jointes | Chaque message de la boîte exportée, avec ses pièces jointes |
| Boîtes | Une boîte mail par paquet exporté ou par dossier de Thunderbird |
| Drapeaux et couleurs posés dans Mail | Non lus. Utilisez les [tags](/docs/sort-and-classify/tags) à la place |
| Libellés | Aucun, car iCloud utilise des dossiers et non des libellés |
