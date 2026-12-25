---
title: Exporter depuis Proton Mail
description: Exportez Proton Mail avec l'outil officiel Proton Mail Export Tool, qui écrit des fichiers .eml que Mbox Viewer ouvre en dossier, ou avec Bridge et Thunderbird.
section: getting-started
order: 6.4
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/open-eml-files-and-folders
  - getting-started/export-from-thunderbird
  - getting-started/where-your-data-lives
faq:
  - q: Proton Mail exporte-t-il dans un format que Mbox Viewer sait lire ?
    a: >-
      Oui. Proton Mail Export Tool enregistre chaque e-mail en fichier `.eml`, avec un fichier
      `.json` de métadonnées à côté. Mbox Viewer ouvre le dossier et importe chaque fichier `.eml`.
  - q: Tout utilisateur de Proton peut-il se servir de l'Export Tool ?
    a: >-
      Oui. Proton indique que l'outil est disponible pour tout le monde, et sa page ne parle ni
      d'offre ni de prix. Il fonctionne sous Windows, macOS et Linux.
  - q: Que deviennent les fichiers .json ?
    a: >-
      Mbox Viewer les ignore. Il n'importe que les fichiers dont le nom se termine par `.eml` ou
      `.emlx`. Les fichiers de métadonnées restent donc sur le disque et n'apparaissent pas comme des
      messages.
  - q: Mes libellés et dossiers Proton sont-ils conservés ?
    a: >-
      Non. Les fichiers `.eml` contiennent les messages eux-mêmes, et Mbox Viewer ne lit pas les
      fichiers `.json` de métadonnées placés à côté. Tous les messages de l'export arrivent dans une
      seule boîte mail, où vous pouvez les classer de nouveau avec des tags et des dossiers.
  - q: Puis-je utiliser Proton Mail Bridge à la place ?
    a: >-
      Oui, si vous avez un abonnement payant. Bridge permet à Thunderbird de lire le compte en IMAP
      sur votre ordinateur, et Thunderbird exporte ensuite les dossiers en fichiers mbox. Proton
      indique que Bridge n'est disponible qu'avec un abonnement payant qui inclut Proton Mail.
  - q: Les messages exportés sont-ils chiffrés ?
    a: >-
      Non. L'export contient vos messages en clair sur votre disque. Rangez le dossier dans un
      emplacement qui n'est pas synchronisé avec un espace partagé, et supprimez-le quand vous n'en
      avez plus besoin.
  - q: Puis-je mettre un export en pause ?
    a: >-
      Non. Proton précise qu'un export ne peut pas être mis en pause puis repris. Lancez-le quand
      l'ordinateur peut rester allumé jusqu'à la fin de l'export.
  - q: Que se passe-t-il si j'exporte de nouveau plus tard ?
    a: >-
      Un nouvel export écrit un nouveau dossier. Ouvrez-le comme une nouvelle boîte mail, ou
      remplacez l'ancien dossier au même emplacement et choisissez **Réindexer**. Les tags restent
      sur les messages encore présents, car ils sont rattachés au Message-ID.
  - q: Mbox Viewer se connecte-t-il à Proton ?
    a: >-
      Non. L'application ne se connecte jamais à un serveur de messagerie. L'outil d'export ou Bridge
      fait le téléchargement, et Mbox Viewer lit les fichiers présents sur votre disque.
---

Proton Mail propose un outil d'export officiel qui enregistre chaque e-mail en fichier `.eml`, et
Mbox Viewer ouvre ce dossier directement. Lancez Proton Mail Export Tool, choisissez la sauvegarde,
attendez la fin de l'export, puis déposez le dossier écrit par l'outil sur la fenêtre de Mbox
Viewer. Avec un abonnement payant, Proton Mail Bridge et Thunderbird offrent une seconde méthode qui
donne des fichiers mbox. Ce guide décrit Mbox Viewer {{version}}.

## Comment exporter avec Proton Mail Export Tool ?

