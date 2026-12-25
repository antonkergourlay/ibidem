---
title: À quoi sert le serveur MCP
description: Le serveur MCP local de Mbox Viewer permet à Claude Desktop, Claude Code, Cursor ou un autre agent IA de chercher dans les boîtes mail que vous choisissez.
section: mcp
order: 1
updated: 2026-12-06
related:
  - mcp/claude-desktop
  - mcp/permissions
  - mcp/tools
  - command-line/settings-and-ai-model
screenshots:
  - file: settings-mcp-fr.png
    alt: Fenêtre Paramètres de Mbox Viewer ouverte sur la section Serveur MCP (agents IA), avec le serveur activé et la boîte mail All mail cochée
    caption: La section Serveur MCP (agents IA) des Paramètres décide de ce qu'un agent peut voir et faire.
faq:
  - q: Le serveur MCP est-il activé par défaut ?
    a: >-
      Non. Le serveur reste éteint tant que vous n'avez pas coché **Activer le serveur MCP** dans
      la section **Serveur MCP (agents IA)** des Paramètres. Jusque-là, chaque appel d'outil répond
      `mcp_disabled`.
  - q: Mbox Viewer doit-il rester ouvert pour que l'agent fonctionne ?
    a: >-
      Non. Le client lance son propre exemplaire du serveur, qui lit sur le disque les données de
      l'application. Chaque boîte mail doit cependant avoir été ouverte et indexée au moins une
      fois dans Mbox Viewer.
  - q: L'agent peut-il lire toutes les boîtes mail que j'ai ouvertes ?
    a: >-
      Non. L'agent ne voit que les boîtes mail cochées sous **Boîtes mail visibles par l'agent**.
      Rien n'est partagé tant que vous n'en cochez aucune.
  - q: Le serveur MCP ouvre-t-il un port réseau ?
    a: >-
      Non. Le client dialogue avec le serveur par l'entrée et la sortie standard du processus
      (stdio). Aucun autre ordinateur ne peut joindre le serveur.
  - q: L'agent peut-il supprimer ou modifier mes e-mails ?
    a: >-
      Non. Le serveur ouvre les fichiers `.mbox` en lecture seule et ne propose aucun outil qui
      supprime un message. Si **Autoriser les modifications des tags et des dossiers** est coché,
      il peut modifier les tags et les dossiers virtuels. Il ne touche à rien d'autre.
  - q: Quels clients IA fonctionnent avec Mbox Viewer ?
    a: >-
      Tout client MCP capable de lancer un serveur local en stdio fonctionne. La fenêtre
      Paramètres fournit des configurations toutes prêtes pour Claude Desktop, Claude Code et
      Cursor. Elle donne aussi une commande générique pour les autres clients.
  - q: Combien d'outils le serveur propose-t-il ?
    a: >-
      Le serveur propose 19 outils. Douze lisent des données et cinq modifient les tags et les
      dossiers. `save_attachment` et `export_messages` écrivent un fichier dans le dossier d'export
      que vous avez choisi.
  - q: Pourquoi l'agent dit-il qu'une boîte mail n'est pas prête ?
    a: >-
      Le serveur répond `mailbox_not_ready` pendant l'indexation de la boîte mail ou quand son
      fichier a changé sur le disque. Ouvrez la boîte mail dans Mbox Viewer et laissez
      l'indexation se terminer, car le serveur n'indexe jamais un fichier lui-même.
  - q: Puis-je voir ce que l'agent a fait ?
    a: >-
      Oui. Chaque requête est consignée dans le fichier `mcp-audit.jsonl` du dossier de journaux
      de l'application, et ce journal ne contient jamais le contenu des messages. Le bouton
      **Afficher le journal d'audit** des Paramètres montre le fichier dans le Finder ou
      l'Explorateur.
  - q: Puis-je configurer le serveur MCP depuis un terminal ?
    a: >-
      Oui. Fermez l'application, puis lancez `mbox-viewer --set-settings --mcp on` et `mbox-viewer
      --share "All mail"`. La commande `mbox-viewer --mcp-config` affiche la configuration de chaque
      client avec le jeton, alors gardez sa sortie pour vous.
---

Le serveur MCP de Mbox Viewer permet à un agent IA installé sur votre ordinateur de chercher et de
lire dans les boîtes mail que vous choisissez. Cet agent peut être Claude Desktop, Claude Code,
Cursor ou tout autre client du Model Context Protocol (MCP). Le serveur est livré avec
l'application depuis la version 0.4.0. Il est éteint par défaut et ne répond qu'à un client qui
présente votre jeton d'accès.

## Qu'est-ce que MCP ?

Le Model Context Protocol est un standard ouvert qui permet à une application d'IA d'appeler les
outils d'un autre programme. Mbox Viewer en fournit 19. L'agent les appelle pour lister vos boîtes
mail, chercher dans une boîte ou dans toutes, et lire un message, une conversation entière ou le
texte d'une pièce jointe. Il peut aussi compter les messages par expéditeur ou par mois et trouver
des messages similaires. Si vous l'y autorisez, il peut étiqueter des messages, les ranger dans des
dossiers virtuels et les exporter dans un dossier que vous choisissez.

## Comment fonctionne le serveur ?

C'est le client qui démarre le serveur. Il exécute Mbox Viewer avec l'argument `--mcp` dans un
processus enfant et échange des messages avec lui par l'entrée et la sortie standard (stdio).

- Le serveur n'affiche aucune fenêtre et n'ouvre aucun port réseau. Il n'envoie rien sur Internet.
- Il lit les index, les tags et les dossiers virtuels que l'application a déjà construits. Il
  n'indexe jamais un fichier lui-même : ouvrez donc chaque boîte mail dans Mbox Viewer avant de la
  partager.
- Il fonctionne que l'application soit ouverte ou fermée.
- Chaque client démarre son propre processus serveur, et tous lisent les mêmes réglages.
- Il ouvre vos fichiers `.mbox` en lecture seule et ne les modifie jamais.
- Il relit les réglages à chaque requête. Un changement fait dans les Paramètres s'applique donc
  dès l'appel suivant de l'agent.

## Que peut faire un agent avec mon courrier ?

| Action | Ce qu'il faut |
|---|---|
| Chercher dans une boîte mail partagée avec les opérateurs de l'application | Une boîte mail cochée |
| Lire un message ou une conversation entière en texte brut | Une boîte mail cochée |
| Lister les libellés, les tags, les dossiers virtuels et les expéditeurs fréquents | Une boîte mail cochée |
| Créer des tags et des dossiers, étiqueter des messages, les ajouter à des dossiers ou les en retirer | **Autoriser les modifications des tags et des dossiers** |
| Enregistrer une pièce jointe sur le disque | Un **Dossier d'export des pièces jointes** |

L'agent ne supprime jamais de message et ne modifie jamais un fichier `.mbox`. Il ne reçoit jamais
de HTML, ni le contenu binaire d'une pièce jointe. La [Référence des outils](/docs/mcp/tools)
décrit chaque outil avec ses paramètres et ses limites.

## Comment l'activer ?

1. Ouvrez les **Paramètres** avec le bouton en forme de roue dentée de la barre d'outils. Le
   raccourci est `⌘,` sur macOS et `Ctrl+,` sur Windows.
2. Dans la section **Serveur MCP (agents IA)**, cochez **Activer le serveur MCP**. L'application
   crée un jeton d'accès aléatoire de 64 caractères hexadécimaux.
3. Sous **Boîtes mail visibles par l'agent**, cochez les boîtes à partager. Seules les boîtes
   mail déjà ouvertes dans l'application figurent dans cette liste.
4. Branchez ensuite votre client en suivant la page qui lui correspond dans le tableau
   ci-dessous.

<!-- screenshot: settings-mcp-fr.png -->

| Client | Méthode | Mode d'emploi |
|---|---|---|
| Claude Desktop | Fichier d'extension (`.mcpb`) ou configuration JSON | [Configurer Claude Desktop](/docs/mcp/claude-desktop) |
| Claude Code | La commande `claude mcp add` | [Configurer Claude Code](/docs/mcp/claude-code) |
| Cursor | Du JSON dans `~/.cursor/mcp.json` | [Configurer Cursor et les autres clients](/docs/mcp/other-clients) |
| Autres clients stdio | Une commande, un argument et une variable d'environnement | [Configurer Cursor et les autres clients](/docs/mcp/other-clients) |

## Mon courrier quitte-t-il mon ordinateur ?

Le serveur lui-même n'envoie rien sur le réseau. L'agent transmet en revanche ce qu'il lit à son
fournisseur de modèle, comme pour tout fichier que vous lui confiez. Ne partagez que les boîtes
mail que l'agent a le droit de lire. La page
[Autorisations et modèle de sécurité](/docs/mcp/permissions) détaille chaque protection.

> Attention : un e-mail peut contenir du texte écrit pour détourner un agent. On parle d'injection
> de prompt. Le serveur présente le contenu des messages comme une donnée non fiable, mais il ne
> peut pas empêcher un agent qui décide de suivre ce texte. Laissez
> **Autoriser les modifications des tags et des dossiers** décoché et le dossier d'export vide si
> vous n'en avez pas besoin.

## Quelles versions de Mbox Viewer le prennent en charge ?

La version 0.4.0 a ajouté le serveur MCP sur macOS et sur Windows. La version 0.4.1 a ajouté
l'export de l'extension Claude Desktop et le bouton **Copier le jeton**. Gardez la même version
pour l'application et pour l'extension, et exportez de nouveau l'extension après chaque mise à
jour.
