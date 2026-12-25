---
title: Automatiser Mbox Viewer avec des tâches planifiées
description: Lancez Mbox Viewer à heure fixe avec cron, systemd, launchd ou GitHub Actions. Les exemples vérifient une archive, traitent une demande RGPD et utilisent jq.
section: command-line
order: 6.7
updated: 2026-12-07
published: 2026-12-07
related:
  - command-line/overview
  - command-line/docker
  - command-line/index-mailboxes
  - command-line/extract-from-an-archive
  - command-line/search-and-read
  - command-line/reference
faq:
  - q: Une tâche peut-elle tourner pendant que l'application est ouverte ?
    a: >-
      Oui, quand elle lit, cherche, exporte, extrait ou étiquette des messages. Les commandes qui
      modifient la liste des boîtes mail, les index, les réglages ou le modèle de recherche IA
      s'arrêtent avec le code 5 tant que l'application est ouverte. Ajoutez `--wait 6h` pour
      qu'elles démarrent dès que vous quittez l'application.
  - q: Que se passe-t-il si la tâche tourne pendant que l'application indexe ?
    a: >-
      Une commande de lecture répond `mailbox_not_ready` pour la boîte mail que l'application
      indexe, et elle s'arrête avec le code 1. Une commande qui a besoin que l'application soit
      fermée attend avec `--wait`, ou s'arrête avec le code 5 sans rien changer.
  - q: Comment savoir qu'une tâche a échoué ?
    a: >-
      Testez son code de sortie. 0 signifie un succès, 5 signifie que le dossier de données était
      occupé et 6 signifie qu'une tâche a tourné et a échoué pour au moins une boîte mail. Le texte
      de l'erreur va sur la sortie d'erreur, que le planificateur peut garder dans un journal ou
      envoyer par mail.
  - q: --update réindexe-t-il tout chaque nuit ?
    a: >-
      Non. Il compare chaque boîte mail à sa source et n'indexe de nouveau que celles qui ont
      changé. Un fichier modifié est relu depuis le début, car l'index n'est jamais mis à jour sur
      place.
  - q: Peut-on séparer deux bibliothèques dans des tâches ?
    a: >-
      Oui. Avec Docker, donnez à chaque bibliothèque son propre volume pour `/state`. Sous Linux,
      réglez `XDG_DATA_HOME` sur un dossier différent pour chaque tâche, car le dossier de données
      est `$XDG_DATA_HOME/com.mboxviewer.viewer`.
  - q: Une extraction planifiée laisse-t-elle quelque chose derrière elle ?
    a: >-
      Non. `--extract` supprime son dossier de travail à la fin, y compris après une erreur ou un
      signal. Seuls les fichiers du dossier `--out` restent.
  - q: Comment garder les journaux d'une tâche ?
    a: >-
      Redirigez la sortie standard vers un fichier JSON et la sortie d'erreur vers un fichier de
      journal, comme le font les exemples de cette page. Avec systemd, les deux vont dans le
      journal, et `journalctl --user -u` les affiche.
  - q: Peut-on lancer des tâches en parallèle ?
    a: >-
      Oui, les commandes de lecture, les commandes de tags et de dossiers et `--extract` tournent
      côte à côte. Les commandes qui réservent la bibliothèque passent chacune leur tour. La seconde
      attend avec `--wait`, ou s'arrête avec le code 5.
---