Proton décrit l'outil dans
[Comment exporter et restaurer des e-mails à l'aide de Proton Mail Export Tool](https://proton.me/fr/support/proton-mail-export-tool).
L'outil fonctionne dans une fenêtre de terminal :

1. Téléchargez l'outil pour votre système depuis cette page et décompressez l'archive.
2. Lancez le fichier `proton-mail-export-cli`.
3. Connectez-vous avec votre nom d'utilisateur, votre mot de passe et votre code à deux facteurs,
   ou votre mot de passe de boîte aux lettres si vous en utilisez un.
4. Choisissez la sauvegarde (Backup), puis gardez l'emplacement proposé ou saisissez un autre
   chemin.
5. Attendez le message `Export finished`.

Par défaut, l'outil crée un dossier qui porte votre nom d'utilisateur Proton Mail dans le dossier où
vous l'avez téléchargé. Ce dossier contient les fichiers `.eml` et leurs fichiers `.json` de
métadonnées.

## Comment ouvrir l'export dans Mbox Viewer ?

1. Déposez le dossier de l'export sur la fenêtre de Mbox Viewer, ou choisissez **Fichier › Ouvrir
   un dossier…** (`⌘⇧O` sur macOS, `Ctrl+Maj+O` sur Windows).
2. Attendez la fin de l'import et de l'indexation.

Mbox Viewer parcourt le dossier et ses sous-dossiers. Il importe chaque fichier `.eml` et ignore les
fichiers `.json`. La boîte mail porte le nom du dossier. Les règles de l'import, dont la limite de
500 000 fichiers de messages par dossier, se trouvent dans
[Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders).

> Attention : L'export contient votre courrier en clair. Gardez-le hors des dossiers partagés ou
> synchronisés, et supprimez-le quand vous n'en avez plus besoin. La copie importée que garde Mbox
> Viewer se trouve dans le [dossier de données](/docs/getting-started/where-your-data-lives).

## Comment exporter avec Proton Mail Bridge et Thunderbird ?

[Proton Mail Bridge](https://proton.me/fr/mail/bridge) fonctionne sur votre ordinateur et permet à
un client de messagerie comme Thunderbird de lire votre compte Proton en IMAP. Proton indique que
Bridge n'est disponible qu'avec un abonnement payant qui inclut Proton Mail.

1. Installez Bridge et connectez-vous à votre compte Proton dans Bridge.
2. Ajoutez le compte à Thunderbird avec le mot de passe affiché dans les détails de la boîte aux
   lettres de Bridge. N'utilisez pas votre mot de passe Proton à cet endroit. Proton donne les
   étapes dans son
   [guide de configuration de Bridge avec Thunderbird](https://proton.me/fr/support/protonmail-bridge-clients-windows-thunderbird),
   y compris l'exception de certificat que Thunderbird vous demande de confirmer.
3. Activez l'option qui conserve les messages du compte sur cet ordinateur, dans les paramètres de
   synchronisation et d'espace disque du compte. Attendez que les dossiers soient téléchargés.
4. Exportez chaque dossier avec le module
   [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng). Faites un clic
   droit sur le dossier, ouvrez **ImportExportTools NG**, puis choisissez
   **Exporter les dossiers (mbox)** et **Sous forme de fichier mbox**.
5. Ouvrez le fichier mbox dans Mbox Viewer. S'il n'a pas d'extension, ajoutez d'abord `.mbox` à
   son nom.

Cette méthode donne une boîte mail par dossier exporté.

## Qu'est-ce que j'obtiens dans Mbox Viewer ?

| Élément | Export Tool | Bridge et Thunderbird |
|---|---|---|
| Messages et pièces jointes | Chaque message, avec ses pièces jointes | Chaque message téléchargé, avec ses pièces jointes |
| Boîtes | Une boîte mail pour tout l'export | Une boîte mail par dossier exporté |
| Dossiers Proton | Non lus | Conservés en boîtes mail distinctes |
| État lu et suivis | Non lus | Non lus |
