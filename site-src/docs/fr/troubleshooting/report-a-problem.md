---
title: Signaler un problème
description: Signalez un bug de Mbox Viewer sur GitHub avec la version, le système, les étapes et les bonnes lignes de journal. Posez vos questions dans GitHub Discussions.
section: troubleshooting
order: 5
updated: 2026-12-07
related:
  - troubleshooting/app-does-not-open
  - troubleshooting/indexing
  - troubleshooting/mcp
  - about/privacy
faq:
  - q: Où signaler un bug de Mbox Viewer ?
    a: >-
      Ouvrez un ticket sur https://github.com/baptgb/mbox-viewer/issues. Il faut un compte GitHub
      gratuit pour en créer un.
  - q: Où poser une question sur Mbox Viewer ?
    a: >-
      Posez-la dans GitHub Discussions. L'adresse est
      https://github.com/baptgb/mbox-viewer/discussions. Les
      tickets servent aux bugs et aux demandes précises, et Discussions accueille les questions et
      les idées.
  - q: Comment connaître la version de Mbox Viewer ?
    a: >-
      Ouvrez **Mbox Viewer › À propos de Mbox Viewer** sur macOS ou **Aide › À propos de Mbox
      Viewer** sur Windows. La première ligne de chaque session du journal commence aussi par la
      version.
  - q: Faut-il joindre mon fichier mbox au ticket ?
    a: >-
      Non. Un fichier mbox contient votre courrier, et un ticket GitHub est public. Décrivez
      plutôt le message qui pose problème, ou fabriquez un petit fichier de test avec de faux
      messages qui reproduit le bug.
  - q: Où se trouvent les fichiers journaux ?
    a: >-
      Le dossier des journaux est `~/Library/Logs/com.mboxviewer.viewer/` sur macOS et
      `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` sur Windows. Il contient `Mbox Viewer.log`. Si
      vous utilisez un agent IA, il contient aussi `mcp-server.log` et `mcp-audit.jsonl`.
  - q: Les fichiers journaux contiennent-ils mes e-mails ?
    a: >-
      Non. Les journaux ne contiennent jamais le corps des messages. Ils peuvent contenir des
      chemins de fichiers et des noms de boîtes mail. Le journal d'audit contient aussi les
      recherches de l'agent, alors relisez-les avant de les coller.
  - q: Qu'est-ce qui rend un rapport de bug utile ?
    a: >-
      Un rapport utile donne la version, le système, les étapes exactes, le résultat attendu et
      le résultat obtenu. Le texte exact du message d'erreur et les dernières lignes du journal le
      complètent.
  - q: Puis-je proposer une nouvelle fonctionnalité ?
    a: >-
      Oui. Ouvrez une discussion dans GitHub Discussions et décrivez le problème que la
      fonctionnalité résoudrait. Mbox Viewer ouvre, cherche et classe des fichiers mbox. Il
      n'envoie pas de courrier et ne synchronise aucun compte.
  - q: Mbox Viewer envoie-t-il des rapports de plantage tout seul ?
    a: >-
      Non. L'application n'a aucune télémétrie et n'envoie aucun rapport de plantage. Elle ne se
      connecte au réseau que si vous cliquez sur quelque chose ou activez une option, et aucune de
      ces connexions ne transporte de journal. Le mainteneur n'apprend l'existence d'un problème
      que si quelqu'un le signale.
---

