---
title: Exporter depuis Thunderbird
description: Copiez le fichier d'un dossier Thunderbird et ajoutez .mbox, exportez-le avec ImportExportTools NG, ou ouvrez un dossier maildir dans Mbox Viewer.
section: getting-started
order: 5
updated: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/open-your-first-mbox
  - getting-started/open-eml-files-and-folders
  - getting-started/export-from-apple-mail
  - getting-started/where-your-data-lives
  - sort-and-classify/tags
faq:
  - q: Thunderbird enregistre-t-il le courrier au format mbox ?
    a: >-
      Oui, sauf si vous avez changé le mode de stockage du compte. Chaque dossier Thunderbird
      correspond à un fichier mbox sans extension dans votre profil, comme `Inbox` ou `Sent`. Un
      compte réglé sur le stockage « un fichier par message » (maildir) a plutôt un répertoire par
      dossier, que Mbox Viewer ouvre comme un dossier Maildir.
  - q: Pourquoi faut-il ajouter l'extension .mbox ?
    a: >-
      Mbox Viewer n'ouvre que les fichiers dont le nom se termine par `.mbox` ou `.mbx`. Thunderbird
      nomme ses fichiers d'après le dossier, sans extension, et la copie doit donc en recevoir une.
  - q: Puis-je ouvrir le fichier directement dans le profil Thunderbird ?
    a: >-
      Il vaut mieux ouvrir une copie. Thunderbird continue d'écrire dans ses fichiers, et chaque
      modification fait afficher **Fichier modifié** par Mbox Viewer, qui demande alors une
      réindexation. La copie doit aussi recevoir l'extension `.mbox`, que vous ne devez pas ajouter
      dans le profil.
  - q: À quoi sert le fichier .msf placé à côté de chaque dossier ?
    a: >-
      Le fichier `.msf` est l'index résumé que Thunderbird construit pour son propre usage. Mbox
      Viewer n'en a pas besoin. Laissez-le dans le profil et copiez seulement le fichier sans
      extension.
  - q: Les messages supprimés dans Thunderbird vont-ils apparaître ?
    a: >-
      Non. Thunderbird garde les messages supprimés dans le fichier jusqu'au compactage du dossier
      et les marque dans un en-tête `X-Mozilla-Status`. Mbox Viewer lit cette marque et les ignore.
  - q: Où se trouvent les sous-dossiers d'un dossier Thunderbird ?
    a: >-
      Ils se trouvent dans un répertoire qui porte le nom du dossier parent suivi de `.sbd`. Les
      sous-dossiers de `Inbox` sont donc dans `Inbox.sbd`. Chaque sous-dossier y est de nouveau un
      fichier mbox sans extension.
  - q: Un dossier IMAP contient-il tous les messages ?
    a: >-
      Seulement si Thunderbird conserve les messages sur votre ordinateur. Activez l'option qui
      conserve les messages du compte sur cet ordinateur dans les paramètres de synchronisation et
      d'espace disque du compte. Laissez ensuite Thunderbird télécharger le dossier avant de le
      copier.
  - q: Faut-il fermer Thunderbird avant de copier un dossier ?
    a: >-
      Oui. Quittez Thunderbird pour qu'aucune écriture n'ait lieu pendant la copie. Un fichier copié
      au milieu d'une écriture peut se terminer par un message incomplet.
  - q: Puis-je ouvrir des messages que Thunderbird a enregistrés en fichiers .eml ?
    a: >-
      Oui. Sélectionnez les messages dans Thunderbird, choisissez **Fichier › Enregistrer sous ›
      Fichier** et enregistrez-les dans un dossier vide. Déposez ce dossier sur Mbox Viewer, qui
      importe tous les fichiers `.eml` dans une seule boîte mail.
  - q: Faut-il un module complémentaire pour exporter depuis Thunderbird ?
    a: >-
      Non. Copiez le fichier du dossier, aucun module n'est nécessaire. Le module ImportExportTools NG sait aussi
      exporter un dossier en fichier mbox depuis le menu du dossier si vous préférez passer par un
      menu.
  - q: Mbox Viewer peut-il ouvrir un compte Thunderbird en stockage maildir ?
    a: >-
      Oui. Chaque dossier d'un tel compte est un répertoire qui contient les sous-dossiers `cur` et
      `tmp`. Copiez ce répertoire hors du profil et ouvrez-le dans Mbox Viewer, qui le lit comme un
      dossier Maildir.
