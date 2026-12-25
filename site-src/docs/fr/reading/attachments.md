---
title: Pièces jointes
description: Ouvrez ou enregistrez les pièces jointes dans Mbox Viewer, retrouvez un fichier par son nom et voyez quels types l'application refuse d'ouvrir.
section: reading
order: 2
updated: 2026-12-02
related:
  - reading/reading-pane
  - mcp/claude-desktop
faq:
  - q: Comment enregistrer une pièce jointe d'un fichier mbox ?
    a: >-
      Ouvrez le message et cliquez sur **Enregistrer…** à côté du fichier dans la liste des pièces
      jointes. Une fenêtre d'enregistrement s'ouvre dans votre dossier Téléchargements avec le nom
      du fichier déjà rempli. Mbox Viewer confirme ensuite par une notification comme
      « facture.pdf enregistré ».
  - q: Comment retrouver tous les messages qui ont une pièce jointe ?
    a: >-
      Recherchez `has:attachment`. Vous pouvez le combiner avec d'autres opérateurs, par exemple
      `has:attachment from:sophie`, ou cocher **Contenant une pièce jointe** dans la recherche
      avancée.
  - q: Comment retrouver un PDF ou un fichier dont je connais le nom ?
    a: >-
      Utilisez l'opérateur `filename:`. La requête `filename:pdf` trouve l'extension et
      `filename:facture` trouve un mot du nom. Les mots d'une recherche simple portent aussi sur
      les noms des pièces jointes.
  - q: Mbox Viewer cherche-t-il dans le contenu des pièces jointes ?
    a: >-
      Oui. Depuis la version 0.6.0, Mbox Viewer indexe le texte des pièces jointes PDF, Office,
      OpenDocument, RTF, texte, HTML et `.eml`, et `attachment:` cherche seulement dans ce texte. Les
      images et les pages scannées n'apportent aucun texte.
  - q: Pourquoi Mbox Viewer refuse-t-il d'ouvrir une pièce jointe ?
    a: >-
      Mbox Viewer refuse d'ouvrir directement les exécutables, les scripts, les programmes
      d'installation et les images disque, car les ouvrir pourrait lancer du code. Cliquez sur
      **Enregistrer…** pour écrire le fichier sur le disque, puis décidez vous-même de la suite.
  - q: Pourquoi Mbox Viewer demande-t-il une confirmation avant d'ouvrir un fichier zip ?
    a: >-
      Les archives, les documents Office avec macros et les fichiers HTML peuvent contenir du
      contenu actif. Mbox Viewer affiche donc d'abord la fenêtre « Ouvrir la pièce jointe ? », où
      vous choisissez **Ouvrir** ou **Annuler**.
  - q: Où Mbox Viewer place-t-il les pièces jointes que j'ouvre ?
    a: >-
      Mbox Viewer les écrit dans un dossier `mbox-viewer-attachments` du dossier temporaire du
      système. Sous Windows, ce dossier est `%TEMP%\mbox-viewer-attachments\`. Sous Linux,
      l'application utilise `$XDG_RUNTIME_DIR/com.mboxviewer.viewer/attachments/`, que seul votre
      compte peut lire. L'application vide ce dossier à son lancement suivant.
  - q: Pourquoi une image du message n'apparaît-elle pas dans la liste des pièces jointes ?
    a: >-
      Une image que le corps HTML affiche par une référence `cid:` apparaît dans le corps et pas
      dans la liste. Toutes les autres parties restent dans la liste. Un PDF que l'expéditeur a
      marqué comme intégré (inline) y figure aussi.
  - q: Un agent IA peut-il enregistrer des pièces jointes par le serveur MCP ?
    a: >-
      Oui, si vous l'y autorisez. L'outil `save_attachment` écrit dans le **Dossier d'export des
      pièces jointes** choisi dans les **Paramètres**, et nulle part ailleurs. Sans ce dossier,
      l'outil répond `export_dir_not_set`.
---

Mbox Viewer affiche les pièces jointes d'un message dans le volet de lecture, entre l'en-tête et le
corps. Chaque fichier a un bouton **Ouvrir** et un bouton **Enregistrer…**. Ouvrir écrit une copie
temporaire et la confie à l'application par défaut de votre système. Enregistrer écrit le fichier à
l'endroit que vous choisissez. Dans les deux cas, le fichier `.mbox` reste intact.

## Où se trouvent les pièces jointes d'un message ?

Dans la liste des messages, un trombone signale chaque message qui a au moins une pièce jointe.
Survolez-le pour lire le nombre de pièces jointes.

Dans le volet de lecture, la liste des pièces jointes se trouve sous les champs d'en-tête. Le titre
de la liste donne le nombre de fichiers. Avec deux fichiers, il indique « 2 pièces jointes ». Chaque ligne montre une icône (image ou autre fichier), le nom
du fichier et sa taille. Un fichier sans nom s'affiche sous la forme « Pièce jointe 1 »,
« Pièce jointe 2 » et ainsi de suite.

Une image que le corps HTML affiche par une référence `cid:` apparaît à sa place dans le corps et
ne figure pas dans la liste. Toutes les autres parties restent dans la liste, pour que rien ne soit
caché. C'est le cas d'un PDF qu'Apple Mail a marqué comme intégré.

## Comment ouvrir une pièce jointe ?

Cliquez sur le bouton **Ouvrir** (l'icône en forme de flèche) à côté du fichier. Mbox Viewer
procède alors en trois temps.

1. Il décode la pièce jointe depuis le fichier mbox et en écrit une copie dans le dossier temporaire.
2. Il marque la copie comme téléchargée depuis Internet, comme le fait un logiciel de messagerie.
   macOS reçoit l'attribut de quarantaine et Windows reçoit la marque Mark-of-the-Web.
3. Il ouvre la copie avec l'application par défaut pour ce type de fichier.

Si vous rouvrez la même pièce jointe, Mbox Viewer réutilise la copie qu'il a déjà écrite.

| Système | Dossier temporaire |
|---|---|
| macOS | `mbox-viewer-attachments` dans le dossier temporaire du système |
| Windows | `%TEMP%\mbox-viewer-attachments\` |
| Linux | `$XDG_RUNTIME_DIR/com.mboxviewer.viewer/attachments/`, un dossier que seul votre compte peut lire |

Mbox Viewer vide ce dossier à chaque lancement. N'y gardez donc aucun fichier et utilisez
**Enregistrer…** pour un fichier que vous voulez conserver.

## Quelles pièces jointes Mbox Viewer refuse-t-il d'ouvrir ?

Avant d'ouvrir un fichier, Mbox Viewer regarde sa dernière extension.

| Risque | Exemples d'extensions | Ce qui se passe avec **Ouvrir** |
|---|---|---|
| Bloqué | `exe`, `msi`, `bat`, `cmd`, `ps1`, `vbs`, `js`, `jar`, `lnk`, `scr`, `sh`, `command`, `app`, `pkg`, `dmg`, `iso`, `py` | L'application refuse et affiche un message en anglais, `For security reasons, "…" cannot be opened directly: save it first.` |
| Confirmation | `zip`, `7z`, `rar`, `cab`, `docm`, `xlsm`, `pptm`, `html`, `htm`, `svg`, `mht`, `cer`, `crt`, `one` | La fenêtre « Ouvrir la pièce jointe ? » prévient que le fichier peut contenir du contenu actif (macros, scripts, fichiers exécutables). Vous cliquez sur **Ouvrir** ou sur **Annuler**. |
| Sans risque | Toutes les autres extensions (`pdf`, `jpg`, `png`, `docx`, `xlsx`, `txt` et ainsi de suite) | Le fichier s'ouvre tout de suite. |

La liste des extensions bloquées en compte 118. Elle couvre les exécutables, les scripts, les
raccourcis, les programmes d'installation, les compléments Office et les images disque montables.
Les images disque sont bloquées parce qu'elles servent souvent à contourner la quarantaine. Les
listes complètes figurent dans le fichier `src-tauri/src/state.rs` du code source.

> Attention : Une pièce jointe peut être malveillante même si son extension paraît anodine.
> N'ouvrez que les fichiers d'expéditeurs de confiance et laissez en place la protection de
> quarantaine ou Mark-of-the-Web.

## Comment enregistrer une pièce jointe ?

1. Cliquez sur **Enregistrer…** (l'icône de téléchargement) à côté du fichier.
2. La fenêtre « Enregistrer la pièce jointe » s'ouvre dans votre dossier Téléchargements, avec le
   nom du fichier déjà rempli.
3. Choisissez un dossier et validez. Une notification affiche le nom du fichier enregistré.

L'enregistrement fonctionne pour tous les types de fichiers, y compris ceux que **Ouvrir** refuse.
Le fichier enregistré est lui aussi marqué comme téléchargé. Mbox Viewer nettoie le nom proposé
pour qu'un e-mail ne puisse pas orienter la fenêtre d'enregistrement.

- Les éléments de chemin comme `../` sont supprimés.
- Les caractères `< > : " / \ | ? *` et les caractères de contrôle sont remplacés par `_`.
- Le nom est limité à 200 octets et garde son extension.
- Les noms réservés de Windows, comme `CON` ou `COM1`, reçoivent le préfixe `_`.
- Une partie sans nom reçoit un nom comme `attachment-1.pdf`, avec l'extension qui correspond à son type.

