---
title: Ligne de commande
description: Mbox Viewer a une ligne de commande qui indexe, cherche, étiquette, exporte et extrait des messages. Cette page renvoie au guide de chaque tâche.
section: about
order: 6
updated: 2026-12-07
published: 2026-12-02
related:
  - command-line/overview
  - command-line/search-and-read
  - command-line/index-mailboxes
  - command-line/extract-from-an-archive
  - command-line/tags-and-folders
  - command-line/settings-and-ai-model
  - command-line/reference
faq:
  - q: La ligne de commande modifie-t-elle mes boîtes mail ?
    a: >-
      Cela dépend de la commande. Les commandes de lecture, comme `--search`, `--count` et
      `--export`, ne changent rien dans le dossier de données et laissent vos fichiers de messagerie
      intacts. Les commandes de tags et de dossiers ne modifient que les tags et les dossiers d'une
      boîte mail, comme le fait l'application. Les commandes qui modifient la liste des boîtes mail,
      les index, les réglages ou le modèle de recherche IA, comme `--index`, `--remove` et
      `--install-model`, ne tournent que lorsque l'application est fermée.
  - q: Peut-on lancer une commande pendant que l'application est ouverte ?
    a: >-
      Oui, la plupart des commandes le peuvent. La lecture, la recherche, l'export, l'extraction et
      toutes les commandes de tags et de dossiers fonctionnent pendant que l'application tourne.
      Les autres commandes s'arrêtent avec le code 5 sans rien changer, et `--wait` les fait
      démarrer dès que l'application se ferme.
  - q: Où se trouve l'exécutable sur mon système ?
    a: >-
      Sur macOS, c'est `/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer`. Sur Windows,
      c'est `mbox-viewer.exe` dans le dossier d'installation, et sur Linux, c'est
      `/usr/bin/mbox-viewer` ou le fichier AppImage.
  - q: Peut-on indexer une boîte mail sans ouvrir l'application ?
    a: >-
      Oui. `mbox-viewer --index ~/Mail/Archive.mbox` ajoute le fichier à la liste des boîtes mail et
      l'indexe. La commande accepte les fichiers mbox, les dossiers, les groupes de fichiers `.eml`
      et les archives zip de Google Takeout.
  - q: Peut-on sortir quelques messages d'une archive sans l'ajouter à la liste des boîtes mail ?
    a: >-
      Oui. `--extract` indexe une copie privée de l'archive, exporte les messages qui répondent à
      une requête et supprime la copie. La commande fonctionne pendant que l'application est
      ouverte et ne laisse rien dans la liste des boîtes mail.
  - q: Faut-il le jeton MCP pour utiliser la ligne de commande ?
    a: >-
      Non. La ligne de commande tourne sous votre propre compte et lit directement le dossier de
      données de l'application. Elle n'a pas besoin de jeton, voit toutes les boîtes mail et
      n'écrit rien dans le journal d'audit MCP.
  - q: Comment utiliser les résultats dans un script ?
    a: >-
      Ajoutez `--json`. La commande écrit un seul document JSON sur la sortie standard et ses
      erreurs sur la sortie d'erreur, et le code de sortie distingue le succès de l'échec.
  - q: Comment voir les options d'une commande ?
    a: >-
      Lancez `mbox-viewer --help <command>`. `mbox-viewer --help extract` en est un exemple. L'aide
      affiche l'usage, les options, la forme du JSON et les codes de sortie de cette commande.
---

Mbox Viewer a une ligne de commande qui fait presque tout ce que fait la fenêtre. C'est
l'exécutable de l'application que vous lancez avec une option de commande, comme
`mbox-viewer --search`, et elle n'ouvre aucune fenêtre. Chaque commande écrit un texte lisible, ou
un seul document JSON avec `--json`. Vous pouvez donc l'utiliser dans des scripts shell, des
tâches planifiées et d'autres programmes. La version 0.5.1 ou une version ultérieure sait chercher et lire. La
version 0.10.0 ou une version ultérieure sait aussi indexer des boîtes mail, extraire des messages
d'archives, ajouter des tags et ranger des messages dans des dossiers, modifier les réglages et
installer le modèle de recherche IA. Une version sans fenêtre la fait tourner sur les serveurs
grâce à l'[image Docker](/docs/command-line/docker), et des
[tâches planifiées](/docs/command-line/automation) la lancent chaque nuit.

```sh
mbox-viewer --index ~/Downloads/takeout-001.zip ~/Downloads/takeout-002.zip
mbox-viewer --search "All mail" 'from:olivia has:attachment' --limit 10
mbox-viewer --add-tag "All mail" urgent --query 'from:boss has:attachment'
mbox-viewer --extract takeout-001.zip --query 'from:bank after:2024/01/01' --out ~/Exports
```

## Quelle page traite de ma tâche ?

| Page | Ce qu'elle traite |
|---|---|
| [Utiliser Mbox Viewer depuis un terminal](/docs/command-line/overview) | Elle montre où se trouve l'exécutable et comment une ligne de commande est construite. Elle explique aussi ce qui fonctionne avec l'application ouverte, `--wait`, les codes de sortie, l'affichage de la progression et les formes propres à Windows. |
| [Chercher et lire vos messages en ligne de commande](/docs/command-line/search-and-read) | Elle traite de la liste, de la recherche, du comptage et de la lecture des messages, de la source d'origine, des pièces jointes et de la recherche IA. |
| [Indexer des boîtes mail en ligne de commande](/docs/command-line/index-mailboxes) | Elle explique comment ajouter des fichiers et des archives, les tenir à jour, les retirer et planifier une mise à jour nocturne. |
| [Extraire les messages qui correspondent à une recherche](/docs/command-line/extract-from-an-archive) | Elle traite de `--extract` sur une archive qui reste hors de la liste des boîtes mail, et de `--export` depuis une boîte mail de la liste. |
| [Étiqueter et classer des messages par script](/docs/command-line/tags-and-folders) | Elle explique les tags, les dossiers statiques, les dossiers dynamiques, les options de sélection et `--dry-run`. |
| [Gérer les réglages et le modèle IA depuis un terminal](/docs/command-line/settings-and-ai-model) | Elle traite des réglages, du partage avec les agents IA, de la configuration MCP et du modèle de recherche IA. |
| [Utiliser Mbox Viewer dans Docker](/docs/command-line/docker) | Elle traite de l'image officielle, du volume `/state`, des montages, du serveur MCP dans un conteneur et des sauvegardes. |
| [Automatiser Mbox Viewer avec des tâches planifiées](/docs/command-line/automation) | Elle montre des tâches pour cron, systemd, launchd et GitHub Actions, des extractions RGPD, des comptages de conservation et des traitements `jq`. |
| [Référence de la ligne de commande](/docs/command-line/reference) | Elle liste chaque commande avec ses options, son JSON et ses codes de sortie. |

## À quoi la ligne de commande n'est-elle pas destinée ?

La ligne de commande répond à la personne devant le clavier. Elle n'utilise ni le jeton MCP ni la
liste des boîtes mail partagées avec les agents IA, et elle n'écrit rien dans le journal d'audit
MCP. Pour un agent IA, utilisez [le serveur MCP](/docs/mcp/overview), qui applique ces
autorisations et consigne chaque requête. Quelques fonctions de la fenêtre n'ont pas de commande,
car elles ouvrent une boîte de dialogue ou une autre application. Enregistrer une pièce jointe avec
`--save-attachment`, puis l'ouvrir avec `open`, `xdg-open` ou `start`, remplace le bouton
**Ouvrir** du volet de lecture.
