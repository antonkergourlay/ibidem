---
title: Utiliser Mbox Viewer dans Docker
description: Mbox Viewer dans Docker : ligne de commande et serveur MCP. La page couvre tags, volume /state, indexation, recherche, modèle IA et sauvegardes.
section: command-line
order: 6.5
updated: 2026-12-08
published: 2026-12-07
related:
  - command-line/overview
  - command-line/automation
  - command-line/index-mailboxes
  - command-line/extract-from-an-archive
  - mcp/other-clients
  - getting-started/where-your-data-lives
  - command-line/reference
faq:
  - q: L'image contient-elle le même programme que l'application de bureau ?
    a: >-
      Oui, mais il n'a pas de fenêtre. L'image contient le même exécutable `mbox-viewer`, mais il est
      compilé sans l'application de bureau. Les 49 commandes, le serveur MCP et `--export-mcpb` y
      fonctionnent comme sur votre ordinateur. `--version` ajoute `(headless)` au numéro de version.
  - q: Quelles architectures sont disponibles ?
    a: >-
      L'image existe pour `linux/amd64` et `linux/arm64`. Docker télécharge celle qui correspond à
      la machine : le même tag fonctionne donc sur un serveur x86, sur un Raspberry Pi 4 ou 5 doté
      d'un système 64 bits et sur un Mac Apple Silicon.
  - q: Pourquoi docker run sans commande affiche-t-il l'aide ?
    a: >-
      La commande par défaut de l'image est `--help`. Un conteneur n'a pas de fenêtre à ouvrir,
      l'image affiche donc l'usage. Quand vous lancez l'exécutable lui-même sans aucun argument, il
      s'arrête avec le code 2 et renvoie vers `--help`.
  - q: Le conteneur et l'application de bureau peuvent-ils partager une bibliothèque ?
    a: >-
      Non. Gardez le dossier de données de l'application hors du conteneur. L'application
      enregistre des chemins de l'hôte que le conteneur ne sait pas lire, le conteneur enregistre
      des chemins `/data` que l'application ne sait pas lire, et le verrou qui les sépare ne
      traverse pas de façon fiable la machine virtuelle de Docker Desktop.
  - q: Où se trouve le jeton MCP ?
    a: >-
      Il se trouve dans le fichier `settings.json` du volume `/state`. `--mcp-config --json`
      l'affiche, et la commande `jq` de cette page l'extrait. `--regenerate-mcp-token --yes` le
      remplace.
  - q: Pourquoi ajouter --init ?
    a: >-
      Cette option fait réagir la commande tout de suite à Ctrl-C et à `docker stop`. Sans elle, la
      commande tourne comme processus 1 du conteneur : une commande de lecture ou le serveur MCP
      ignore alors ces signaux jusqu'à ce que Docker l'arrête de force au bout de 10 secondes.
  - q: Comment passer à une nouvelle version ?
    a: >-
      Téléchargez le nouveau tag et utilisez-le dans vos commandes. Le volume `/state` reste tel
      quel. Quand une nouvelle version change le format de l'index, `--list-mailboxes` affiche la
      boîte mail comme `stale`, et `--reindex` reconstruit son index, comme le fait l'application
      à l'ouverture. L'image de la dernière version est rafraîchie chaque semaine avec les paquets
      système du moment : relancez `docker pull` pour les obtenir.
  - q: Puis-je construire l'image moi-même ?
    a: >-
      Oui. Clonez le dépôt et lancez `docker build -t mbox-viewer .` depuis sa racine. La
      compilation se fait dans Docker : votre ordinateur n'a besoin ni de Rust ni de Node.
  - q: Le conteneur a-t-il besoin du réseau ?
    a: >-
      Seuls `--install-model` et `--reinstall-model` utilisent le réseau, pour télécharger une fois
      le modèle de recherche IA. Les autres commandes lisent le courrier monté et le volume :
      `--network none` leur convient.
---

