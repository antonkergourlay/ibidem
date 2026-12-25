---
title: Configurer Claude Code
description: Branchez Claude Code sur Mbox Viewer avec une seule commande claude mcp add copiée depuis les Paramètres, puis vérifiez la connexion avec /mcp.
section: mcp
order: 3
updated: 2026-12-02
related:
  - mcp/overview
  - mcp/tools
  - mcp/permissions
faq:
  - q: Où trouver la commande pour Claude Code ?
    a: >-
      Ouvrez **Autres façons de se connecter** dans la section **Serveur MCP (agents IA)** des
      Paramètres et cliquez sur **Copier pour Claude Code**. La commande copiée contient déjà
      votre jeton et le chemin de l'application.
  - q: À quoi sert l'option --scope user ?
    a: >-
      Elle enregistre Mbox Viewer pour tous les projets de votre ordinateur. Sans elle, Claude Code
      n'enregistre le serveur que pour le projet en cours.
  - q: Comment vérifier que Claude Code voit le serveur ?
    a: >-
      Lancez `claude mcp list` dans un terminal, ou tapez `/mcp` dans une session de Claude Code.
      L'entrée `mbox-viewer` apparaît avec l'état de sa connexion.
  - q: Mbox Viewer doit-il être ouvert pendant que Claude Code l'utilise ?
    a: >-
      Non. Claude Code lance son propre exemplaire du serveur, qui lit sur le disque les index de
      l'application. Chaque boîte mail doit avoir été ouverte et indexée au moins une fois dans
      Mbox Viewer.
  - q: La commande échoue dans PowerShell sous Windows. Que faire ?
    a: >-
      Exécutez la même commande depuis `cmd.exe`. Quand Claude Code a été installé avec npm, le
      script `claude.ps1` de PowerShell peut avaler le `--` qui sépare les options de la commande
      du serveur.
  - q: Pourquoi le bouton Copier pour Claude Code est-il grisé ?
    a: >-
      Le bouton reste grisé tant que le serveur est éteint. Sous Windows, il l'est aussi quand le
      chemin de l'application contient `"`, `%`, `$` ou un accent grave. Cochez
      **Activer le serveur MCP**, ou installez Mbox Viewer dans un dossier dont le chemin ne
      contient aucun de ces caractères.
  - q: Que faire après avoir régénéré le jeton ?
    a: >-
      Supprimez l'ancienne entrée avec `claude mcp remove --scope user mbox-viewer`, puis copiez
      et exécutez la nouvelle commande. Ouvrez ensuite une nouvelle session de Claude Code, car un
      changement de jeton demande de redémarrer le client.
  - q: Où Claude Code garde-t-il le jeton ?
    a: >-
      Claude Code stocke le jeton en clair dans `~/.claude.json`, et la commande reste aussi dans
      l'historique de votre shell. Tout programme lancé sous votre compte peut lire ces deux
      fichiers. Cliquez sur **Régénérer le jeton…** si vous pensez que le jeton a fuité.
  - q: Où voir les erreurs du serveur dans Claude Code ?
    a: >-
      Tapez `/mcp` dans une session pour voir l'état du serveur, ou lancez Claude Code avec
      `claude --debug` pour lire ses messages. Un serveur qui s'arrête avant la poignée de main
      MCP écrit la raison sur sa sortie d'erreur.
---

Claude Code se branche sur Mbox Viewer avec une seule commande `claude mcp add`, que vous copiez
depuis la fenêtre Paramètres. Cette commande enregistre le serveur sous le nom `mbox-viewer` pour
tous vos projets et lui transmet votre jeton d'accès dans une variable d'environnement. Claude
Code peut ensuite chercher et lire dans les boîtes mail que vous avez partagées.

## Que faut-il avant de commencer ?

- Il vous faut Mbox Viewer 0.4.0 ou plus récent, et Claude Code sur le même ordinateur.
- Le serveur MCP doit être activé. Ouvrez les **Paramètres**, allez dans
  **Serveur MCP (agents IA)** et cochez **Activer le serveur MCP**.
- Au moins une boîte mail doit être cochée sous **Boîtes mail visibles par l'agent** et
  entièrement indexée.
