---
title: Exporter depuis Microsoft 365, Exchange ou Zimbra
description: Sortez votre courrier professionnel de Microsoft 365, Exchange ou Zimbra en fichiers .eml ou mbox, avec Outlook, Thunderbird ou le client web Zimbra.
section: getting-started
order: 6.7
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-outlook
  - getting-started/export-from-outlook-com
  - getting-started/open-eml-files-and-folders
  - getting-started/export-from-thunderbird
faq:
  - q: Puis-je exporter ma boîte Microsoft 365 en mbox ?
    a: >-
      Oui, avec Thunderbird, quand votre organisation autorise l'IMAP. Ajoutez le compte à
      Thunderbird, laissez-le télécharger les dossiers et exportez chacun d'eux en fichier mbox avec
      ImportExportTools NG.
  - q: Que faire si mon organisation bloque l'IMAP ?
    a: >-
      Téléchargez les messages utiles en fichiers `.eml` depuis Outlook sur le web. Pour une boîte
      entière, adressez-vous à votre administrateur, qui décide des accès autorisés.
  - q: Mon administrateur m'a donné un fichier .pst. Mbox Viewer peut-il l'ouvrir ?
    a: >-
      Non. Mbox Viewer ne lit pas les fichiers `.pst`. Demandez les messages en fichiers `.eml`, ou
      ouvrez le fichier `.pst` dans Outlook classique et suivez les méthodes du guide Outlook.
  - q: Que contient l'export de Zimbra ?
    a: >-
      C'est une archive `.tgz` dans laquelle chaque e-mail est un fichier `.eml`. Les contacts
      sont des fichiers `.vcf` et les agendas des fichiers `.appt.meta`, que Mbox Viewer ignore.
  - q: Mbox Viewer peut-il ouvrir directement le fichier .tgz de Zimbra ?
    a: >-
      Non. Mbox Viewer ouvre les archives `.zip` et les fichiers `.gz` qui contiennent un seul
      fichier mbox, pas une archive `.tgz` de nombreux fichiers. Décompressez d'abord l'archive,
      puis ouvrez le dossier.
  - q: Comment décompresser un fichier .tgz ?
    a: >-
      Sur macOS, double-cliquez dessus dans le Finder. Sous Windows 10 et 11, lancez `tar -xzf`
      suivi du nom du fichier dans l'invite de commandes, qui écrit les fichiers dans le dossier
      courant.
  - q: Les dossiers Zimbra sont-ils conservés ?
    a: >-
      Pas sous forme de libellés. Un dossier de fichiers `.eml` devient une seule boîte mail. Ouvrez
      séparément un sous-dossier de l'archive décompressée si vous voulez une boîte mail par dossier
      Zimbra.
  - q: Ai-je le droit d'exporter mon courrier professionnel ?
    a: >-
      Vérifiez d'abord les règles de votre organisation. Le courrier professionnel relève souvent de
      politiques de conservation et de confidentialité, et un export le copie hors des systèmes que
      votre organisation contrôle.
---

Le courrier professionnel sur Microsoft 365, Exchange ou Zimbra reste sur le serveur de votre
organisation, et Mbox Viewer en a besoin sous forme de fichiers. Sur Microsoft 365 et Exchange,
téléchargez les messages en fichiers `.eml` depuis Outlook sur le web, ou exportez des dossiers
entiers avec Thunderbird quand l'IMAP est autorisé. Sur Zimbra, le client web exporte le compte dans
une archive `.tgz` de fichiers `.eml`. Décompressez-la et ouvrez le dossier. Ce guide décrit Mbox
Viewer {{version}}.

> Attention : Le courrier professionnel relève souvent de politiques de conservation et de
> confidentialité. Vérifiez ce que votre organisation autorise avant de le copier sur votre
> ordinateur.

## Comment exporter depuis Microsoft 365 ou Exchange ?

| Méthode | Quand l'utiliser | Résultat |
|---|---|---|
| **Autres actions › Télécharger** dans Outlook sur le web | Pour quelques messages | Un fichier `.eml` par message |
| **Autres actions › Enregistrer sous** dans le nouvel Outlook pour Windows | Pour quelques messages | Un fichier par message : Microsoft ne nomme pas le format, vérifiez donc qu'il se termine par `.eml` |
| Thunderbird en IMAP | Pour des dossiers entiers, quand l'IMAP est autorisé | Un fichier mbox par dossier |

