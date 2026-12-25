---
title: Choisir votre méthode d'export
description: Un seul tableau indique, pour chaque client et service de messagerie, la méthode d'export à suivre, les fichiers obtenus et la façon dont Mbox Viewer les ouvre.
section: getting-started
order: 3.5
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/export-from-gmail
  - getting-started/export-from-outlook
  - getting-started/export-from-outlook-com
  - getting-started/export-from-icloud-mail
  - getting-started/export-from-proton-mail
  - getting-started/open-eml-files-and-folders
faq:
  - q: Quels formats Mbox Viewer ouvre-t-il ?
    a: >-
      Mbox Viewer ouvre les fichiers `.mbox` et `.mbx`, les fichiers `.mbox.gz` et `.mbx.gz`, les
      archives `.zip` qui contiennent des fichiers `.mbox`, les fichiers `.eml` et `.emlx`, les
      dossiers qui en contiennent et les dossiers Maildir. Toute source autre qu'un fichier mbox
      simple est d'abord copiée dans un fichier mbox qui appartient à l'application. Les sources
      `.zip`, `.mbox.gz` et Maildir demandent Mbox Viewer 0.8.0 ou une version ultérieure.
  - q: Quelle méthode conserve le plus d'informations ?
    a: >-
      Google Takeout conserve le plus d'informations, car il écrit les libellés Gmail, l'état lu et
      les conversations dans les messages. Les autres méthodes conservent les messages et leurs
      pièces jointes. Leurs dossiers se perdent, sauf pour les fichiers issus d'un Maildir, dont les
      sous-dossiers deviennent des libellés. Leurs indicateurs se perdent dans tous les cas.
  - q: Mbox Viewer lit-il les fichiers .pst, .ost, .olm ou .msg d'Outlook ?
    a: >-
      Non. Ce sont des formats propres à Outlook, et l'application ne lit que les fichiers de
      messages standard. Enregistrez les messages en fichiers `.eml` ou passez par Thunderbird,
      comme l'expliquent les guides Outlook.
  - q: Pourquoi presque tous les guides parlent-ils de Thunderbird ?
    a: >-
      Thunderbird est gratuit, fonctionne sur macOS, Windows et Linux et se connecte à la plupart des
      services de messagerie en IMAP. Il range chaque dossier dans un fichier mbox. Il transforme
      donc n'importe quel compte IMAP en fichiers que Mbox Viewer sait ouvrir.
  - q: Mbox Viewer peut-il se connecter directement à mon compte de messagerie ?
    a: >-
      Non. L'application ne se connecte jamais à un serveur de messagerie. Elle travaille sur des
      fichiers exportés sur votre ordinateur, et chaque méthode de cette page aboutit donc à un
      fichier ou à un dossier.
  - q: Dois-je décompresser l'archive zip de Google Takeout ?
    a: >-
      Non. Mbox Viewer ouvre le fichier `.zip` tel quel et extrait le fichier mbox qu'il contient
      dans son propre dossier de données. Une archive `.tgz` de Takeout doit être décompressée
      avant.
  - q: Puis-je ouvrir ensemble des exports de plusieurs services ?
    a: >-
      Oui. Chaque export devient une boîte mail distincte dans la barre latérale. Le serveur MCP peut
      chercher dans toutes les boîtes partagées à la fois, et l'application cherche dans une boîte à
      la fois.
  - q: L'export d'un service contient-il mes messages supprimés ?
    a: >-
      Cela dépend du service. Takeout inclut la corbeille et le spam quand vous exportez tout le
      courrier. Une copie IMAP faite avec Thunderbird contient les dossiers que vous téléchargez, y
      compris la corbeille si vous la téléchargez.
  - q: Où vont les copies que fait Mbox Viewer ?
    a: >-
      Elles vont dans le dossier `imports` du dossier de données de l'application, où chaque boîte
      mail reçoit un fichier `.mbox`. Vos fichiers d'origine restent à leur place. **Retirer de la
      liste** supprime la copie et l'index.
---

Chaque client de messagerie exporte à sa façon, et Mbox Viewer ouvre directement les résultats les
plus courants. Cherchez votre client ou votre service dans le tableau ci-dessous, suivez le guide
indiqué, puis ouvrez le résultat avec le bouton **Ouvrir** ou en le déposant sur la fenêtre.
L'application ne se connecte jamais à votre compte. Chaque méthode aboutit donc à un fichier ou à
un dossier sur votre ordinateur. Cette page décrit Mbox Viewer {{version}}.
Mbox Viewer 0.8.0 ou une version ultérieure ouvre directement les archives `.zip`, les fichiers `.mbox.gz` et les
dossiers Maildir, qu'une version plus ancienne refuse.

## Quelle méthode convient à mon client de messagerie ?