L'image officielle `ghcr.io/baptgb/mbox-viewer` fait tourner la version de Mbox Viewer {{version}}
qui n'a pas de fenêtre. Elle contient les mêmes commandes et le même serveur MCP que l'application
de bureau, pour `linux/amd64` et `linux/arm64`. Elle convient aux serveurs, aux NAS et aux tâches
planifiées, là où aucun bureau n'est disponible. Cette page montre comment garder les données dans
un volume, indexer et chercher votre courrier, connecter un assistant IA et sauvegarder la
bibliothèque. La [vue d'ensemble](/docs/command-line/overview) explique la ligne de commande
elle-même.

## Quelle image télécharger ?

L'image est publiée sur le GitHub Container Registry avec trois sortes de tags :

| Tag | Ce qu'il désigne |
|---|---|
| `{{version}}` | Cette version. L'exécutable ne change jamais ; tant qu'elle est la dernière version publiée, les paquets système de l'image sont rafraîchis chaque semaine. Utilisez ce tag dans les scripts et les configurations MCP. |
| `X.Y`, la version mineure | La dernière version corrective de cette version mineure. |
| `latest` | La dernière version publiée. |

```sh
docker pull ghcr.io/baptgb/mbox-viewer:{{version}}
docker run --rm ghcr.io/baptgb/mbox-viewer:{{version}} --version
```

La seconde commande affiche `mbox-viewer {{version}} (headless)`. Le suffixe `(headless)` indique à
un script qu'il utilise la version sans fenêtre.

## Où le conteneur garde-t-il ses données ?

Tout ce que le conteneur conserve se trouve sous `/state`. Montez-y un volume nommé, créé une fois
pour toutes :

```sh
docker volume create mbox-viewer-state
```

| Contenu | Chemin dans le conteneur |
|---|---|
| Dossier de données (liste des boîtes mail, index, imports, tags et dossiers) | `/state/com.mboxviewer.viewer/` |
| Réglages et jeton MCP | `/state/com.mboxviewer.viewer/settings.json` |
| Journaux, journal du serveur MCP et journal d'audit | `/state/com.mboxviewer.viewer/logs/` (`mcp-server.log`, `mcp-audit.jsonl`) |
| Modèle de recherche IA | `/state/com.mboxviewer.viewer/models/` |

`docker run --rm -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:{{version}} --paths`
affiche ces dossiers. Deux choses ne restent pas dans le volume :

- `--extract` travaille dans un dossier temporaire sous `/tmp` dans le conteneur et le supprime à
  la fin.
- Les fichiers écrits par `--out` vont là où vous les envoyez. Sans dossier monté, `--rm` les
  supprime avec le conteneur.

## Comment indexer ma première boîte mail ?

Montez le dossier qui contient votre courrier sur `/data`, en lecture seule, et donnez le chemin
vu depuis le conteneur :

```sh
docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" \
  ghcr.io/baptgb/mbox-viewer:{{version}} --index /data/Takeout/takeout-001.zip
```

La bibliothèque enregistre le chemin que voit le conteneur. Ici, c'est
`/data/Takeout/takeout-001.zip`. La lecture d'un message relit ce fichier plus tard : montez donc
toujours le courrier au même chemin, pour chaque commande suivante et pour le serveur MCP. Un zip
Google Takeout ou un fichier `.gz` est extrait dans le volume avant d'être indexé. `/state` doit
donc avoir la place du courrier décompressé et de son index.

Une boîte mail indexée depuis une archive zip prend le nom de son entrée, et non celui de
l'archive. Un zip Takeout qui contient une seule boîte mail donne `All mail Including Spam and
Trash`. Il ne donne jamais `Takeout`. Le JSON de `--index --json` donne ce nom dans
`mailbox.name`, et `--list-mailboxes` liste toutes les boîtes mail. Le chemin de la source désigne
aussi sa boîte mail, tant que le même montage `/data` est présent. Les exemples de cette page
l'utilisent.

[Indexer des boîtes mail en ligne de commande](/docs/command-line/index-mailboxes)
décrit chaque type de source et le résultat de `--index`.

## Comment chercher, lire et exporter ?

Désignez la boîte mail par le chemin de sa source ou par son nom :

```sh
docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" \
  ghcr.io/baptgb/mbox-viewer:{{version}} \
  --search /data/Takeout/takeout-001.zip 'from:alice has:attachment' --json

docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" \
  ghcr.io/baptgb/mbox-viewer:{{version}} \
  --message "All mail Including Spam and Trash" 1834217
```

Un export écrit un fichier : il lui faut un dossier monté dans le conteneur, où il a le droit
d'écrire. Créez ce dossier d'abord. Un dossier que Docker crée pour un montage appartient à root,
et le conteneur ne peut pas y écrire :

```sh
mkdir -p out
docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" -v "$PWD/out:/out" \
  ghcr.io/baptgb/mbox-viewer:{{version}} \
  --export /data/Takeout/takeout-001.zip --query 'label:Invoices' --out /out
```

Le conteneur écrit sous l'identifiant d'utilisateur 1000 : ce dossier doit donc être accessible
en écriture à cet utilisateur. La section sur les utilisateurs, plus bas, donne les autres
solutions. Avec `-t`, `docker run` affiche la ligne de progression d'une commande longue mise à
jour sur place, comme le fait un terminal.

## Comment extraire les messages d'une archive ?

`--extract` exporte les résultats d'une requête directement depuis une archive, sans l'ajouter à
la bibliothèque :

```sh
mkdir -p out
docker run --rm --init -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" -v "$PWD/out:/out" \
  ghcr.io/baptgb/mbox-viewer:{{version}} --extract /data/Takeout/takeout-001.zip \
  --query 'from:alice@example.com OR to:alice@example.com' --out /out
```

La copie privée de l'archive et son index vont dans le dossier `/tmp` du conteneur. Pour une
grosse archive, montez un dossier qui a assez de place et passez-le à `--work-dir`. Ajoutez par
exemple `-v /srv/scratch:/work` et `--work-dir /work`. `--tmpfs /tmp` garde plutôt la copie en
mémoire. [Extraire les messages qui correspondent à une recherche](/docs/command-line/extract-from-an-archive)
explique les options et les limites.

## Comment connecter un assistant IA au conteneur ?

Le serveur MCP tourne dans le conteneur et échange avec l'assistant par l'entrée et la sortie
standard. Activez-le d'abord, partagez une boîte mail et lisez le jeton :

```sh
docker run --rm -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:{{version}} --set-settings --mcp on
docker run --rm -v mbox-viewer-state:/state -v "$HOME/Mail:/data:ro" \
  ghcr.io/baptgb/mbox-viewer:{{version}} --share /data/Takeout/takeout-001.zip
docker run --rm -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:{{version}} --mcp-config --json \
  | jq -r '.claude_desktop_json | fromjson | .mcpServers["mbox-viewer"].env.MBOX_VIEWER_MCP_TOKEN'
```

`--share` monte aussi `/data`, car le chemin doit exister dans le conteneur pour désigner la boîte
mail. `--mcp-config` affiche des extraits qui commencent par `/usr/local/bin/mbox-viewer`, et votre
assistant ne peut pas lancer ce chemin sur l'hôte. Écrivez plutôt la forme `docker run`. Pour
Claude Desktop, la configuration devient :

```json
{
  "mcpServers": {
    "mbox-viewer": {
      "command": "docker",
      "args": ["run", "-i", "--rm", "--init",
               "-v", "mbox-viewer-state:/state",
               "-v", "/home/alex/Mail:/data:ro",
               "-e", "MBOX_VIEWER_MCP_TOKEN",
               "ghcr.io/baptgb/mbox-viewer:{{version}}", "--mcp"],
      "env": { "MBOX_VIEWER_MCP_TOKEN": "<token>" }
    }
  }
}
```

Pour Claude Code, une seule commande ajoute le même serveur :

```sh
claude mcp add --scope user mbox-viewer -e MBOX_VIEWER_MCP_TOKEN=<token> -- \
  docker run -i --rm --init -v mbox-viewer-state:/state -v /home/alex/Mail:/data:ro \
  -e MBOX_VIEWER_MCP_TOKEN ghcr.io/baptgb/mbox-viewer:{{version}} --mcp
```

- `-i` garde l'entrée standard ouverte pour les messages de l'assistant. N'ajoutez pas `-t` : un
  terminal altérerait le protocole.
- `-e MBOX_VIEWER_MCP_TOKEN` sans valeur transmet le jeton depuis l'environnement de l'assistant.
  Le jeton n'apparaît ainsi jamais dans les arguments.
- `--init` permet à l'assistant d'arrêter le serveur quand il se ferme.
- Le montage du courrier doit être le même que celui de `--index`.

Si vous laissez l'assistant exporter des messages, choisissez un dossier monté comme dossier
d'export. Lancez `--set-settings --mcp-export-dir /exports` avec `-v "$HOME/Exports:/exports"`,
car le dossier doit exister dans le conteneur. Ajoutez ensuite le même montage dans les `args` de
la configuration.
[Configurer Cursor et les autres clients](/docs/mcp/other-clients) indique où chaque client garde
sa configuration.

## Comment installer le modèle de recherche IA ?

Lancez `--install-model` une fois. Le modèle va dans le volume, et chaque conteneur suivant l'y
trouve :

```sh
docker run --rm --init -v mbox-viewer-state:/state ghcr.io/baptgb/mbox-viewer:{{version}} --install-model
```

Le téléchargement pèse 149 Mo. Derrière un proxy, passez `-e HTTPS_PROXY=http://proxy.example.com:3128`,
et `-e NO_PROXY` pour les hôtes à joindre directement. Quand le modèle est installé, `--index`
prépare chaque nouvelle boîte mail pour la recherche IA.
[Gérer les réglages et le modèle IA depuis un terminal](/docs/command-line/settings-and-ai-model)
décrit les commandes du modèle.

## Comment sauvegarder et restaurer les données ?

Copiez tout le volume dans une archive, à un moment où aucune indexation ni aucune autre commande
qui réserve la bibliothèque ne tourne :

```sh
docker run --rm -v mbox-viewer-state:/state:ro -v "$PWD:/backup" debian:bookworm-slim \
  tar -C /state -czf /backup/mbox-viewer-state.tgz .
```

Pour la restaurer dans un volume vide, lancez :

```sh
docker run --rm -v mbox-viewer-state:/state -v "$PWD:/backup:ro" debian:bookworm-slim \
  tar -C /state -xzf /backup/mbox-viewer-state.tgz
```

L'archive contient les index, les tags et les dossiers, les réglages et le jeton. Gardez-la aussi
privée que le courrier lui-même. Les tags et les dossiers sont la seule partie qui ne se
reconstruit pas à partir du courrier.

## Sous quel utilisateur tourne le conteneur ?

Le conteneur tourne sous l'identifiant d'utilisateur 1000 et l'identifiant de groupe 1000. Un
volume nommé fonctionne tel quel, car Docker lui donne le propriétaire du dossier `/state` de
l'image.

- Un montage de dossier pour `/state` doit appartenir à l'identifiant 1000. Lancez d'abord
  `sudo chown 1000:1000` sur le dossier.
- Les montages de courrier doivent seulement être lisibles.
- Chaque dossier où le conteneur écrit doit exister avant le lancement et être accessible en
  écriture à l'identifiant 1000. C'est le cas de `--out`, de `--work-dir` et du dossier d'export
  du serveur MCP.

Sur une machine où votre utilisateur a un autre identifiant, comme un runner GitHub, lancez plutôt
le conteneur sous votre propre identifiant :

```sh
mkdir -p state out
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD/state:/state" -v "$PWD/out:/out" \
  ghcr.io/baptgb/mbox-viewer:{{version}} --paths
```

Avec `--user`, montez `/state` depuis un dossier qui appartient à cet utilisateur. Un volume nommé
appartient à l'identifiant 1000, et seul cet utilisateur peut l'ouvrir.

## Quelles sont les limites ?

- L'image n'a pas de fenêtre. `mbox-viewer` lancé sans commande s'arrête avec le code 2.
- Un volume contient une bibliothèque. Le dossier de données est toujours
  `/state/com.mboxviewer.viewer` : deux bibliothèques demandent donc deux volumes, que vous montez
  tour à tour.
- Ne montez jamais le dossier de données de l'application de bureau dans le conteneur. La FAQ
  ci-dessous explique pourquoi.
- Le courrier doit rester monté au chemin qu'il avait lors de l'indexation.
- `--mcp-config` affiche des chemins du conteneur. Écrivez la forme `docker run` de cette page dans
  la configuration de l'assistant.
- Le conteneur tourne en UTC. Passez `-e TZ=Europe/Paris` pour afficher les heures locales dans la
  sortie texte et compter les mois de `--stats` dans votre fuseau horaire.
- Sans `--init`, Ctrl-C et `docker stop` attendent 10 secondes avant que Docker arrête de force une
  commande de lecture ou le serveur MCP. Les commandes qui réservent la bibliothèque traitent le
  signal et annulent proprement leurs tâches.
- Deux conteneurs qui partagent un volume sur une même machine attendent leur tour, comme le font
  deux commandes sur un ordinateur. Sur un système de fichiers réseau, le verrou n'est pas garanti :
  gardez `/state` sur un volume local.
