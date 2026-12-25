---
title: Exporter depuis Fastmail
description: Exportez un dossier Fastmail depuis Settings › Migration, ou un compte entier avec Thunderbird, puis ouvrez le résultat dans Mbox Viewer.
section: getting-started
order: 6.5
updated: 2026-12-03
published: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/export-from-thunderbird
  - getting-started/open-eml-files-and-folders
  - getting-started/open-your-first-mbox
faq:
  - q: Fastmail propose-t-il un export ?
    a: >-
      Oui. Fastmail exporte le courrier avec **New mail export** dans l'onglet **Export** de
      **Settings › Migration**. Vous téléchargez le résultat sous forme de fichier `.zip`.
  - q: Fastmail peut-il exporter tous les dossiers d'un coup ?
    a: >-
      Non. Fastmail exporte un dossier à la fois, et il faut donc répéter l'export pour chaque
      dossier. Un dossier qui ne contient que des sous-dossiers échoue, et ses sous-dossiers doivent
      être exportés un par un.
  - q: Un export Fastmail a-t-il une taille maximale ?
    a: >-
      Oui. Fastmail limite un export à 4 Go à la fois. Choisissez une période plus courte quand un
      dossier est plus gros, ou passez par Thunderbird.
  - q: Mbox Viewer peut-il ouvrir directement le zip de Fastmail ?
    a: >-
      Seulement si le zip contient des fichiers `.mbox`. Mbox Viewer ouvre un `.zip` qui contient
      des fichiers `.mbox` ou `.mbox.gz`. Pour tout autre contenu, décompressez le zip et ouvrez le
      dossier ou les fichiers qu'il contient.
  - q: Quel mot de passe Thunderbird demande-t-il pour Fastmail ?
    a: >-
      Il demande un mot de passe d'application. Fastmail précise que les applications tierces ne
      peuvent pas utiliser votre mot de passe Fastmail habituel, et il faut donc en créer un dans
      les réglages de Fastmail.
  - q: Quelle méthode est la plus rapide pour un gros compte ?
    a: >-
      Thunderbird est la plus rapide. Il télécharge tous les dossiers du compte d'un coup, alors que
      l'export de Fastmail avance dossier par dossier et s'arrête à 4 Go par export.
  - q: Mes dossiers Fastmail sont-ils conservés ?
    a: >-
      Oui. Chaque dossier exporté, ou chaque dossier de Thunderbird, devient une boîte mail dans la
      barre latérale de Mbox Viewer.
  - q: Mbox Viewer se connecte-t-il à Fastmail ?
    a: >-
      Non. L'application ne se connecte jamais à un serveur de messagerie. Fastmail ou Thunderbird
      fait le téléchargement, et Mbox Viewer lit les fichiers présents sur votre disque.
---

Fastmail exporte le courrier dossier par dossier depuis **Settings › Migration**, et vous
téléchargez chaque export sous forme de fichier `.zip`. Décompressez le zip et ouvrez son contenu
dans Mbox Viewer. Pour un compte entier, Thunderbird en IMAP va plus vite. Il télécharge tous les
dossiers, et le module ImportExportTools NG exporte chacun d'eux en fichier mbox. Les intitulés
cités ici sont ceux de l'interface anglaise de Fastmail. Ce guide décrit Mbox Viewer {{version}}.

## Comment utiliser l'export de Fastmail ?

Fastmail décrit son export dans
[Download all your data](https://www.fastmail.help/hc/en-us/articles/360060590573-Download-all-your-data)
(en anglais) :

1. Ouvrez **Settings › Migration** et sélectionnez l'onglet **Export**.
2. Sélectionnez **New mail export**.
3. Choisissez le dossier et la période à l'écran.
4. Quand l'export est prêt, téléchargez le fichier `.zip`.

Fastmail fixe ces règles :

- Un export couvre un seul dossier. Répétez les étapes pour chaque dossier voulu.
- L'export d'un dossier qui ne contient que des sous-dossiers échoue. Exportez ses sous-dossiers un
  par un.
- Un export est limité à 4 Go.

## Comment ouvrir le zip de Fastmail dans Mbox Viewer ?

La page de Fastmail ne précise pas le format des messages contenus dans le zip. Ouvrez le zip dans
le Finder ou l'Explorateur de fichiers pour voir ce qu'il contient :

| Le zip contient | Que faire |
|---|---|
| Des fichiers `.mbox` | Ouvrez le `.zip` directement dans Mbox Viewer, qui ouvre chaque fichier `.mbox` qu'il contient dans une boîte mail |
| Des fichiers `.eml` | Décompressez le zip et déposez le dossier obtenu sur la fenêtre de Mbox Viewer |
| Un autre format | Suivez la méthode Thunderbird ci-dessous |

Un dossier de fichiers `.eml` devient une boîte mail qui porte le nom du dossier, comme le décrit
[Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders).

## Comment exporter le compte entier avec Thunderbird ?

1. Créez un mot de passe d'application dans les réglages de Fastmail. Fastmail précise dans
   [Server names and ports](https://www.fastmail.help/hc/en-us/articles/1500000278342-Server-names-and-ports)
   (en anglais) que les applications tierces ne peuvent pas utiliser votre mot de passe habituel.
2. Ajoutez le compte à Thunderbird avec votre adresse Fastmail et ce mot de passe d'application. Si
   Thunderbird ne trouve pas les paramètres, utilisez les valeurs du tableau ci-dessous.
3. Activez l'option qui conserve les messages du compte sur cet ordinateur, dans les paramètres de
   synchronisation et d'espace disque du compte. Attendez que les dossiers soient téléchargés.
4. Installez le module [ImportExportTools NG](https://github.com/thunderbird/import-export-tools-ng).
   Faites un clic droit sur un dossier, ouvrez **ImportExportTools NG**, puis choisissez
   **Exporter les dossiers (mbox)** et **Sous forme de fichier mbox**.
5. Ouvrez le fichier exporté dans Mbox Viewer. S'il n'a pas d'extension, ajoutez d'abord `.mbox` à
   son nom.

| Paramètre du serveur | Valeur donnée par Fastmail |
|---|---|
| Serveur IMAP | `imap.fastmail.com` |
| Port | 993 |
| Chiffrement | SSL/TLS |
| Mot de passe | Un mot de passe d'application |

La page [Exporter depuis Thunderbird](/docs/getting-started/export-from-thunderbird) explique
comment copier les fichiers des dossiers depuis le profil au lieu d'utiliser le module.

## Qu'est-ce que j'obtiens dans Mbox Viewer ?

Chaque dossier exporté devient une boîte mail avec ses messages et leurs pièces jointes. Les
indicateurs et les couleurs de Fastmail ne font pas partie des messages. Classez donc de nouveau les
messages avec les [tags](/docs/sort-and-classify/tags) et les
[dossiers virtuels](/docs/sort-and-classify/virtual-folders).
