---
title: Installer Mbox Viewer sur macOS
description: Installez Mbox Viewer sur macOS 10.15 ou plus récent depuis le .dmg, puis levez l'alerte de Gatekeeper au premier lancement avec une commande.
section: getting-started
order: 1
updated: 2026-12-07
related:
  - getting-started/open-your-first-mbox
  - getting-started/where-your-data-lives
  - getting-started/install-windows
  - getting-started/install-linux
  - mcp/claude-desktop
faq:
  - q: Quelles versions de macOS sont prises en charge ?
    a: >-
      Mbox Viewer fonctionne sur macOS 10.15 Catalina et toutes les versions suivantes. Le `.dmg`
      contient un binaire universel : la même application tourne nativement sur les Mac Intel et
      Apple Silicon.
  - q: Pourquoi macOS affirme-t-il que l'application est endommagée ?
    a: >-
      macOS affiche ce message parce que l'application n'est pas signée avec un identifiant de
      développeur Apple et que le téléchargement porte l'attribut de quarantaine. Lancez
      `xattr -cr "/Applications/Mbox Viewer.app"` dans le Terminal, puis rouvrez l'application.
      Elle n'est pas abîmée pour autant.
  - q: La commande xattr est-elle sans risque ?
    a: >-
      Oui. Elle retire les attributs étendus, dont l'attribut de quarantaine, du paquet
      `Mbox Viewer.app` et des fichiers qu'il contient. Elle ne touche à rien d'autre sur votre Mac.
  - q: Mbox Viewer a-t-il besoin d'une connexion Internet ?
    a: >-
      Non. Mbox Viewer fonctionne hors ligne et n'a ni compte ni télémétrie. Il ne se connecte au
      réseau que si vous cliquez sur quelque chose ou activez une option, par exemple pour
      télécharger le modèle facultatif de recherche IA. La page
      [Confidentialité](/docs/about/privacy) liste chaque connexion.
  - q: Comment mettre à jour Mbox Viewer sur un Mac ?
    a: >-
      Téléchargez le nouveau `.dmg` sur la page des versions et faites glisser l'application dans
      Applications pour remplacer l'ancienne. Si macOS bloque la nouvelle copie, relancez la
      commande `xattr`. Une nouvelle version peut reconstruire les index de recherche au premier
      lancement, et vos tags comme vos dossiers virtuels sont conservés.
  - q: Comment désinstaller Mbox Viewer ?
    a: >-
      Supprimez `/Applications/Mbox Viewer.app`. Pour effacer aussi ses données, supprimez
      `~/Library/Application Support/com.mboxviewer.viewer/` et `~/Library/Logs/com.mboxviewer.viewer/`.
      Le premier dossier contient les index, les réglages, les tags et les dossiers virtuels.
  - q: Puis-je ouvrir un fichier mbox d'un double-clic ?
    a: >-
      Oui. L'application s'associe aux fichiers `.mbox` et un double-clic en ouvre un dans Mbox
      Viewer. Vous pouvez aussi déposer le fichier sur la fenêtre ou cliquer sur le bouton **Ouvrir**.
  - q: Comment vérifier que le téléchargement est authentique ?
    a: >-
      Comparez la somme SHA-256 du `.dmg` avec le fichier `SHA256SUMS.txt` joint à la version.
      Lancez `shasum -a 256` sur le fichier dans le Terminal et vérifiez que le résultat
      correspond à la ligne de ce fichier.
  - q: Pourquoi lancer l'application depuis le dossier Applications ?
    a: >-
      Un agent IA démarre Mbox Viewer depuis le chemin que vous lui donnez en connectant un
      client. Une copie ouverte depuis l'image disque ou depuis Téléchargements s'exécute depuis un
      emplacement temporaire qui change, et la fenêtre **Paramètres** vous en avertit.
  - q: Mbox Viewer est-il gratuit ?
    a: >-
      Oui. Mbox Viewer est un logiciel libre et gratuit. Il est publié sous licence MIT. Le code source et
      toutes les versions se trouvent sur GitHub.
---

Mbox Viewer fonctionne sur macOS 10.15 Catalina et les versions suivantes, sur les Mac Intel comme
sur les Mac Apple Silicon. L'installation passe par une image disque. Le premier lancement demande
une étape de plus, car l'application n'est pas signée avec un identifiant de développeur Apple.

## Quel fichier télécharger ?

