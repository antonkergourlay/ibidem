---
title: Exporter depuis Outlook.com
description: Exportez votre courrier Outlook.com ou Hotmail avec Thunderbird en IMAP, ou téléchargez des messages en .eml, puis ouvrez-les dans Mbox Viewer.
section: getting-started
order: 6.2
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-outlook
  - getting-started/export-from-thunderbird
  - getting-started/open-eml-files-and-folders
  - getting-started/open-your-first-mbox
faq:
  - q: Outlook.com propose-t-il un export en mbox ?
    a: >-
      Non. L'export d'une boîte Outlook.com proposé par Microsoft écrit un fichier `.pst` avec
      Outlook pour ordinateur, et Mbox Viewer ne lit pas les fichiers `.pst`. Thunderbird en IMAP
      donne des fichiers mbox à la place.
  - q: Dois-je activer l'IMAP dans Outlook.com ?
    a: >-
      Oui. Microsoft indique que l'accès POP et IMAP est désactivé par défaut. Activez **Laisser les
      appareils et applications utiliser IMAP** dans **Paramètres › Courrier › Transfert et IMAP**,
      puis enregistrez.
  - q: Quel mot de passe Thunderbird demande-t-il ?
    a: >-
      Aucun mot de passe propre. Outlook.com exige l'authentification moderne (OAuth2), et
      Thunderbird ouvre donc une fenêtre de connexion Microsoft où vous vous connectez comme sur le
      web.
  - q: La méthode marche-t-elle pour les adresses Hotmail et Live ?
    a: >-
      Oui. Les adresses Hotmail, Live et MSN sont des comptes Outlook.com, que sert le même serveur
      IMAP.
  - q: Puis-je télécharger un seul message depuis Outlook sur le web ?
    a: >-
      Oui. Sélectionnez le message, cliquez sur **Autres actions**, puis sur **Télécharger**, et
      choisissez le format EML. Le navigateur enregistre le fichier dans son dossier de
      téléchargement, qui est en général Téléchargements.
  - q: Combien de temps dure le téléchargement dans Thunderbird ?
    a: >-
      Cela dépend de la taille de la boîte et de votre connexion. Thunderbird affiche sa progression
      en bas de la fenêtre. Attendez que chaque dossier voulu soit terminé avant d'exporter.
  - q: Mes dossiers Outlook.com sont-ils conservés ?
    a: >-
      Oui. Thunderbird garde un fichier mbox par dossier, et chaque fichier que vous ouvrez devient
      une boîte mail dans la barre latérale de Mbox Viewer.
  - q: Puis-je retirer le compte de Thunderbird ensuite ?
    a: >-
      Oui. Une fois les fichiers mbox exportés et ouverts dans Mbox Viewer, retirer le compte de
      Thunderbird ne les modifie pas. Retirer un compte ne supprime pas non plus le courrier sur le
      serveur.
  - q: Mbox Viewer se connecte-t-il à Outlook.com ?
    a: >-
      Non. L'application ne se connecte jamais à un serveur de messagerie. Thunderbird fait le
      téléchargement, et Mbox Viewer lit les fichiers présents sur votre disque.
---

Outlook.com ne propose aucun export dans un format de fichier standard. Pour une boîte entière,
activez l'IMAP dans Outlook.com, ajoutez le compte à Thunderbird et exportez chaque dossier en
fichier mbox avec le module ImportExportTools NG. Pour quelques messages, téléchargez-les en
fichiers `.eml` depuis Outlook sur le web et ouvrez le dossier qui les contient. Les mêmes
méthodes valent pour les adresses Hotmail et Live. Ce guide décrit Mbox Viewer {{version}}.

## Quelle méthode choisir ?

| Besoin | Méthode | Résultat |
|---|---|---|
| Toute la boîte ou des dossiers entiers | Thunderbird en IMAP | Un fichier mbox par dossier |
| Quelques messages | **Télécharger** dans Outlook sur le web | Un fichier `.eml` par message |
| Des messages déjà ouverts dans le nouvel Outlook pour Windows | **Enregistrer sous** dans le nouvel Outlook | Un fichier par message : Microsoft ne nomme pas le format, vérifiez donc qu'il se termine par `.eml` |

