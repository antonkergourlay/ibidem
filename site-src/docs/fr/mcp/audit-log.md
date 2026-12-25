---
title: Journal d'audit
description: Mbox Viewer note chaque requête MCP dans mcp-audit.jsonl avec l'outil, la boîte mail, les arguments et le résultat. Le contenu des messages n'y figure jamais.
section: mcp
order: 7
updated: 2026-12-02
related:
  - mcp/permissions
  - mcp/tools
  - mcp/overview
faq:
  - q: Où se trouve le journal d'audit MCP ?
    a: >-
      Le journal d'audit est le fichier `mcp-audit.jsonl` du dossier de journaux de l'application.
      Sur macOS, ce dossier est `~/Library/Logs/com.mboxviewer.viewer/`, et sous Windows c'est
      `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\`.
  - q: Comment ouvrir le journal d'audit depuis l'application ?
    a: >-
      Cliquez sur **Afficher le journal d'audit** en bas de la section **Serveur MCP (agents IA)**
      des Paramètres. L'application montre le fichier dans le Finder ou l'Explorateur, et elle le
      crée d'abord s'il n'existe pas encore.
  - q: Le journal d'audit contient-il mes e-mails ?
    a: >-
      Non. Le journal ne contient jamais le corps des messages, leurs sujets, leurs extraits ni le
      jeton. Il consigne en revanche les requêtes de recherche et les identifiants de messages
      envoyés par l'agent, qui peuvent révéler ce que vous avez demandé.
  - q: Puis-je désactiver le journal d'audit ?
    a: >-
      Non. Le serveur consigne chaque requête et refuse une requête qu'il ne peut pas consigner. Un
      disque plein ou un fichier verrouillé bloque donc l'agent au lieu de laisser un trou dans le
      journal.
  - q: Quelle taille le journal d'audit peut-il atteindre ?
    a: >-
      Le fichier tourne à 10 Mio. Le serveur le renomme en `mcp-audit.1.jsonl` et commence un
      nouveau fichier. Le dossier de journaux garde donc au plus 20 Mio environ de lignes d'audit.
  - q: Pourquoi certaines modifications apparaissent-elles deux fois dans le journal ?
    a: >-
      Un outil qui modifie quelque chose écrit une ligne d'intention avec `"result": "started"`
      avant d'agir, puis une seconde ligne avec son résultat. Si la ligne de résultat manque, la
      modification a peut-être eu lieu.
  - q: Quelqu'un peut-il modifier le journal d'audit ?
    a: >-
      Oui. Tout programme lancé sous votre compte peut modifier le fichier. Le journal est donc
      une trace et pas une preuve. Sur macOS, seul votre compte peut lire et modifier ce fichier.
  - q: Les requêtes refusées sont-elles consignées elles aussi ?
    a: >-
      Oui. Une requête refusée parce que le serveur est éteint, que le jeton est faux ou que la
      boîte mail n'est pas partagée reçoit une ligne avec son code d'erreur, par exemple
      `mcp_disabled` ou `mailbox_not_allowed`.
  - q: À quoi sert mcp-server.log ?
    a: >-
      C'est le journal de diagnostic du processus serveur, rangé dans le même dossier de journaux.
      Il contient les problèmes de démarrage et les erreurs internes. Il ne contient jamais le
      contenu des messages, les arguments ni le jeton.
---

Mbox Viewer consigne chaque requête d'un agent IA dans le fichier `mcp-audit.jsonl`. Chaque ligne
indique l'heure, l'outil, la boîte mail, un résumé des arguments et le résultat ou le code
d'erreur. Le contenu des messages et le jeton n'y figurent jamais. Le bouton
**Afficher le journal d'audit** des Paramètres ouvre le dossier qui contient ce fichier.

## Où se trouve le journal d'audit ?

Le fichier se trouve dans le dossier de journaux de l'application.

| Système | Journal d'audit |
|---|---|
| macOS | `~/Library/Logs/com.mboxviewer.viewer/mcp-audit.jsonl` |
| Windows | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\mcp-audit.jsonl` |

Pour le retrouver depuis l'application, ouvrez les **Paramètres**, allez dans
**Serveur MCP (agents IA)** et cliquez sur **Afficher le journal d'audit**. L'application montre
le fichier dans le Finder ou l'Explorateur. Elle ne l'ouvre jamais avec une autre application.

## À quoi ressemble une ligne ?

Chaque ligne est un objet JSON. Une recherche donne par exemple :

```json
{"ts":"2026-12-02T09:14:03.512Z","tool":"search_messages","mailbox":"3f2a9c0d1b4e5f67","args_summary":{"limit":20,"query":"from:olivia has:attachment"},"result":{"returned":12,"total":12},"error":null}
```