Microsoft donne les étapes d'enregistrement pour chaque Outlook dans
[Enregistrer un message en tant que fichier](https://support.microsoft.com/fr-fr/office/enregistrer-un-message-en-tant-que-fichier-4821bcd4-7687-4d6d-a486-b89a291a56e2).
Choisissez EML quand Outlook propose un choix de format, car Mbox Viewer ne lit pas les fichiers
`.msg`. Rangez les fichiers enregistrés dans un même dossier et déposez-le sur la fenêtre de Mbox
Viewer. La page [Exporter depuis Outlook pour Windows et Mac](/docs/getting-started/export-from-outlook)
détaille chaque version d'Outlook.

## Comment utiliser Thunderbird avec Microsoft 365 ?

1. Demandez à votre administrateur si l'IMAP est autorisé pour votre boîte. Une organisation peut
   le désactiver.
2. Ajoutez le compte à Thunderbird avec votre adresse professionnelle. Pour Microsoft 365,
   Thunderbird ouvre la fenêtre de connexion Microsoft de votre organisation. Pour un serveur
   Exchange interne, demandez le nom du serveur IMAP à l'administrateur.
3. Activez l'option qui conserve les messages du compte sur cet ordinateur, dans les paramètres de
   synchronisation et d'espace disque du compte. Attendez que les dossiers soient téléchargés.
4. Installez le module [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng).
   Faites un clic droit sur un dossier, ouvrez **ImportExportTools NG**, puis choisissez
   **Exporter les dossiers (mbox)** et **Sous forme de fichier mbox**.
5. Ouvrez le fichier exporté dans Mbox Viewer. S'il n'a pas d'extension, ajoutez d'abord `.mbox` à
   son nom.

Le [site d'assistance de Thunderbird](https://support.mozilla.org/fr/products/thunderbird) donne
les étapes à jour pour ajouter un compte.

## Comment exporter depuis Zimbra ?

Le guide de la communauté Zextras
[How to Import/Export Account Data in Zimbra](https://community.zextras.com/how-to-import-export-account-data-in-zimbra/)
(en anglais) décrit l'export du client web. Les intitulés ci-dessous sont ceux de l'interface
anglaise :

1. Connectez-vous au client web Zimbra et ouvrez l'onglet **Preferences**.
2. Sélectionnez **Import / Export** dans le volet de gauche.
3. Sous **Export**, réglez le type sur **Account**.
4. Choisissez le dossier à exporter dans le champ **Source**.
5. Si vous le souhaitez, ouvrez **Advanced settings** pour filtrer par type de données, par période
   ou par recherche.
6. Cliquez sur **Export**.

Le navigateur télécharge un fichier `.tgz`. Chaque e-mail y est un fichier `.eml`, chaque contact
un fichier `.vcf` et chaque agenda un fichier `.appt.meta`. Les menus peuvent varier selon
l'édition de Zimbra qu'utilise votre organisation, et ses pages d'aide donnent les intitulés à
jour.

## Comment ouvrir l'archive Zimbra dans Mbox Viewer ?

1. Décompressez le fichier `.tgz` dans un dossier vide. Sur macOS, double-cliquez dessus dans le
   Finder. Sous Windows 10 et 11, ouvrez l'invite de commandes dans un dossier vide et lancez
   `tar -xzf` suivi du chemin du fichier.
2. Déposez le dossier décompressé sur la fenêtre de Mbox Viewer, ou choisissez **Fichier › Ouvrir
   un dossier…**.

Mbox Viewer importe chaque fichier `.eml` du dossier et de ses sous-dossiers dans une seule boîte
mail qui porte le nom du dossier. Il ignore les contacts, les agendas et tout fichier d'une autre
extension. Pour obtenir une boîte mail par dossier Zimbra, ouvrez séparément chaque sous-dossier de
l'archive décompressée. Les règles de l'import se trouvent dans
[Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders).

## Qu'est-ce que j'obtiens dans Mbox Viewer ?

| Élément | Dans Mbox Viewer |
|---|---|
| Messages et pièces jointes | Chaque message exporté, avec ses pièces jointes |
| Dossiers du serveur | Une boîte mail par fichier mbox ou par dossier ouvert |
| Catégories, indicateurs et tags Zimbra | Non lus. Utilisez les [tags](/docs/sort-and-classify/tags) à la place |
| Contacts et agendas | Ignorés |