---

Thunderbird enregistre déjà chaque dossier de courrier sous la forme d'un fichier mbox dans votre
profil. Quittez Thunderbird, trouvez le fichier du dossier dans le profil et copiez-le ailleurs.
Ajoutez ensuite `.mbox` au nom de la copie et ouvrez-la dans Mbox Viewer. Le fichier `.msf` voisin
n'est pas nécessaire. Un compte Thunderbird qui range ses dossiers au format Maildir s'ouvre comme
un dossier dans Mbox Viewer 0.8.0 ou une version ultérieure, et ce guide décrit la version
{{version}}.

## Où se trouve le profil Thunderbird ?

Dans Thunderbird, ouvrez **Aide › Informations de dépannage**. Dans le tableau du haut, la ligne
**Dossier de profil** comporte un bouton qui ouvre le dossier dans le Finder ou dans l'Explorateur
de fichiers.

| Système | Emplacement habituel du profil |
|---|---|
| macOS | `~/Library/Thunderbird/Profiles/<profil>/` |
| Windows | `%APPDATA%\Thunderbird\Profiles\<profil>\` |

## Quel fichier correspond à quel dossier ?

| Type de compte | Dossier dans le profil |
|---|---|
| Dossiers locaux | `Mail/Local Folders/` |
| Compte POP | `Mail/<nom du serveur>/` |
| Compte IMAP | `ImapMail/<nom du serveur>/` |

Dans ces dossiers, chaque dossier de courrier est un fichier sans extension, comme `Inbox`, `Sent`,
`Drafts`, `Trash` ou `Archives`. Ces noms restent en anglais sur le disque, même quand Thunderbird
est en français. Chaque fichier a un fichier `.msf` à côté de lui, que vous pouvez ignorer. Les
sous-dossiers se trouvent dans un répertoire qui porte le nom du parent suivi de `.sbd`. Les
sous-dossiers de `Inbox` sont donc dans `Inbox.sbd/`.

## Comment copier et renommer le fichier ?

1. Quittez Thunderbird.
2. Copiez le fichier du dossier, `Inbox` par exemple, dans un dossier hors du profil comme
   Documents.
3. Renommez la copie pour ajouter l'extension. `Inbox` devient `Inbox.mbox`. Le nom placé avant
   l'extension devient le nom de la boîte mail dans Mbox Viewer.
4. Ouvrez la copie dans Mbox Viewer en suivant la page
   [Ouvrir votre premier fichier mbox](/docs/getting-started/open-your-first-mbox).

Sur macOS, le Finder vous demande si vous voulez ajouter l'extension. Confirmez. Vous pouvez aussi
copier et renommer en une seule commande dans le Terminal :

```sh
cp ~/Library/Thunderbird/Profiles/<profil>/Mail/Local\ Folders/Inbox ~/Documents/Inbox.mbox
```

Sous Windows, l'Explorateur de fichiers masque les extensions par défaut. Activez
**Extensions de noms de fichiers** dans le menu **Affichage** de l'Explorateur avant de renommer la
copie. Sinon, Windows risque de garder l'ancien nom sans extension. Dans l'invite de commandes,
cette commande copie et renomme en une seule étape :

```bat
copy "%APPDATA%\Thunderbird\Profiles\<profil>\Mail\Local Folders\Inbox" "%USERPROFILE%\Documents\Inbox.mbox"
```

> Attention : Ne renommez aucun fichier à l'intérieur du profil Thunderbird. Thunderbird ne
> retrouverait plus le dossier. Renommez toujours la copie.

## Que fait Mbox Viewer des fichiers Thunderbird ?

| Particularité de Thunderbird | Comportement de Mbox Viewer |
|---|---|
| Lignes d'enveloppe comme `From - Mon Jan 01 00:00:00 2024` | Il les reconnaît comme limites entre messages. |
| Messages supprimés mais pas encore compactés | Il les ignore grâce à l'en-tête `X-Mozilla-Status`. |
| Compactage ultérieur du dossier | Vos tags et vos dossiers restent sur les bons messages après une réindexation. |
| Fichiers de résumé `.msf` | Il les ignore. |

Un fichier Thunderbird ne contient aucun libellé Gmail, et `label:` n'y trouve donc rien. Classez
plutôt ses messages avec des [tags](/docs/sort-and-classify/tags) et des
[dossiers virtuels](/docs/sort-and-classify/virtual-folders).

## Puis-je ouvrir des messages enregistrés en fichiers .eml ?

Oui. Thunderbird enregistre un message en fichier `.eml` avec **Fichier › Enregistrer sous ›
Fichier**. Quand plusieurs messages sont sélectionnés, il écrit un fichier `.eml` par message dans
le dossier que vous choisissez.

1. Sélectionnez les messages dans Thunderbird.
2. Choisissez **Fichier › Enregistrer sous › Fichier** et désignez un dossier vide comme
   `Documents/Factures`.
3. Déposez ce dossier sur la fenêtre de Mbox Viewer.

Mbox Viewer importe tous les fichiers `.eml` du dossier dans une seule boîte mail, qui porte le nom
du dossier. La page [Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders)
détaille l'import.

## Comment exporter un dossier avec ImportExportTools NG ?

Le module [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng) exporte un
dossier sans passer par le profil. Il fonctionne aussi pour les comptes IMAP, une fois que
Thunderbird a téléchargé les messages.

1. Installez le module depuis le gestionnaire de modules de Thunderbird.
2. Faites un clic droit sur le dossier dans le volet des dossiers et ouvrez
   **ImportExportTools NG**.
3. Choisissez **Exporter les dossiers (mbox)** et **Sous forme de fichier mbox**.
   **Structuré avec les sous-dossiers** exporte aussi les sous-dossiers, et **Fichier mbox unique
   zippé** écrit un zip.
4. Choisissez un dossier de destination.
5. Ouvrez le fichier exporté dans Mbox Viewer. S'il n'a pas d'extension, ajoutez d'abord `.mbox` à
   son nom. Un zip écrit par le module s'ouvre directement quand le fichier mbox qu'il contient se
   termine par `.mbox`.

Le même sous-menu propose **Exporter tous les messages des dossiers** et **Format EML**, qui
écrivent un fichier `.eml` par message. Mbox Viewer ouvre le dossier qui les contient.

## Que faire si le compte utilise maildir ?

Un compte Thunderbird peut enregistrer chaque message dans son propre fichier (stockage
« un fichier par message », ou maildir). Ce choix correspond au type de stockage des messages du
compte, décrit dans la page de Mozilla sur les
[options de configuration des comptes](https://support.mozilla.org/fr/kb/configuration-options-accounts).
Un tel compte a un répertoire par dossier au lieu d'un fichier mbox. Chaque répertoire contient un
sous-dossier `cur`, avec un fichier par message, et un sous-dossier `tmp`. Mbox Viewer ouvre ces
répertoires comme des dossiers Maildir :

1. Quittez Thunderbird.
2. Copiez le répertoire du dossier, comme `Inbox`, vers un emplacement hors du profil comme
   Documents.
3. Déposez la copie sur la fenêtre de Mbox Viewer, ou choisissez **Fichier › Ouvrir un dossier…**.

Mbox Viewer importe chaque fichier de `cur` et de `new` dans une boîte mail qui porte le nom du
répertoire. Les sous-dossiers d'un dossier Thunderbird se trouvent à côté de lui. Ils sont rangés dans
un répertoire `.sbd` comme `Inbox.sbd`. Ouvrez donc chacun d'eux séparément. Les règles de l'import d'un Maildir
se trouvent dans
[Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders).

Vous pouvez aussi exporter un dossier maildir avec ImportExportTools NG, qui écrit alors un fichier
mbox classique comme pour tout autre dossier.