- Sur macOS, l'application doit tourner depuis le dossier Applications. La commande copiée
  contient le chemin de l'exemplaire en cours d'exécution. Un exemplaire ouvert depuis l'image
  disque ou depuis Téléchargements tourne depuis un chemin temporaire, comme l'explique la page
  [Installer sur macOS](/docs/getting-started/install-macos).

## Étape 1 : copier la commande

1. Dans la section **Serveur MCP (agents IA)**, ouvrez **Autres façons de se connecter**.
2. Cliquez sur **Copier pour Claude Code**. L'application affiche le message
   « Configuration copiée ».

Sur macOS, la commande copiée a cette forme :

```sh
claude mcp add --scope user mbox-viewer -e MBOX_VIEWER_MCP_TOKEN=<token> -- '/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer' --mcp
```

Sous Windows, le chemin est entre guillemets doubles au lieu d'apostrophes. L'application met le
chemin entre guillemets selon votre shell, et vous n'avez jamais à retoucher la commande.

## Étape 2 : l'exécuter dans un terminal

Collez la commande dans un terminal et exécutez-la. Vérifiez ensuite le résultat :

```sh
claude mcp list
```

La liste affiche `mbox-viewer`. Dans une session de Claude Code, la commande `/mcp` montre le
même serveur avec son état. Si une session était déjà ouverte, démarrez-en une nouvelle, car la
première installation demande de redémarrer le client.

## Que signifie chaque partie de la commande ?

| Partie | Rôle |
|---|---|
| `--scope user` | Rend le serveur disponible dans tous les projets. Sans cette option, Claude Code ne l'enregistre que pour le projet en cours. |
| `mbox-viewer` | Le nom du serveur dans Claude Code. |
| `-e MBOX_VIEWER_MCP_TOKEN=<token>` | La variable d'environnement qui porte le jeton d'accès. |
| `--` | La fin des options de Claude Code. Tout ce qui suit forme la commande du serveur. |
| Le chemin entre guillemets | L'exécutable de l'exemplaire de Mbox Viewer que vous utilisez. |
| `--mcp` | L'argument qui démarre l'exécutable en serveur MCP. Le serveur n'ouvre alors aucune fenêtre. |

## Que demander à Claude Code ?

Claude Code lit les instructions du serveur et commence par appeler `list_mailboxes` pour obtenir
les identifiants de vos boîtes mail. Vous pouvez lui demander de retrouver les factures reçues en
2024, de résumer une conversation ou de compter les messages d'un expéditeur. Il écrit ses
requêtes avec les mêmes opérateurs que la barre de recherche de l'application. La
[Référence des outils](/docs/mcp/tools) liste tout ce qu'il peut appeler.

> Attention : Claude Code envoie ce qu'il lit à son fournisseur de modèle. Un e-mail peut aussi
> contenir des instructions destinées à l'agent (injection de prompt). Relisez donc ce que Claude
> Code propose avant d'accepter une modification de tags, de dossiers ou de fichiers.

## Quelles sont les particularités de Windows ?

- Si Claude Code a été installé avec npm et que la commande échoue dans PowerShell, exécutez-la
  depuis `cmd.exe`. Le script `claude.ps1` installé par npm peut avaler le `--`.
- Si le chemin de l'application contient `"`, `%`, `$` ou un accent grave, il ne peut pas être
  écrit sans risque dans une ligne de commande. Le bouton **Copier pour Claude Code** reste alors
  grisé. Installez Mbox Viewer dans un autre dossier pour obtenir la commande.

## Comment mettre à jour ou retirer le serveur ?

Après **Régénérer le jeton…**, le jeton gardé par Claude Code ne fonctionne plus et les outils
répondent `invalid_token`. Supprimez l'entrée, puis ajoutez-la de nouveau avec la nouvelle
commande :

```sh
claude mcp remove --scope user mbox-viewer
```

Faites de même si vous déplacez l'application dans un autre dossier, puisque la commande contient
son chemin. Une mise à jour de Mbox Viewer au même endroit ne demande aucun changement, car la
commande lance l'exemplaire installé.
