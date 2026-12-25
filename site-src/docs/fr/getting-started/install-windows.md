---
title: Installer Mbox Viewer sur Windows
description: Installez Mbox Viewer sur Windows 10 ou 11 (x64) sans droits d'administrateur et passez l'alerte SmartScreen que déclenche l'installateur non signé.
section: getting-started
order: 2
updated: 2026-12-07
related:
  - getting-started/open-your-first-mbox
  - getting-started/where-your-data-lives
  - getting-started/install-macos
  - getting-started/install-linux
  - mcp/claude-desktop
faq:
  - q: Quelles versions de Windows sont prises en charge ?
    a: >-
      Mbox Viewer fonctionne sur Windows 10 et Windows 11 avec un processeur x64. Chaque version
      propose un seul installateur Windows, qui s'appelle `Mbox Viewer_<version>_x64-setup.exe`.
  - q: Faut-il des droits d'administrateur pour installer Mbox Viewer ?
    a: >-
      Non. L'installateur installe l'application pour l'utilisateur Windows en cours uniquement. Il
      ne demande jamais de droits d'administrateur et fonctionne donc aussi avec un compte standard.
  - q: Pourquoi Windows dit-il avoir protégé mon ordinateur ?
    a: >-
      SmartScreen affiche ce message parce que l'installateur n'est pas signé avec un certificat
      Authenticode. Cliquez sur **Informations complémentaires**, vérifiez que le nom correspond à
      l'installateur téléchargé, puis cliquez sur **Exécuter quand même**.
  - q: Qu'est-ce que WebView2 et pourquoi l'installateur le télécharge-t-il ?
    a: >-
      WebView2 est le composant Microsoft qui dessine l'interface de Mbox Viewer. Windows 11 et la
      plupart des installations de Windows 10 l'ont déjà. S'il manque, l'installateur le
      télécharge, et seule cette étape demande une connexion Internet.
  - q: Mbox Viewer envoie-t-il mes e-mails quelque part ?
    a: >-
      Non. Mbox Viewer n'a ni compte ni télémétrie, et vos boîtes mail et leurs index restent sur
      votre ordinateur. Il ne se connecte au réseau que si vous cliquez sur quelque chose ou
      activez une option. La page [Confidentialité](/docs/about/privacy) liste chaque connexion.
  - q: Comment mettre à jour Mbox Viewer sous Windows ?
    a: >-
      Téléchargez l'installateur de la nouvelle version et lancez-le. Vos boîtes mail, vos tags, vos
      dossiers virtuels et vos réglages sont conservés. Une nouvelle version peut reconstruire les
      index de recherche à l'ouverture de chaque boîte mail.
  - q: Comment désinstaller Mbox Viewer sous Windows ?
    a: >-
      Ouvrez **Paramètres › Applications**, sélectionnez **Mbox Viewer** et choisissez
      **Désinstaller**. Supprimez ensuite `%LOCALAPPDATA%\com.mboxviewer.viewer\` pour effacer
      aussi les index, les réglages, les tags, les dossiers et les journaux.
  - q: Que se passe-t-il si je double-clique sur un second fichier mbox pendant que l'application est ouverte ?
    a: >-
      La fenêtre déjà ouverte reçoit le fichier. Mbox Viewer ne s'exécute qu'en un seul exemplaire
      et ne démarre donc pas de seconde copie.
  - q: Comment vérifier que l'installateur est authentique ?
    a: >-
      Comparez sa somme SHA-256 avec le fichier `SHA256SUMS.txt` joint à la version. Dans
      PowerShell, lancez `Get-FileHash -Algorithm SHA256` sur l'installateur et comparez le
      résultat avec la ligne de ce fichier.
  - q: L'installateur existe-t-il en français ?
    a: >-
      Oui. L'installateur est disponible en français et en anglais. L'application suit la langue
      d'affichage de Windows, et vous pouvez choisir **English** ou **Français** plus tard dans les
      **Paramètres**.
---

Mbox Viewer fonctionne sur Windows 10 et Windows 11 (x64). Un programme d'installation le met en
place sans droits d'administrateur. Comme l'installateur n'est pas signé, SmartScreen affiche un
avertissement la première fois, et deux clics suffisent pour le passer.

## Quel fichier télécharger ?

Téléchargez `Mbox Viewer_<version>_x64-setup.exe` depuis la
[dernière version publiée](https://github.com/baptgb/mbox-viewer/releases/latest).

| Élément | Valeur |
|---|---|
| Versions de Windows | Windows 10 et Windows 11 |
| Processeur | x64 |
| Fichier | `Mbox Viewer_<version>_x64-setup.exe` |
| Portée de l'installation | Utilisateur en cours, sans droits d'administrateur |
| Langues de l'installateur | Français et anglais |
| Sommes de contrôle | `SHA256SUMS.txt`, joint à chaque version |
| Prix | Gratuit (licence MIT) |

## Comment installer l'application ?

1. Lancez `Mbox Viewer_<version>_x64-setup.exe` depuis votre dossier Téléchargements.
2. Si SmartScreen affiche « Windows a protégé votre ordinateur », cliquez sur
   **Informations complémentaires**, puis sur **Exécuter quand même**.
3. Suivez l'installateur. Il installe Mbox Viewer pour votre seul compte Windows.
4. Si le composant WebView2 manque, l'installateur le télécharge. C'est la seule étape qui
   demande une connexion Internet.
5. Démarrez Mbox Viewer depuis le menu Démarrer.

> Attention : L'installateur n'est pas signé, car le projet ne possède pas de certificat
> Authenticode. Téléchargez-le uniquement depuis la
> [page des versions sur GitHub](https://github.com/baptgb/mbox-viewer/releases) et vérifiez sa
> somme de contrôle si vous l'avez obtenu ailleurs.

## Comment vérifier le téléchargement ?

Chaque version publiée contient un fichier `SHA256SUMS.txt`. Ouvrez PowerShell, lancez la commande
ci-dessous et comparez le résultat avec la ligne de `SHA256SUMS.txt` qui porte le même nom de
fichier :

```powershell
Get-FileHash -Algorithm SHA256 "$env:USERPROFILE\Downloads\Mbox Viewer_*_x64-setup.exe"
```

## Quels fichiers l'application ouvre-t-elle ?

L'installateur associe les fichiers `.mbox` à Mbox Viewer, et un double-clic sur l'un d'eux
l'ouvre donc dans l'application. Mbox Viewer accepte les fichiers `.mbox` et `.mbx` depuis
**Fichier › Ouvrir…** (`Ctrl+O`), depuis le bouton **Ouvrir** et par glisser-déposer. Il importe
aussi les fichiers `.eml` que vous ouvrez ou déposez de la même façon, et les dossiers que vous
déposez sur la fenêtre.

Windows masque les extensions de fichier par défaut. Si un export de Thunderbird ou d'Apple Mail
n'a pas d'extension, affichez les extensions dans l'Explorateur de fichiers avant de renommer le
fichier. La page [Ouvrir votre premier fichier mbox](/docs/getting-started/open-your-first-mbox)
présente chaque façon d'ouvrir un fichier.

## Où l'application range-t-elle ses données sous Windows ?

| Contenu | Emplacement |
|---|---|
| Index, réglages, tags et dossiers virtuels | `%LOCALAPPDATA%\com.mboxviewer.viewer\` |
| Journaux et journal d'audit MCP | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` |
| Pièces jointes ouvertes (temporaires) | `%TEMP%\mbox-viewer-attachments\` |

Les données se trouvent dans le profil local et non dans le profil itinérant, parce que les index
sont volumineux et peuvent être reconstruits. La page
[Où sont stockées vos données](/docs/getting-started/where-your-data-lives) décrit chaque fichier.

## Comment mettre à jour ou désinstaller l'application ?

Pour mettre à jour, lancez l'installateur de la nouvelle version. Vos boîtes mail, vos tags, vos
dossiers virtuels et vos réglages restent en place. Une nouvelle version peut reconstruire les
index la première fois que vous ouvrez chaque boîte mail. Si vous utilisez l'extension Claude
Desktop, exportez-la de nouveau depuis les **Paramètres** après la mise à jour.

Pour désinstaller, ouvrez **Paramètres › Applications**, sélectionnez **Mbox Viewer** et
choisissez **Désinstaller**. Le programme de désinstallation laisse vos données en place.
Supprimez `%LOCALAPPDATA%\com.mboxviewer.viewer\` pour les effacer.

## Faut-il prévoir quelque chose pour les agents IA sous Windows ?

Un agent IA démarre Mbox Viewer à partir du chemin de son exécutable `mbox-viewer.exe`. Si
ce chemin contient `"`, `%`, `$` ou un accent grave, il ne peut pas être écrit sans risque dans une
ligne de commande. Les **Paramètres** ne proposent alors que **Exporter l'extension Claude
Desktop** et **Copier pour Claude Desktop**. Installez l'application dans un dossier sans ces
caractères si vous avez besoin des commandes. La page
[Configurer Claude Desktop](/docs/mcp/claude-desktop) présente l'extension.

## Que faire ensuite ?

Ouvrez les **Paramètres** avec **Fichier › Paramètres…** (`Ctrl+,`) pour choisir la langue, ou
ouvrez votre première archive avec `Ctrl+O`. La page
[Ouvrir votre premier fichier mbox](/docs/getting-started/open-your-first-mbox) prend le relais.