Pour signaler un bug de Mbox Viewer, ouvrez un ticket sur
[github.com/baptgb/mbox-viewer/issues](https://github.com/baptgb/mbox-viewer/issues). Les
questions et les idées ont leur place dans
[GitHub Discussions](https://github.com/baptgb/mbox-viewer/discussions). L'application n'a aucune
télémétrie, et un signalement est donc le seul moyen pour le mainteneur d'apprendre qu'un problème
existe. Un bon rapport donne la version, votre système, les étapes pour reproduire le problème et
les lignes de journal utiles. Il ne contient jamais votre courrier.

## Ticket ou discussion ?

| Votre situation | Où publier |
|---|---|
| L'application plante, affiche une erreur ou donne un résultat faux. | [Issues](https://github.com/baptgb/mbox-viewer/issues) |
| Une page de cette documentation se trompe. | [Issues](https://github.com/baptgb/mbox-viewer/issues) |
| Vous ne savez pas comment faire quelque chose. | [Discussions](https://github.com/baptgb/mbox-viewer/discussions) |
| Vous voulez proposer une fonctionnalité. | [Discussions](https://github.com/baptgb/mbox-viewer/discussions) |

Cherchez d'abord parmi les tickets existants. Si l'un d'eux décrit votre problème, ajoutez-y votre
version et votre système plutôt que d'en ouvrir un nouveau.

## Que mettre dans le ticket ?

Copiez ce modèle dans le ticket et remplissez chaque ligne :

```text
Version : 0.4.1 (Mbox Viewer › À propos de Mbox Viewer, ou Aide › À propos de Mbox Viewer)
Système : macOS 15.1 sur Apple Silicon / Windows 11 x64
Origine du fichier mbox : Gmail Takeout / Thunderbird / Apple Mail / autre
Taille du fichier et nombre de messages : 2,3 Go, environ 180 000 messages
Étapes :
  1. ...
  2. ...
Résultat attendu : ...
Résultat obtenu : ...
Message d'erreur exact : ...
Lignes du journal : (les dernières lignes du journal, après relecture)
```

Le texte exact de l'erreur compte. Chaque message d'erreur de Mbox Viewer garde une formulation
stable. « L'indexation a échoué : … » et « Parenthèse non fermée » en sont deux exemples. Copiez le
texte tel qu'il s'affiche.

Pour un problème de recherche, donnez la requête tapée et les pastilles d'avertissement affichées
sous la barre de recherche. Pour un problème d'agent IA, nommez le client et le code d'erreur que
l'agent a reçu. Claude Desktop, Claude Code et Cursor sont des clients courants, et
`invalid_token` est un code fréquent.

## Où se trouvent les fichiers journaux ?

L'application écrit ses journaux dans un dossier propre à chaque système. Ne joignez que les
lignes qui entourent le problème.

| Élément | macOS | Windows |
|---|---|---|
| Dossier des journaux | `~/Library/Logs/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` |
| Journal de l'application | `Mbox Viewer.log` dans le dossier des journaux | `Mbox Viewer.log` dans le dossier des journaux |
| Journal du serveur MCP | `mcp-server.log` dans le dossier des journaux | `mcp-server.log` dans le dossier des journaux |
| Journal d'audit MCP | `mcp-audit.jsonl` dans le dossier des journaux | `mcp-audit.jsonl` dans le dossier des journaux |
| Journal du serveur côté Claude Desktop | `~/Library/Logs/Claude/mcp-server-mbox-viewer.log` | `%APPDATA%\Claude\logs\mcp-server-mbox-viewer.log` |

Sur macOS, ouvrez le dossier des journaux depuis le Finder avec **Aller › Aller au dossier…** et
collez le chemin. Sur Windows, collez le chemin dans la barre d'adresse de l'Explorateur de
fichiers. Le bouton **Afficher le journal d'audit** de **Paramètres › Serveur MCP (agents IA)**
montre le journal d'audit dans le Finder ou l'Explorateur de fichiers.

## Que faut-il laisser de côté ?

> Attention : les tickets et les discussions GitHub sont publics. Ne joignez jamais un fichier
> `.mbox`, un index, le dossier `annotations` ou une capture d'écran d'un vrai message.

Laissez aussi de côté les éléments suivants :

- Le jeton d'accès MCP. C'est une chaîne hexadécimale de 64 caractères, présente dans la
  configuration de votre client et dans la variable `MBOX_VIEWER_MCP_TOKEN`. Si vous l'avez publié
  par erreur, cliquez sur **Régénérer le jeton…** dans les Paramètres.
- Les chemins et les noms personnels des journaux. Les journaux ne contiennent jamais le corps des
  messages, mais ils contiennent des chemins de fichiers, et le journal d'audit contient les
  recherches de l'agent. Remplacez-les par des valeurs fictives.
- Les adresses e-mail et les objets. Décrivez plutôt la structure du message qui pose problème.
  « Un message HTML avec 3 images intégrées et une pièce jointe de 40 Mo » en dit assez.

Quand le bug dépend d'un message précis, essayez de fabriquer un petit fichier mbox au contenu
fictif qui le reproduit. Un fichier mbox est du texte brut. Chaque message commence par une ligne
comme `From sender@example.com Mon Jan  1 00:00:00 2024`, suivie de ses en-têtes et de son corps.

## Que se passe-t-il après le signalement ?

Le mainteneur lit le ticket et peut demander des précisions. Les corrections sortent dans une
nouvelle version sur la [page des versions](https://github.com/baptgb/mbox-viewer/releases), et le
journal des modifications du dépôt liste chaque correction. Abonnez-vous au ticket sur GitHub pour
être prévenu quand il évolue.