Chaque commande de Mbox Viewer écrit un document JSON avec `--json`, envoie sa progression sur la
sortie d'erreur et renvoie un code de sortie qu'un planificateur peut tester. Elle se prête donc
aux tâches de nuit. Une tâche peut tenir la bibliothèque à jour, vérifier une archive exportée,
extraire le courrier d'une personne ou compter les vieux messages. Cette page montre comment
écrire une telle tâche, puis comment la lancer avec cron, systemd, launchd et GitHub Actions. Les
exemples écrivent `mbox-viewer`. La [vue d'ensemble](/docs/command-line/overview) donne le chemin
complet de l'exécutable sur chaque système.

## À quoi ressemble une commande planifiée ?

Une tâche n'a pas de terminal. Elle ne doit donc afficher aucune progression, elle doit garder le
résultat et signaler les échecs par son code de sortie :

```sh
mbox-viewer --update --wait 6h --json --progress none > update.json
status=$?
```

- `--json` écrit le résultat sous la forme d'un document JSON sur la sortie standard.
- `--progress none` réserve la sortie d'erreur aux erreurs et aux remarques.
- `--wait 6h` permet à une commande qui a besoin que l'application soit fermée de démarrer dès que
  vous la quittez. La commande s'arrête avec le code 5 si l'application est encore ouverte au bout
  de six heures.
- `$?` contient le code de sortie. Testez-le avant de lire le fichier JSON.

| Code | Sens pour une tâche |
|---|---|
| 0 | La commande a réussi. |
| 1 à 4 | Rien n'a été fait. Un élément est introuvable, la ligne de commande est fausse, ou un fichier ne peut être ni lu ni écrit. |
| 5 | L'application ou une autre commande occupait le dossier de données, et rien n'a changé. |
| 6 | Une tâche a tourné et a échoué pour au moins une boîte mail. Le résultat JSON est quand même écrit. |
| 129, 130, 143 | Un signal a arrêté la commande, et ses tâches ont été annulées proprement. |

[Quels codes de sortie renvoie-t-elle ?](/docs/command-line/overview#quels-codes-de-sortie-renvoie-t-elle)
détaille chaque cas.

## Comment la lancer avec cron ?

Lancez `crontab -e` et ajoutez une ligne. Celle-ci met la bibliothèque à jour chaque nuit à 2 h :

```sh
0 2 * * * /usr/bin/mbox-viewer --update --wait 6h --json --progress none > "$HOME/mbox-update.json" 2>> "$HOME/mbox-update.log"
```

cron lance les tâches avec un `PATH` réduit : écrivez donc le chemin complet de l'exécutable. Avec
l'AppImage, écrivez le chemin du fichier `.AppImage` à la place de `/usr/bin/mbox-viewer`. Avec
l'image Docker, la même tâche devient :

```sh
0 2 * * * /usr/bin/docker run --rm --init -v mbox-viewer-state:/state -v /home/alex/Mail:/data:ro ghcr.io/baptgb/mbox-viewer:{{version}} --update --wait 1h --json --progress none > "$HOME/mbox-update.json" 2>> "$HOME/mbox-update.log"
```

Dans le conteneur, `--wait` couvre le cas d'un autre conteneur qui utilise le même volume.
[Utiliser Mbox Viewer dans Docker](/docs/command-line/docker) explique le volume et les montages.

## Comment utiliser un timer systemd ?

Un timer utilisateur lance la tâche sous votre compte. Enregistrez ce service sous
`~/.config/systemd/user/mbox-viewer-update.service` :

```ini
[Unit]
Description=Update the Mbox Viewer mailboxes

[Service]
Type=oneshot
ExecStart=/usr/bin/mbox-viewer --update --wait 6h --json --progress none
```

Enregistrez le timer à côté, sous `~/.config/systemd/user/mbox-viewer-update.timer` :

```ini
[Unit]
Description=Update the Mbox Viewer mailboxes every day

[Timer]
OnCalendar=daily
Persistent=true

[Install]
WantedBy=timers.target
```

Activez ensuite le timer :

```sh
systemctl --user daemon-reload
systemctl --user enable --now mbox-viewer-update.timer
journalctl --user -u mbox-viewer-update
```

`Persistent=true` lance une tâche manquée au démarrage suivant de l'ordinateur. Le résultat JSON
et les erreurs vont dans le journal, que la dernière commande affiche. Un timer utilisateur ne
tourne que pendant votre session, sauf si `loginctl enable-linger` l'autorise à tourner sans
session.

## Comment planifier la tâche sur macOS ?

launchd lance la tâche avec l'exécutable de l'application. Enregistrez ce fichier sous
`~/Library/LaunchAgents/com.example.mbox-viewer-update.plist` et remplacez `alex` par votre nom
d'utilisateur :

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.example.mbox-viewer-update</string>
  <key>ProgramArguments</key>
  <array>
    <string>/Applications/Mbox Viewer.app/Contents/MacOS/mbox-viewer</string>
    <string>--update</string>
    <string>--wait</string>
    <string>6h</string>
    <string>--json</string>
    <string>--progress</string>
    <string>none</string>
  </array>
  <key>StandardOutPath</key>
  <string>/Users/alex/mbox-update.json</string>
  <key>StandardErrorPath</key>
  <string>/Users/alex/mbox-update.log</string>
  <key>StartCalendarInterval</key>
  <dict>
    <key>Hour</key>
    <integer>2</integer>
    <key>Minute</key>
    <integer>0</integer>
  </dict>
</dict>
</plist>
```

Chargez-le une fois :

```sh
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/com.example.mbox-viewer-update.plist
```

launchd lance la tâche à 2 h, ou au réveil suivant si le Mac était en veille. Le Planificateur de
tâches de Windows convient aussi, et
[Indexer des boîtes mail en ligne de commande](/docs/command-line/index-mailboxes#comment-planifier-une-mise-a-jour-nocturne)
montre le fichier de commandes et la commande `schtasks`.

## Comment vérifier une archive exportée dans GitHub Actions ?

Un workflow peut indexer un fichier mbox avec l'image Docker et échouer quand le fichier est abîmé
ou incomplet. Dans cet exemple, un job précédent nommé `export-archive` dépose le fichier dans
l'artefact `mail-archive`. La vérification attend 12 000 messages :

```yaml
jobs:
  # export-archive: the job that uploads the artifact mail-archive (not shown)
  check-archive:
    needs: export-archive
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/download-artifact@v4
        with:
          name: mail-archive
          path: mail

      - name: Index the archive
        run: |
          mkdir -p "$RUNNER_TEMP/state"
          docker run --rm --user "$(id -u):$(id -g)" \
            -v "$RUNNER_TEMP/state:/state" -v "$PWD/mail:/data:ro" \
            ghcr.io/baptgb/mbox-viewer:{{version}} \
            --index /data/archive.mbox --json --progress none > index.json
          jq -e '.results[0].action == "indexed"
            and .results[0].mailbox.status == "ready"
            and (.results[0].errors // 0) == 0' index.json

      - name: Count the messages
        run: |
          total="$(docker run --rm --user "$(id -u):$(id -g)" \
            -v "$RUNNER_TEMP/state:/state" -v "$PWD/mail:/data:ro" \
            ghcr.io/baptgb/mbox-viewer:{{version}} \
            --count /data/archive.mbox --json | jq .total)"
          test "$total" -eq 12000
```

- L'utilisateur du runner a l'identifiant 1001, et l'image tourne par défaut sous 1000. Chaque
  `docker run` du job passe donc `--user "$(id -u):$(id -g)"`.
- `/state` vient d'un dossier que le job crée avec `mkdir -p`. Un volume nommé appartiendrait à
  l'identifiant 1000, et l'utilisateur du runner ne pourrait pas l'ouvrir.
- Un dossier de sortie, comme celui d'un `--export`, doit aussi être créé dans l'espace de travail
  avant le premier lancement.
- `--index` s'arrête avec le code 6 quand le fichier ne peut pas être indexé, ce qui fait échouer
  l'étape aussitôt. `jq -e` la fait échouer quand des messages n'ont pas pu être lus.

## Comment extraire le courrier d'une personne ?

Une demande d'accès RGPD réclame tous les messages qu'une personne a envoyés ou reçus. `--extract`
les exporte directement depuis une archive, sans l'ajouter à la bibliothèque :

```sh
mkdir -p requests/alice
mbox-viewer --extract ~/Archives/takeout-001.zip \
  --query 'from:alice@example.com OR to:alice@example.com OR cc:alice@example.com' \
  --out requests/alice --format eml_zip
```

`--format` accepte `mbox`, la valeur par défaut, ou `eml_zip` pour un fichier `.eml` par message
dans un zip. Sur une boîte mail déjà indexée, `--export "All mail" --query ...` fait la même chose
sans copie privée. Une boucle traite une liste d'adresses, une par ligne dans `addresses.txt` :

```sh
while read -r address; do
  mkdir -p "requests/$address"
  mbox-viewer --extract ~/Archives/takeout-001.zip \
    --query "from:$address OR to:$address OR cc:$address" \
    --out "requests/$address" --format eml_zip --progress none
done < addresses.txt
```

Avec l'image Docker, créez d'abord `requests/`, montez-le avec `-v "$PWD/requests:/out"` et écrivez
`--out /out/alice`. L'utilisateur du conteneur doit pouvoir écrire dans ce dossier, comme
l'explique [Sous quel utilisateur tourne le conteneur ?](/docs/command-line/docker#sous-quel-utilisateur-tourne-le-conteneur)
Une requête qui ne trouve rien s'arrête avec le code 1 et n'écrit aucun fichier.

## Comment compter les messages qui dépassent une durée de conservation ?

`--count` donne le nombre de messages antérieurs à une date, et `--stats` montre leur répartition
par mois :

```sh
mbox-viewer --count "All mail" 'before:2019-01-01'
mbox-viewer --stats "All mail" 'before:2019-01-01' --group-by month --limit 100 --json
```

La date est un exemple de limite de conservation. Mbox Viewer ne supprime jamais de courrier d'un
fichier source : le nombre obtenu est un rapport pour la personne qui fait le ménage dans le
serveur de messagerie ou dans l'archive. Les mois sont comptés dans le fuseau horaire de
l'ordinateur.

## Comment traiter les résultats avec jq ?

La sortie JSON est stable : `jq` peut donc la transformer en entrée d'une autre commande ou en
fichier CSV.

Étiquetez les 50 messages les plus récents d'une recherche. `--add-tag` lit les identifiants sur
l'entrée standard avec `--ids -`, et le tag doit exister :

```sh
mbox-viewer --create-tag "All mail" review
mbox-viewer --search "All mail" 'from:bank has:attachment' --limit 50 --json \
  | jq -r '.items[].id' \
  | mbox-viewer --add-tag "All mail" review --ids -
```

Écrivez les expéditeurs de la dernière année dans un fichier CSV :

```sh
mbox-viewer --stats "All mail" 'newer_than:1y' --group-by sender --limit 100 --json \
  | jq -r '.buckets[] | [.key, .count] | @csv' > senders.csv
```

Listez les boîtes mail prêtes, un nom par ligne :

```sh
mbox-viewer --list-mailboxes --json | jq -r '.mailboxes[] | select(.status == "ready") | .name'
```

La [référence](/docs/command-line/reference) donne la forme du JSON de chaque commande.

## Quelles sont les limites ?

- `--update` relit depuis le début un fichier source modifié et reconstruit son index. Il n'ajoute
  pas les nouveaux messages à un index existant.
- Les commandes qui ont besoin que l'application soit fermée s'arrêtent avec le code 5 tant
  qu'elle est ouverte. `--wait` les fait attendre sa fermeture.
- Sous Windows, l'exécutable est un programme fenêtré. Un fichier de commandes planifié l'attend,
  mais un `cmd.exe` interactif a besoin de `start "" /wait`, et PowerShell de
  `Start-Process -Wait`.
- Mbox Viewer n'envoie aucune notification. Utilisez le mail de cron, le journal de systemd ou le
  code de sortie pour apprendre qu'une tâche a échoué.