La méthode de Microsoft,
[Exporter votre boîte aux lettres Outlook.com](https://support.microsoft.com/fr-FR/Outlook/export-your-outlook-com-mailbox),
écrit un fichier `.pst` avec Outlook pour ordinateur. Mbox Viewer ne lit pas les fichiers `.pst`,
et ce guide ne s'en sert donc pas.

## Comment exporter toute la boîte avec Thunderbird ?

1. Dans Outlook.com, ouvrez **Paramètres › Courrier › Transfert et IMAP**. Activez **Laisser les
   appareils et applications utiliser IMAP**, puis cliquez sur **Enregistrer**. Microsoft décrit
   ces étapes et les paramètres du serveur sur sa
   [page des paramètres POP, IMAP et SMTP pour Outlook.com](https://support.microsoft.com/fr-fr/office/param%C3%A8tres-pop-imap-et-smtp-pour-outlook-com-d088b986-291d-42b8-9564-9c414e2aa040).
2. Installez Thunderbird et ajoutez le compte avec votre adresse Outlook.com. Thunderbird trouve le
   serveur et ouvre une fenêtre de connexion Microsoft, car Outlook.com exige l'authentification
   moderne.
3. Activez l'option qui conserve les messages du compte sur cet ordinateur, dans les paramètres de
   synchronisation et d'espace disque du compte. Attendez que Thunderbird ait téléchargé les
   dossiers.
4. Installez le module [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng).
   Faites un clic droit sur un dossier, ouvrez **ImportExportTools NG**, puis choisissez
   **Exporter les dossiers (mbox)** et **Sous forme de fichier mbox**.
5. Ouvrez le fichier exporté dans Mbox Viewer. S'il n'a pas d'extension, ajoutez d'abord `.mbox` à
   son nom.

Si vous préférez ne pas installer le module, quittez Thunderbird et copiez les fichiers des
dossiers hors du profil, comme l'explique
[Exporter depuis Thunderbird](/docs/getting-started/export-from-thunderbird).

Si la connexion échoue, le [site d'assistance de Thunderbird](https://support.mozilla.org/fr/products/thunderbird)
donne les étapes à jour pour ajouter un compte.

| Paramètre du serveur | Valeur donnée par Microsoft |
|---|---|
| Serveur IMAP | `outlook.office365.com` |
| Port | 993 |
| Chiffrement | SSL/TLS |
| Authentification | OAuth2 (authentification moderne) |

## Comment télécharger des messages depuis Outlook sur le web ?

1. Ouvrez le message dans Outlook sur le web.
2. Cliquez sur **Autres actions**, puis sur **Télécharger**. Un clic droit sur le message dans la
   liste propose aussi **Télécharger**.
3. Choisissez le format EML quand Outlook propose le choix. Microsoft précise que le message peut
   être enregistré en EML ou en MSG, et Mbox Viewer ne lit que le format EML.
4. Rangez les fichiers téléchargés dans un même dossier et déposez ce dossier sur la fenêtre de
   Mbox Viewer.

Ces étapes viennent de l'onglet Outlook sur le web de la page de Microsoft
[Enregistrer un message en tant que fichier](https://support.microsoft.com/fr-fr/office/enregistrer-un-message-en-tant-que-fichier-4821bcd4-7687-4d6d-a486-b89a291a56e2).
Mbox Viewer importe chaque fichier `.eml` du dossier dans une seule boîte mail, comme le décrit
[Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders).

## Qu'est-ce que j'obtiens dans Mbox Viewer ?

Chaque fichier mbox venu de Thunderbird devient une boîte mail qui porte le nom du fichier. Un
dossier de fichiers `.eml` devient une boîte mail qui porte le nom du dossier. Les messages gardent
leurs en-têtes, leur corps et leurs pièces jointes. Les catégories et les indicateurs d'Outlook.com
ne font pas partie des messages. Classez de nouveau les messages avec les
[tags](/docs/sort-and-classify/tags) si vous en avez besoin.
