---
title: Journal des modifications et versions
description: Trouvez le journal des modifications et les installateurs de Mbox Viewer, puis mettez l'application à jour sans perdre vos tags.
section: about
order: 4
updated: 2026-12-14
related:
  - getting-started/install-macos
  - getting-started/install-windows
  - getting-started/install-linux
  - getting-started/where-your-data-lives
  - about/limits
faq:
  - q: Où se trouve le journal des modifications de Mbox Viewer ?
    a: >-
      Il se trouve dans le fichier `CHANGELOG.md` à la racine du dépôt GitHub. Chaque version
      depuis la 0.2.0 y figure avec sa date, et ses changements sont rangés sous les titres New,
      Changes, Fixes et Good to know. Le fichier est rédigé en anglais.
  - q: Quelle est la dernière version de Mbox Viewer ?
    a: >-
      La dernière version est la {{version}}. Cette documentation la décrit, et le tableau de cette
      page donne la date et les principaux changements de chaque version.
  - q: Quelle version a ajouté l'annuaire des personnes ?
    a: >-
      La version 0.13.0 l'a ajouté. L'entrée **Personnes** de la barre latérale liste tous vos
      correspondants, et une fiche par personne recherche ses messages en un clic.
  - q: Quelle version a ajouté la recherche IA ?
    a: >-
      La version 0.9.0 l'a ajoutée. La recherche IA retrouve les messages sur un sujet même sans
      les mots exacts, en français et en anglais, avec un modèle facultatif de 149 Mo qui
      fonctionne hors connexion une fois téléchargé.
  - q: Quelle version a ajouté les Maildir, les zip Takeout et les fichiers .mbox.gz ?
    a: >-
      La version 0.8.0 a ajouté les trois. Un dossier Maildir s'ouvre avec ses sous-dossiers en
      libellés, un `.zip` Takeout s'ouvre sans décompression, parties d'un export scindé comprises,
      et un fichier `.mbox.gz` s'ouvre directement.
  - q: Quelle version a ajouté les dossiers dynamiques et l'export depuis l'application ?
    a: >-
      La version 0.7.0 a ajouté les deux. Un dossier dynamique tire ses messages d'une requête
      enregistrée, et un clic droit sur un dossier ou une sélection exporte ses messages en un
      fichier `.mbox` ou en un zip de fichiers `.eml`.
  - q: Mbox Viewer me prévient-il quand une mise à jour sort ?
    a: >-
      Oui, si vous l'activez. Cochez **Me prévenir quand une nouvelle version sort** dans l'onglet
      **Mises à jour** des Paramètres. L'application interroge alors GitHub à son démarrage, et elle
      le fait au plus une fois par jour. Elle affiche une fenêtre une seule fois par nouvelle
      version, et **Vérifier maintenant** dans le même onglet vérifie à tout moment.
  - q: Comment mettre Mbox Viewer à jour ?
    a: >-
      Téléchargez l'installateur de la nouvelle version sur la page des versions et installez-le
      par-dessus l'ancienne. Vos boîtes mail, vos tags, vos dossiers virtuels et vos réglages
      restent en place.
  - q: Mes tags et mes dossiers virtuels survivent-ils à une mise à jour ?
    a: >-
      Oui. Ils sont rangés dans le dossier `annotations`, à part de l'index, et chacun est rattaché
      au Message-ID du message. Une mise à jour ou une reconstruction de l'index ne les touche pas.
  - q: Pourquoi une boîte mail se réindexe-t-elle après une mise à jour ?
    a: >-
      La nouvelle version a changé le format de l'index. La barre latérale affiche alors
      **Index à reconstruire**, et l'application reconstruit l'index à partir du fichier `.mbox` à
      la première ouverture de la boîte mail. Le fichier lui-même ne change pas.
  - q: Faut-il réexporter l'extension Claude Desktop après une mise à jour ?
    a: >-
      Oui. Le paquet `.mcpb` contient une copie de l'exécutable de l'application. Exportez-le de
      nouveau depuis **Paramètres › Serveur MCP (agents IA)**, puis ouvrez le nouveau fichier. Si
      Claude Desktop redemande le jeton, cliquez sur **Copier le jeton** dans Mbox Viewer et
      collez-le.
  - q: Quelle version a ajouté la recherche dans les pièces jointes ?
    a: >-
      C'est la version 0.6.0. L'application indexe le texte des pièces jointes PDF, Office,
      OpenDocument, RTF, texte, HTML et `.eml`, et chaque boîte mail est donc réindexée une fois après la
      mise à jour.
  - q: Quelle version a ajouté Linux et la ligne de commande ?
    a: >-
      C'est la version 0.5.1. Chaque version publiée propose désormais une AppImage et un paquet
      `.deb` pour Linux x86_64, et l'exécutable liste les boîtes mail indexées et y cherche depuis un
      terminal.
  - q: Quelle version a ajouté la prise en charge des fichiers .eml et des dossiers ?
    a: >-
      C'est la version 0.5.0. Depuis cette version, Mbox Viewer importe un fichier `.eml` ou `.emlx`
      isolé, ou un dossier qui en contient, dans une copie mbox qu'il indexe comme n'importe quel
      fichier mbox.
  - q: Quelle version a ajouté le serveur MCP pour les agents IA ?
    a: >-
      C'est la version 0.4.0. Depuis, Claude Desktop, Claude Code, Cursor et les autres clients MCP
      peuvent chercher dans les boîtes mail que vous partagez. Le serveur comptait alors 13 outils,
      et il en compte 18 depuis la version 0.6.0.
  - q: Quelle version a ajouté l'interface en français ?
    a: >-
      C'est la version 0.3.0, qui a introduit le choix de la langue entre l'anglais et le
      français. Par défaut, l'application suit la langue du système.
