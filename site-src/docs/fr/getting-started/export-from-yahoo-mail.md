---
title: Exporter depuis Yahoo Mail
description: Exportez Yahoo Mail avec Thunderbird en IMAP, un mot de passe d'application et le module ImportExportTools NG, puis ouvrez les fichiers mbox dans Mbox Viewer.
section: getting-started
order: 6.6
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-thunderbird
  - getting-started/open-your-first-mbox
  - getting-started/export-from-outlook-com
faq:
  - q: Puis-je exporter Yahoo Mail en mbox ?
    a: >-
      Oui. Thunderbird fait la conversion. Ajoutez le compte Yahoo à Thunderbird en IMAP, laissez-le
      télécharger les dossiers, puis exportez chaque dossier en fichier mbox avec le module
      ImportExportTools NG.
  - q: Quel mot de passe Thunderbird demande-t-il pour Yahoo ?
    a: >-
      Il demande un mot de passe d'application. La page des paramètres IMAP de Yahoo en exige un, et
      vous le créez sur la page de sécurité de votre compte Yahoo avec **Créer un mot de passe
      d'application**.
  - q: Quels sont les paramètres IMAP de Yahoo ?
    a: >-
      Le serveur `imap.mail.yahoo.com` répond sur le port 993 avec SSL. Thunderbird trouve en général
      ces valeurs tout seul quand vous saisissez une adresse Yahoo.
  - q: Et le téléchargement de données proposé par Yahoo ?
    a: >-
      Yahoo le décrit dans
      [View and manage data associated with your account](https://help.yahoo.com/kb/SLN28671.html)
      (en anglais) : **Download My Data**, dans les réglages de confidentialité, fournit vos
      informations en JSON, et le courrier passe par une page « Get my data ». Yahoo n'indique pas
      le format du courrier. Ce guide s'appuie donc sur Thunderbird, qui donne des fichiers mbox
      standard.
  - q: Mes dossiers Yahoo sont-ils conservés ?
    a: >-
      Oui. Thunderbird garde un fichier par dossier Yahoo, et chaque fichier que vous ouvrez devient
      une boîte mail dans la barre latérale de Mbox Viewer.
  - q: Ai-je besoin d'ImportExportTools NG ?
    a: >-
      Non. Vous pouvez aussi quitter Thunderbird et copier les fichiers des dossiers hors de son
      profil. Le module ajoute une commande de menu et vous évite de chercher le profil.
  - q: Puis-je retirer le compte de Thunderbird ensuite ?
    a: >-
      Oui. Les fichiers mbox exportés ne dépendent pas de Thunderbird. Retirer le compte de
      Thunderbird ne supprime pas le courrier sur le serveur de Yahoo.
  - q: Mbox Viewer se connecte-t-il à Yahoo ?
    a: >-
      Non. L'application ne se connecte jamais à un serveur de messagerie. Thunderbird fait le
      téléchargement, et Mbox Viewer lit les fichiers présents sur votre disque.
---

Les pages d'aide de Yahoo ne décrivent aucun export d'une boîte vers un fichier de courrier
standard, et la méthode
fiable passe donc par Thunderbird. Créez un mot de passe d'application Yahoo, ajoutez le compte à
Thunderbird en IMAP, laissez-le télécharger les dossiers et exportez chaque dossier en fichier mbox
avec le module ImportExportTools NG. Ouvrez ensuite les fichiers mbox dans Mbox Viewer. Ce guide
décrit Mbox Viewer {{version}}.

## Comment exporter Yahoo Mail avec Thunderbird ?

1. Connectez-vous à la page de sécurité de votre compte Yahoo. Dans la section **Connexions
   externes**, cliquez sur **Créer un mot de passe d'application**, saisissez un nom comme
   Thunderbird et cliquez sur **Générer le mot de passe**. Yahoo décrit ces étapes dans
   [Générer et gérer des mots de passe d'applications tierces](https://fr.aide.yahoo.com/kb/SLN15241.html).
2. Ajoutez le compte à Thunderbird avec votre adresse Yahoo et ce mot de passe d'application. Si
   Thunderbird ne trouve pas les paramètres, saisissez les valeurs du tableau ci-dessous.
3. Activez l'option qui conserve les messages du compte sur cet ordinateur, dans les paramètres de
   synchronisation et d'espace disque du compte. Attendez que les dossiers soient téléchargés.
4. Installez le module [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng).
   Faites un clic droit sur un dossier, ouvrez **ImportExportTools NG**, puis choisissez
   **Exporter les dossiers (mbox)** et **Sous forme de fichier mbox**. Pour garder les
   sous-dossiers, choisissez plutôt **Structuré avec les sous-dossiers**.
5. Ouvrez le fichier exporté dans Mbox Viewer. S'il n'a pas d'extension, ajoutez d'abord `.mbox` à
   son nom.

| Paramètre du serveur | Valeur donnée par Yahoo |
|---|---|
| Serveur IMAP | `imap.mail.yahoo.com` |
| Port | 993 |
| SSL | Obligatoire |
| Mot de passe | Un mot de passe d'application |

Les valeurs viennent de la page de Yahoo
[IMAP server settings for Yahoo Mail](https://help.yahoo.com/kb/SLN4075.html) (en anglais). La page
[Exporter depuis Thunderbird](/docs/getting-started/export-from-thunderbird) explique comment copier
les fichiers des dossiers depuis le profil au lieu d'utiliser le module.

## Et le téléchargement de données de Yahoo ?

Yahoo le décrit dans
[View and manage data associated with your account](https://help.yahoo.com/kb/SLN28671.html) (en
anglais). Dans la partie **Manage Your Information** des réglages de confidentialité, **Download
and view your data** mène à **Download My Data**, où vous choisissez les produits puis demandez le
téléchargement. Yahoo indique que les informations arrivent au format JSON, que le téléchargement
peut demander jusqu'à 30 jours de préparation et qu'il reste disponible 30 jours. Pour le courrier,
la page renvoie à une page « Get my data » sans indiquer le format des messages, et ce guide ne
s'en sert donc pas. Si vous avez un tel téléchargement, ouvrez-le et vérifiez son contenu. Un
fichier `.mbox` s'ouvre directement, et un dossier de fichiers `.eml` s'ouvre comme un dossier.

## Qu'est-ce que j'obtiens dans Mbox Viewer ?

Chaque dossier exporté devient une boîte mail qui porte le nom de son fichier, avec chaque message
et ses pièces jointes. Les suivis et l'état lu de Yahoo ne sont pas lus dans les fichiers. Marquez
donc de nouveau les messages importants avec les [tags](/docs/sort-and-classify/tags).