## Comment retrouver les messages qui ont des pièces jointes ?

Le langage de recherche propose trois opérateurs pour les pièces jointes.

| Requête | Ce qu'elle trouve |
|---|---|
| `has:attachment` | Tous les messages qui ont au moins une pièce jointe |
| `filename:pdf` | Les messages dont une pièce jointe a l'extension `pdf` ou contient ce mot dans son nom |
| `filename:facture` | Les messages dont une pièce jointe contient le mot `facture` dans son nom |
| `attachment:"bon de commande"` | Les messages dont une pièce jointe contient cette expression dans son texte |
| `has:attachment larger:5M` | Les messages avec pièce jointe qui pèsent plus de 5 Mio au total (en-têtes, corps et pièces jointes encodées) |

Dans la recherche avancée, ouverte par le chevron de la barre de recherche, la case **Contenant une
pièce jointe** ajoute `has:attachment` à votre place. Les mots d'une recherche simple portent aussi
sur les noms des pièces jointes et sur le texte des pièces jointes PDF, Office, OpenDocument, RTF, texte
et HTML. La page [Chercher dans les pièces jointes](/docs/search/attachments-content) liste les
formats et les limites.

## Et les très gros messages ?

Mbox Viewer analyse les 64 premiers Mio d'un message pour l'afficher. Jusqu'à 256 Mio, toutes les pièces
jointes du message sont listées. Au-delà, seules celles des 64 premiers Mio le sont. Le volet de lecture affiche alors un bandeau qui prévient que le corps peut être
incomplet.

## Un agent IA peut-il lire ou enregistrer les pièces jointes ?

Un agent connecté par le serveur MCP voit la liste des pièces jointes d'un message, avec leur nom
et leur taille. Il ne reçoit jamais leur contenu dans une réponse. L'outil `save_attachment` peut
écrire une pièce jointe dans le **Dossier d'export des pièces jointes** que vous choisissez dans
les **Paramètres**. Sans dossier choisi, l'outil répond `export_dir_not_set`. Pour connecter un
agent, consultez [Configurer Claude Desktop](/docs/mcp/claude-desktop).