---

Le journal des modifications de Mbox Viewer est le fichier
[CHANGELOG.md](https://github.com/baptgb/mbox-viewer/blob/main/CHANGELOG.md) du dépôt GitHub. Il
est rédigé en anglais. La [page des versions](https://github.com/baptgb/mbox-viewer/releases) propose
les installateurs de chaque version. Cette page résume les versions publiées et explique comment
suivre et installer les suivantes. La documentation décrit la version {{version}}.

## Où trouver le journal des modifications et les téléchargements ?

| Ressource | Adresse | Contenu |
|---|---|---|
| Journal des modifications | [CHANGELOG.md](https://github.com/baptgb/mbox-viewer/blob/main/CHANGELOG.md) | Il décrit chaque changement depuis la 0.2.0 sous les titres New, Changes, Fixes et Good to know. |
| Versions | [github.com/baptgb/mbox-viewer/releases](https://github.com/baptgb/mbox-viewer/releases) | Chaque version propose le `.dmg` pour macOS et le `-setup.exe` pour Windows. Depuis la 0.4.1, elle propose aussi un paquet `.mcpb` pour macOS et un autre pour Windows. Depuis la 0.5.1, elle ajoute l'`.AppImage` et le paquet `.deb` pour Linux, ainsi qu'un paquet `.mcpb` pour Linux. Depuis la 0.11.0, l'[image Docker](/docs/command-line/docker) est publiée sur le GitHub Container Registry à chaque version. |

## Qu'est-ce qui a changé dans chaque version ?

| Version | Date | Principaux changements |
|---|---|---|
| 0.13.1 | 14 décembre 2026 | Les bibliothèques qui lisent les messages, le texte des pièces jointes PDF et le HTML des messages passent à des versions plus récentes. Rien ne change dans l'utilisation de l'application. |
| 0.13.0 | 9 décembre 2026 | L'[annuaire des personnes](/docs/search/people-directory) liste tous vos correspondants, avec leur nombre de messages et les dates de leur premier et de leur dernier message. Une fiche par personne recherche ses messages en un clic. Le serveur MCP ajoute l'outil `list_people`, et la ligne de commande ajoute `--people`. |
| 0.12.1 | 9 décembre 2026 | L'application est construite avec des versions plus récentes de ses bibliothèques. Rien ne change dans l'utilisation de l'application. |
| 0.12.0 | 7 décembre 2026 | Une [vérification des mises à jour](/docs/settings/reference) facultative vous prévient quand une nouvelle version sort : désactivée par défaut, un petit fichier lu sur GitHub au démarrage, au plus une fois par jour, et un bouton **Vérifier maintenant**. La fenêtre des paramètres est plus large et compte quatre onglets. La [page Confidentialité](/docs/about/privacy) liste chaque connexion que l'application peut ouvrir. |
| 0.11.2 | 7 décembre 2026 | La barre d'outils de l'application affiche l'icône de l'application à côté de son nom. |
| 0.11.1 | 7 décembre 2026 | L'application a une nouvelle icône, et le site a un nouveau design avec un bouton de thème clair et sombre. Rouvrir un dossier ou une boîte Maildir juste après une recherche l'importe désormais toujours de nouveau. |
| 0.11.0 | 7 décembre 2026 | Une version sans fenêtre fait tourner la ligne de commande et le serveur MCP sur les serveurs qui n'ont pas de bureau. L'image Docker officielle `ghcr.io/baptgb/mbox-viewer` la contient pour amd64 et arm64 et garde ses données dans un volume `/state`. Deux nouvelles pages expliquent [l'image Docker](/docs/command-line/docker) et [les tâches planifiées](/docs/command-line/automation). |
| 0.10.0 | 6 décembre 2026 | La [ligne de commande](/docs/about/command-line) a 48 commandes et fait presque tout ce que fait la fenêtre. Elle indexe des fichiers et des archives, extrait d'une archive les messages qui correspondent à une recherche, étiquette et classe des messages, modifie les réglages et installe le modèle de recherche IA. Les commandes qui modifient la bibliothèque attendent la fermeture de l'application, ou s'arrêtent avec le code 5 tant qu'elle tourne. |
| 0.9.0 | 3 décembre 2026 | La [recherche IA](/docs/search/ai-search) retrouve les messages sur un sujet même quand ils ne contiennent pas les mots tapés, en français et en anglais. Elle utilise un modèle local facultatif de 149 Mo, que l'application propose dès que la première boîte mail est prête, télécharge une fois et fait tourner hors connexion. Le bouton **Recherche IA** de la barre de recherche fusionne les résultats par mots-clés et les messages trouvés par le sens, en gardant les correspondances exactes en tête. Les messages similaires, les outils MCP et la ligne de commande peuvent aussi utiliser le modèle. |
| 0.8.0 | 3 décembre 2026 | L'application ouvre les [dossiers Maildir](/docs/getting-started/open-eml-files-and-folders) et transforme chaque sous-dossier en libellé. Elle ouvre directement les archives `.zip` de Google Takeout et réunit les parties d'un export scindé ouvertes ensemble. Elle ouvre aussi les fichiers `.mbox.gz` et `.mbx.gz`. Elle vérifie l'espace disque libre avant d'extraire une archive. De nouveaux guides expliquent [comment exporter depuis chaque client de messagerie](/docs/getting-started/choose-your-export-path). |
| 0.7.0 | 3 décembre 2026 | Les [dossiers dynamiques](/docs/sort-and-classify/dynamic-folders) suivent une recherche enregistrée et s'actualisent après une réindexation ou une modification des tags ou des dossiers que nomme leur requête. Ils ne s'actualisent jamais à intervalles réguliers. Un clic droit sur un dossier ou une sélection [exporte les messages](/docs/sort-and-classify/export-messages) en un fichier `.mbox` ou en un zip de fichiers `.eml`. `export_messages` et `--export` acceptent un dossier, et les listes de dossiers du serveur MCP et de la ligne de commande donnent le type de chaque dossier. |
| 0.6.0 | 2 décembre 2026 | La recherche lit le texte des pièces jointes PDF, Office, OpenDocument, RTF, texte et HTML, et le nouvel opérateur `attachment:` cherche seulement dans ce texte. Un panneau Filtres compte les expéditeurs, les mois et les libellés, et le volet de lecture liste les messages similaires. Le serveur MCP gagne cinq outils, trois prompts et deux ressources, et la ligne de commande sait compter, comparer et exporter des messages. Les index existants sont reconstruits une fois. |
| 0.5.1 | 2 décembre 2026 | Linux rejoint macOS et Windows avec une AppImage et un paquet `.deb`. Une [ligne de commande](/docs/about/command-line) en lecture seule liste les boîtes mail indexées, y cherche et affiche messages, fils, libellés, tags et dossiers, en texte ou en JSON. |
| 0.5.0 | 2 décembre 2026 | L'application ouvre les fichiers `.eml`, les fichiers `.emlx` d'Apple Mail et les dossiers qui en contiennent. Elle les importe dans une copie mbox rangée dans son dossier de données, puis indexe cette copie. |
| 0.4.1 | 2 décembre 2026 | Les Paramètres exportent une extension Claude Desktop sous forme de paquet `.mcpb`. Chaque version publiée joint un paquet pour macOS et un pour Windows. |
| 0.4.0 | 2 décembre 2026 | Un serveur MCP local permet aux agents IA de chercher dans les boîtes mail que vous partagez. Il est désactivé par défaut et consigne chaque appel dans un journal d'audit. |
| 0.3.1 | 2 décembre 2026 | Un simple clic sur un libellé, un tag ou un dossier de la barre latérale n'affiche plus que cet élément. `⌘`+clic, `Ctrl`+clic et `Maj`+clic permettent d'en combiner plusieurs. |
| 0.3.0 | 2 décembre 2026 | L'interface existe en anglais et en français. Une fenêtre de paramètres regroupe la langue, le volet de lecture et les images distantes. |
| 0.2.0 | 1er décembre 2026 | Cette version ajoute les tags en 16 couleurs, les dossiers virtuels, les opérateurs `tag:` et `folder:` et la sélection multiple. L'index passe au format 4. |

Le journal des modifications détaille chaque ligne et liste aussi les corrections que ce tableau omet.

## Comment savoir qu'une nouvelle version est sortie ?

Mbox Viewer vous prévient si vous activez l'option. Ouvrez les **Paramètres**, choisissez l'onglet
**Mises à jour** et cochez **Me prévenir quand une nouvelle version sort**. L'option est désactivée
sur une nouvelle installation.

Une fois l'option activée, l'application vérifie environ 5 secondes après son ouverture, et elle
ne le fait qu'une fois par jour au plus. Si une version plus récente existe, une fenêtre
intitulée « Mbox Viewer X est disponible » propose **Plus tard** et **Voir la release**. Les deux
boutons ferment la fenêtre pour cette version, si bien que chaque nouvelle version n'est annoncée
qu'une fois. **Voir la release** ouvre la page de la version dans votre navigateur.

**Vérifier maintenant**, dans le même onglet, vérifie à tout moment, même quand l'option est
désactivée. La ligne à côté du bouton indique alors « À jour. » ou « La vérification a échoué.
Réessayez plus tard. », ou elle nomme la nouvelle version avec un lien **Voir la release**. L'onglet
affiche aussi la version que vous avez.

La vérification lit un petit fichier sur GitHub et n'envoie rien sur vous ni sur votre courrier.
La page [Confidentialité](/docs/about/privacy#l-application-se-connecte-t-elle-a-internet) liste
cette connexion avec les autres. L'application ne télécharge ni n'installe jamais une nouvelle
version d'elle-même. Vous l'installez comme le décrit la section suivante.

Pour être averti par GitHub à la place, ouvrez le
[dépôt GitHub](https://github.com/baptgb/mbox-viewer), cliquez sur **Watch**, choisissez **Custom**
et cochez **Releases**. GitHub vous avertit alors à chaque nouvelle version.

## Comment installer une nouvelle version ?

1. Téléchargez l'installateur de votre système sur la page des versions.
2. Sur macOS, ouvrez le `.dmg` et faites glisser Mbox Viewer dans Applications pour remplacer
   l'ancienne copie. Sur Windows, lancez le fichier `-setup.exe`. Sous Linux, installez le nouveau paquet `.deb`
   avec apt, ou remplacez le fichier AppImage et rendez-le exécutable.
3. Ouvrez l'application. Une boîte mail dont le format d'index a changé affiche
   **Index à reconstruire**, et l'application la réindexe dès que vous l'ouvrez.
4. Si vous utilisez l'extension Claude Desktop, exportez-la de nouveau depuis
   **Paramètres › Serveur MCP (agents IA)** et ouvrez le nouveau fichier `.mcpb`.

Les pages [Installer Mbox Viewer sur macOS](/docs/getting-started/install-macos),
[Installer Mbox Viewer sur Windows](/docs/getting-started/install-windows) et
[Installer Mbox Viewer sur Linux](/docs/getting-started/install-linux) détaillent le premier lancement
d'une version non signée.

## Que conserve une mise à jour ?

Une mise à jour remplace le programme et ne touche pas à vos données. Les deux dossiers de
l'application gardent les index, les tags, les dossiers virtuels, les réglages et les journaux.
Les tags et les dossiers sont rattachés au Message-ID de chaque message, si bien qu'ils survivent à
la reconstruction de l'index. La page [Où sont stockées vos données](/docs/getting-started/where-your-data-lives)
donne les chemins sur macOS, sur Windows et sous Linux.

Une extension Claude Desktop embarque sa propre copie du serveur : exportez-la de nouveau après
chaque mise à jour. Depuis la version 0.7.0, les tags et les dossiers d'une boîte mail qui a un
dossier dynamique utilisent un format que les versions antérieures ne lisent pas, et une extension
plus ancienne les indique comme indisponibles.