Téléchargez `Mbox Viewer_<version>_universal.dmg` depuis la
[dernière version publiée](https://github.com/baptgb/mbox-viewer/releases/latest). Ce fichier
convient aux Mac Intel et Apple Silicon, car il contient un binaire universel.

| Élément | Valeur |
|---|---|
| Versions de macOS | 10.15 Catalina ou plus récent |
| Processeurs | Intel et Apple Silicon (binaire universel) |
| Fichier | `Mbox Viewer_<version>_universal.dmg` |
| Sommes de contrôle | `SHA256SUMS.txt`, joint à chaque version |
| Prix | Gratuit (licence MIT) |

## Comment installer l'application ?

1. Ouvrez le fichier `.dmg` téléchargé.
2. Faites glisser **Mbox Viewer** sur le dossier **Applications**.
3. Éjectez l'image disque, puis ouvrez Mbox Viewer depuis Applications.

Lancez toujours l'application depuis Applications. Une copie ouverte depuis l'image disque
disparaît à l'éjection, et un agent IA configuré avec cette copie cesse de fonctionner. La page
[Configurer Claude Desktop](/docs/mcp/claude-desktop) explique pourquoi l'emplacement compte.

## Pourquoi macOS bloque-t-il le premier lancement ?

L'application n'a qu'une signature ad hoc, et Gatekeeper refuse donc de l'ouvrir la première fois.
macOS affiche un avertissement ou prétend que l'application « est endommagée ». Elle ne l'est pas.
Levez le blocage une fois avec l'une des trois méthodes ci-dessous. Les lancements suivants se
font ensuite normalement.

### Méthode 1 : le Terminal (recommandée)

Ouvrez le Terminal et lancez cette commande :

```sh
xattr -cr "/Applications/Mbox Viewer.app"
```

La commande retire l'attribut de quarantaine que macOS ajoute aux fichiers téléchargés. Elle
corrige aussi le message « est endommagée ».

### Méthode 2 : le clic droit (macOS 14 et versions antérieures)

Faites un Contrôle-clic sur l'application dans Applications et choisissez **Ouvrir**. Cliquez
ensuite de nouveau sur **Ouvrir** dans la fenêtre qui s'affiche.

### Méthode 3 : Confidentialité et sécurité (macOS 15 et plus récent)

Essayez d'ouvrir l'application une fois et fermez l'avertissement. Ouvrez ensuite
**Réglages Système › Confidentialité et sécurité** et cliquez sur **Ouvrir quand même**.

> Remarque : Mbox Viewer n'a ni compte ni télémétrie. Il ne se connecte au réseau que si vous
> cliquez sur quelque chose ou activez une option, et la page
> [Confidentialité](/docs/about/privacy#l-application-se-connecte-t-elle-a-internet) liste chaque
> connexion. Votre courrier reste sur votre Mac une fois l'application installée.

## Comment vérifier le téléchargement ?

Chaque version publiée contient un fichier `SHA256SUMS.txt`. Lancez `shasum -a 256` sur le `.dmg`
dans le Terminal et comparez le résultat avec la ligne correspondante de ce fichier :

```sh
shasum -a 256 ~/Downloads/Mbox\ Viewer_*_universal.dmg
```

## Comment mettre à jour ou désinstaller l'application ?

Pour mettre à jour, téléchargez le nouveau `.dmg` et faites de nouveau glisser Mbox Viewer dans
Applications. Le Finder vous demande s'il doit remplacer la copie existante. Relancez la commande
`xattr` si macOS bloque la nouvelle copie. Une nouvelle version peut reconstruire les index de
recherche la première fois que vous ouvrez chaque boîte mail. Vos tags et vos dossiers virtuels
sont conservés. Si vous utilisez l'extension Claude Desktop, exportez-la de nouveau après la mise
à jour.

Pour désinstaller, quittez l'application et supprimez `/Applications/Mbox Viewer.app`.
L'application laisse derrière elle deux dossiers que vous pouvez supprimer aussi :

| Contenu | Emplacement |
|---|---|
| Index, réglages, tags et dossiers virtuels | `~/Library/Application Support/com.mboxviewer.viewer/` |
| Journaux et journal d'audit MCP | `~/Library/Logs/com.mboxviewer.viewer/` |

L'application ouvre vos fichiers `.mbox` en lecture seule et ne les modifie jamais. Les index
peuvent toujours être reconstruits. Ce n'est pas le cas des tags et des dossiers virtuels, alors
sauvegardez le dossier `annotations` si vous y tenez. La page
[Où sont stockées vos données](/docs/getting-started/where-your-data-lives) décrit chaque fichier.

## Que faire ensuite ?

Ouvrez un fichier `.mbox` avec le bouton **Ouvrir**, avec `⌘O` ou en le déposant sur la fenêtre.
La page [Ouvrir votre premier fichier mbox](/docs/getting-started/open-your-first-mbox) détaille
la première indexation. Pour laisser un agent IA chercher dans votre archive, suivez la page
[Configurer Claude Desktop](/docs/mcp/claude-desktop).