| Champ | Contenu |
|---|---|
| `ts` | L'heure de la requête en UTC, à la milliseconde |
| `tool` | Le nom de l'outil, ou `resources/list`, `resources/templates/list` ou `resources/read` pour une requête de ressource |
| `mailbox` | L'identifiant de la boîte mail, ou `null` quand la requête n'en nomme aucune |
| `args_summary` | Un court résumé des arguments |
| `result` | Un résumé du résultat, ou `null` après une erreur |
| `error` | Le code d'erreur, ou `null` après un succès |

## Que consigne le journal, et que laisse-t-il de côté ?

Le résumé des arguments garde les valeurs suivantes.

- La requête de recherche ou le préfixe d'expéditeur est coupé à 200 caractères et débarrassé des
  caractères de contrôle.
- Le journal garde le nombre d'identifiants de messages et les 20 premiers d'entre eux.
- Il garde aussi les noms ou identifiants de tags et de dossiers, le nom de fichier et les
  limites.

Le résumé du résultat garde des comptes. Il note par exemple le nombre de résultats, l'indicateur
`created` d'un nouveau tag ou dossier, ou le nom et la taille d'un fichier enregistré.

Le journal ne contient jamais le corps des messages, leurs sujets, leurs extraits, le jeton ni la
ligne de commande du serveur.

> Remarque : les requêtes de recherche peuvent quand même révéler ce que vous avez demandé à
> l'agent. Une requête comme `from:doctor subject:results` apparaît dans le journal telle qu'elle
> a été envoyée.

## Comment les modifications sont-elles consignées ?

Cinq outils modifient les tags et les dossiers, et `save_attachment` écrit un fichier. Chacun de
ces six outils écrit une ligne d'intention avec `"result": "started"` avant d'agir.
Une seconde ligne avec le résultat suit.

- Si le serveur ne peut pas écrire la ligne d'intention, il refuse l'appel avant d'agir.
- Si seule la ligne de résultat échoue, la ligne d'intention a déjà consigné la modification.
  L'agent reçoit alors le vrai résultat.
- Une lecture dont la ligne ne peut pas être écrite est retenue, et l'agent reçoit l'erreur
  `internal`.

Le journal échoue donc en position fermée. Un disque plein ou un dossier de journaux impossible à
écrire bloque l'agent plutôt que de laisser une requête hors du journal.

## Quelle taille le fichier atteint-il ?

Le serveur fait tourner le fichier quand il atteint 10 Mio. Il le renomme en `mcp-audit.1.jsonl`,
qui remplace le fichier précédent de même nom, et commence un nouveau `mcp-audit.jsonl`. Chaque
client démarre son propre processus serveur, et tous écrivent dans le même fichier. Le fichier de
verrou `mcp-audit.lock` se trouve dans le même dossier. Il garde leurs lignes et la rotation en
ordre.

Une ligne fait au plus 4 Kio. Une requête aux arguments démesurés garde son heure, son outil, sa
boîte mail et son erreur, et son `args_summary` devient `{"truncated": true}`. Un client ne peut donc
pas chasser les lignes précédentes des deux fichiers avec quelques requêtes énormes.

## Comment suivre le journal pendant que l'agent travaille ?

Suivez le fichier dans un terminal. Sur macOS, lancez :

```sh
tail -f ~/Library/Logs/com.mboxviewer.viewer/mcp-audit.jsonl
```

Sous Windows, lancez cette commande dans PowerShell :

```powershell
Get-Content -Wait "$env:LOCALAPPDATA\com.mboxviewer.viewer\logs\mcp-audit.jsonl"
```

## Quels autres journaux peuvent aider ?

| Journal | Emplacement | Contenu |
|---|---|---|
| `mcp-server.log` | Le dossier de journaux de l'application | Les problèmes de démarrage et les erreurs internes du serveur. Au démarrage, un fichier de plus de 5 Mio est renommé en `mcp-server.1.log`. |
| Claude Desktop | `~/Library/Logs/Claude/` sur macOS, `%APPDATA%\Claude\logs\` sous Windows | Les messages du serveur tels que Claude Desktop les voit, dans `mcp-server-mbox-viewer.log` ou, pour l'extension, dans un fichier qui porte le nom de Mbox Viewer. |
| Claude Code | La commande `/mcp` et `claude --debug` | L'état et les messages du serveur. |

> Attention : le journal d'audit n'est pas infalsifiable. Tout programme lancé sous votre compte
> peut le modifier ou le supprimer. Sur macOS, seul votre compte peut lire et modifier ce fichier.