| Client ou service | Méthode conseillée | Ce que vous obtenez | Comment Mbox Viewer l'ouvre |
|---|---|---|---|
| Gmail | Google Takeout, avec la messagerie seule ([guide](/docs/getting-started/export-from-gmail)) | Un `.zip` qui contient un fichier `.mbox`, ou plusieurs parties pour une grande boîte | Ouvrez le `.zip` directement, et sélectionnez toutes les parties ensemble |
| Thunderbird | Copie du fichier du dossier, ou module ImportExportTools NG ([guide](/docs/getting-started/export-from-thunderbird)) | Un fichier mbox sans extension, ou un dossier Maildir | Ajoutez `.mbox` à la copie, ou ouvrez le dossier Maildir |
| Apple Mail | **Boîte aux lettres › Exporter la boîte aux lettres** ([guide](/docs/getting-started/export-from-apple-mail)) | Un paquet `Nom.mbox` qui contient un fichier nommé `mbox` | Déposez le paquet sur la fenêtre |
| Outlook pour Windows ou Mac | Passage par Thunderbird, ou fichiers `.eml` du nouvel Outlook pour Windows ([guide](/docs/getting-started/export-from-outlook)) | Des fichiers mbox venus de Thunderbird, ou des fichiers `.eml` | Ouvrez le fichier mbox, ou le dossier de fichiers `.eml` |
| Outlook.com | Thunderbird en IMAP, ou **Télécharger** dans Outlook sur le web ([guide](/docs/getting-started/export-from-outlook-com)) | Des fichiers mbox, ou des fichiers `.eml` | Ouvrez le fichier ou le dossier |
| Mail iCloud | Apple Mail sur un Mac, ou Thunderbird ([guide](/docs/getting-started/export-from-icloud-mail)) | Un paquet `Nom.mbox`, ou des fichiers mbox | Déposez le paquet, ou ouvrez le fichier |
| Proton Mail | Proton Mail Export Tool ([guide](/docs/getting-started/export-from-proton-mail)) | Un dossier de fichiers `.eml` et `.json` | Ouvrez le dossier |
| Fastmail | L'export de courrier de Fastmail, ou Thunderbird ([guide](/docs/getting-started/export-from-fastmail)) | Un `.zip` par dossier, ou des fichiers mbox | Décompressez le zip et ouvrez son contenu, ou ouvrez le fichier mbox |
| Yahoo Mail | Thunderbird en IMAP avec ImportExportTools NG ([guide](/docs/getting-started/export-from-yahoo-mail)) | Des fichiers mbox | Ouvrez le fichier |
| Microsoft 365 et Exchange | Fichiers `.eml` d'Outlook, ou Thunderbird ([guide](/docs/getting-started/export-from-exchange-or-zimbra)) | Des fichiers `.eml`, ou des fichiers mbox | Ouvrez le dossier ou le fichier |
| Zimbra | **Préférences › Import/Export** dans le client web ([guide](/docs/getting-started/export-from-exchange-or-zimbra)) | Une archive `.tgz` de fichiers `.eml` | Décompressez l'archive et ouvrez le dossier |
| Un serveur de messagerie ou un outil de synchronisation | Copie du dossier Maildir ([guide](/docs/getting-started/open-eml-files-and-folders)) | Un dossier avec des sous-dossiers `cur` et `new` | Ouvrez le dossier |

## Quels types de fichiers Mbox Viewer accepte-t-il ?

| Ce que vous ouvrez | Ce que fait Mbox Viewer |
|---|---|
| Fichier `.mbox` ou `.mbx` | Il indexe le fichier sur place, en lecture seule |
| Fichier `.mbox.gz` ou `.mbx.gz` | Il le décompresse dans une copie mbox, puis indexe la copie |
| Archive `.zip` | Il liste les fichiers `.mbox` et `.mbox.gz` qu'elle contient, copie chacun d'eux dans sa propre boîte mail, puis indexe les copies |
| Fichier `.eml` ou `.emlx`, ou plusieurs fichiers `.eml` | Il importe les messages dans une copie mbox |
| Dossier de fichiers `.eml` ou `.emlx` | Il importe chaque fichier de messages du dossier et de ses sous-dossiers |
| Dossier Maildir, avec `cur` ou `new` à l'intérieur | Il importe chaque message et transforme chaque sous-dossier en libellé |
| Paquet `Nom.mbox` d'Apple Mail | Il ouvre le fichier `mbox` qu'il contient |

Le détail de chaque import se trouve dans
[Ouvrir votre premier fichier mbox](/docs/getting-started/open-your-first-mbox) et dans
[Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders).

## Pourquoi la méthode Thunderbird revient-elle si souvent ?

Beaucoup de services n'ont pas de bouton d'export qui écrit des fichiers standard. Thunderbird
comble ce manque. C'est un client de messagerie gratuit pour macOS, Windows et Linux, qui se
connecte à la plupart des services en IMAP et range chaque dossier dans un fichier mbox. La méthode
compte trois étapes :

1. Ajoutez le compte à Thunderbird et laissez-le télécharger les dossiers voulus.
2. Exportez chaque dossier avec le module ImportExportTools NG, ou copiez le fichier du dossier hors
   du profil Thunderbird.
3. Ouvrez le fichier mbox dans Mbox Viewer.

La page [Exporter depuis Thunderbird](/docs/getting-started/export-from-thunderbird) détaille
chaque étape. Une fois l'export terminé, vous pouvez retirer le compte de Thunderbird.

## Quels formats restent hors de portée ?

Mbox Viewer ne lit que les fichiers de messages standard. Il n'ouvre pas ces formats :

| Format | Produit par | Que faire à la place |
|---|---|---|
| `.pst` et `.ost` | Outlook pour Windows | Passez par Thunderbird, ou enregistrez les messages en `.eml` |
| `.olm` | Outlook pour Mac | Passez par Thunderbird |
| `.msg` | Outlook classique pour Windows | Passez par Thunderbird, ou téléchargez le message en `.eml` depuis Outlook sur le web |
| `.tgz` et `.tar.gz` | Takeout, Zimbra | Décompressez l'archive, puis ouvrez le fichier `.mbox` ou le dossier |

> Remarque : Les services de messagerie changent parfois leurs menus. Chaque guide renvoie vers la
> page d'aide de l'éditeur, qui donne le chemin de menu à jour.
