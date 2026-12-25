---
title: Référence des paramètres
description: Cette page liste toutes les options de la fenêtre Paramètres avec leur valeur par défaut, les champs de settings.json et leur emplacement.
section: settings
order: 2
updated: 2026-12-07
related:
  - settings/language
  - mcp/overview
  - mcp/claude-desktop
  - search/ai-search
  - command-line/settings-and-ai-model
screenshots:
  - file: settings-mcp-fr.png
    alt: Section Serveur MCP (agents IA) des Paramètres avec Activer le serveur MCP coché, une boîte mail partagée et le bouton Exporter l'extension Claude Desktop
    caption: La section Serveur MCP (agents IA) regroupe les options qui fixent ce qu'un agent IA peut voir et faire.
faq:
  - q: Où se trouve settings.json sur macOS ?
    a: >-
      Le fichier se trouve dans `~/Library/Application Support/com.mboxviewer.viewer/settings.json`.
      Seul votre compte peut le lire et le modifier, parce qu'il contient le jeton d'accès MCP.
  - q: Où se trouve settings.json sur Windows ?
    a: >-
      Le fichier se trouve dans `%LOCALAPPDATA%\com.mboxviewer.viewer\settings.json`. Le même
      dossier contient la liste des boîtes mail, les index ainsi que les tags et les dossiers.
  - q: Que se passe-t-il si settings.json est corrompu ?
    a: >-
      Mbox Viewer démarre avec les réglages par défaut et écrit un avertissement dans son journal.
      Le serveur MCP reste alors éteint, et un fichier abîmé n'ouvre donc jamais l'accès à votre
      courrier.
  - q: Comment remettre tous les réglages à leur valeur par défaut ?
    a: >-
      Quittez Mbox Viewer, supprimez `settings.json`, puis rouvrez l'application. Le serveur MCP
      perd alors son jeton, et chaque client que vous aviez connecté devra recevoir le nouveau.
  - q: Le serveur MCP est-il activé par défaut ?
    a: >-
      Non. **Activer le serveur MCP** est décoché sur une nouvelle installation. Aucune boîte mail
      n'est partagée, les modifications des tags et des dossiers sont refusées et aucun dossier
      d'export n'est défini.
  - q: Désactiver le serveur MCP supprime-t-il le jeton ?
    a: >-
      Non. Décocher **Activer le serveur MCP** conserve le jeton, et vos clients fonctionnent de
      nouveau dès que vous recochez la case. Le jeton ne change que si vous cliquez sur
      **Régénérer le jeton…**.
  - q: Pourquoi l'application refuse-t-elle le dossier d'export que j'ai choisi ?
    a: >-
      Le dossier se trouve à un emplacement protégé. Mbox Viewer refuse la racine du disque, votre
      dossier personnel, les dossiers cachés qu'il contient, les dossiers de démarrage et les
      dossiers de l'application elle-même.
  - q: Les tags et les dossiers virtuels font-ils partie des réglages ?
    a: >-
      Non. Les tags et les dossiers virtuels sont stockés boîte par boîte dans le dossier
      `annotations`, qui se trouve à côté de `settings.json`. Réinitialiser les réglages ne les touche pas.
  - q: Mbox Viewer synchronise-t-il les réglages entre plusieurs ordinateurs ?
    a: >-
      Non. Mbox Viewer n'a pas de compte et garde ses réglages sur votre ordinateur uniquement.
      Pour retrouver vos réglages sur un autre ordinateur, copiez `settings.json` pendant que
      l'application est fermée sur les deux machines.
  - q: Comment empêcher l'application de proposer le modèle de recherche IA ?
    a: >-
      Décochez **Proposer l'installation au démarrage** dans l'onglet **Recherche IA**,
      ou cliquez sur **Jamais** dans la fenêtre du démarrage. Les deux règlent `model.prompt` sur
      `"never"` dans `settings.json`. La suppression du modèle fait de même.
  - q: La vérification des mises à jour est-elle active par défaut ?
    a: >-
      Non. **Me prévenir quand une nouvelle version sort** est décoché sur une nouvelle
      installation, donc l'application ne vérifie jamais d'elle-même. **Vérifier maintenant** dans
      l'onglet **Mises à jour** vérifie une fois, quand vous cliquez dessus.
  - q: Quels réglages s'appliquent sans redémarrage ?
    a: >-
      Tous s'appliquent aussitôt dans Mbox Viewer. Un client MCP prend en compte les changements de
      règles à sa requête suivante, mais il doit être redémarré après la première installation ou
      un changement de jeton.
  - q: Puis-je modifier les réglages en ligne de commande ?
    a: >-
      Oui. La commande `mbox-viewer --settings` les affiche pendant que l'application est ouverte.
      Elle n'affiche jamais le jeton MCP. La commande `--set-settings` change la langue, les options
      MCP et la proposition du modèle. Elle ne s'exécute que lorsque l'application est fermée, car
      l'application réécrit `settings.json` depuis sa mémoire.
---

Cette page décrit chaque option de la fenêtre **Paramètres** de Mbox Viewer avec son libellé
exact, sa valeur par défaut et son effet. La fenêtre compte quatre onglets.

| Onglet | Contenu |
|---|---|
| **Général** | Les sections **Langue** et **Lecture** |
| **Recherche IA** | La section **Modèle local**, qui installe le modèle de la recherche IA |
| **Serveur MCP** | La section **Serveur MCP (agents IA)** et les boutons qui connectent un client |
| **Mises à jour** | La vérification facultative des mises à jour et le bouton **Vérifier maintenant** |

Au cours d'une session, la fenêtre se rouvre sur le dernier onglet utilisé. L'application
enregistre chaque changement dès que vous le faites. La langue, la proposition du modèle de
recherche IA au démarrage, les options du serveur MCP et la vérification des mises à jour vont dans
un fichier nommé `settings.json`. Les options de lecture restent dans le stockage local de la
fenêtre.

## Comment ouvrir les Paramètres ?

Cliquez sur le bouton en forme d'engrenage de la barre du haut. Sur macOS, vous pouvez aussi
choisir **Mbox Viewer › Préférences…** ou appuyer sur `⌘,`. Sur Windows, la commande se trouve
dans **Fichier › Paramètres…** et le raccourci est `Ctrl+,`. Appuyez sur `Échap` pour refermer la
fenêtre.

## Options de langue

| Option | Par défaut | Effet |
|---|---|---|
| **Langue du système (…)** | Sélectionnée | L'application passe en français quand la langue du système commence par `fr`, et en anglais sinon. Les parenthèses indiquent la langue retenue. |
| **English** | Non sélectionnée | L'interface, les menus natifs et les boîtes de dialogue du système passent en anglais. |
| **Français** | Non sélectionnée | L'interface, les menus natifs et les boîtes de dialogue du système passent en français. |

Le changement s'applique tout de suite à toute l'application. La page
[Langue et préférences](/docs/settings/language) détaille ce que le réglage traduit et ce qu'il
laisse tel quel.

## Options de lecture

| Option | Par défaut | Effet |
|---|---|---|
| **Afficher le volet de lecture** | Cochée | La liste des messages et le volet de lecture s'affichent côte à côte. Quand la case est décochée, un message ouvert remplace la liste. |
| **Toujours afficher les images distantes** | Décochée | Les images venues d'Internet se chargent dans tous les e-mails HTML. Quand la case est décochée, l'application les bloque jusqu'à ce que vous cliquiez sur **Afficher les images**. |

Le bouton **Masquer le volet de lecture** ou **Afficher le volet de lecture** de la barre du haut
bascule la première option. Le bouton **Toujours afficher les images** du volet de lecture coche
la seconde.

## Options du modèle local

La section **Modèle local** de l'onglet **Recherche IA** installe et supprime le modèle facultatif
qui permet la
[recherche IA](/docs/search/ai-search). Le téléchargement fait 149 Mo, et
l'application ne le lance jamais d'elle-même.

| Élément | Par défaut | Effet |
|---|---|---|
| Ligne d'état | « Non installé. Le téléchargement fait 149 Mo. » | Elle indique l'état du modèle. Pendant un téléchargement, elle affiche par exemple « Téléchargement : 61 Mo sur 149 Mo. » avec une barre de progression. Une fois le modèle installé, elle donne la date de l'installation. |
| **Installer** | Sans objet | Le modèle se télécharge et s'installe en arrière-plan. **Annuler** arrête le téléchargement, et le clic suivant sur **Installer** le reprend. |
| **Télécharger de nouveau** | Sans objet | Les fichiers du modèle sont remplacés par une copie neuve, et les données préparées sont conservées. Le bouton remplace **Installer** quand les fichiers du modèle ne peuvent pas être lus. |
| **Supprimer le modèle…** | Sans objet | Le modèle et les données préparées de toutes les boîtes sont supprimés après confirmation. La recherche IA s'arrête jusqu'à la prochaine installation, et la fenêtre du démarrage ne propose plus le modèle. |
| Ligne de préparation | Sans objet | Elle indique combien de boîtes sont prêtes et où en est la boîte en cours de préparation. Elle peut par exemple afficher « Boîtes prêtes : 3 sur 4. » et « Inbox : 12 000 sur 50 000 messages. » |
| **Proposer l'installation au démarrage** | Cochée | La fenêtre qui propose le modèle s'affiche une fois par démarrage tant que le modèle n'est pas installé, dès qu'une boîte mail est ouverte. Le bouton **Plus tard** de cette fenêtre la masque pendant 7 jours. Le bouton **Recherche IA** de la barre de recherche ouvre la même fenêtre à tout moment. |

La section se termine par les crédits du modèle. Le modèle est potion-multilingual-128M de The
Minish Lab, publié sous licence MIT, et son vocabulaire vient de BAAI/bge-m3.

## Options du serveur MCP

La section **Serveur MCP (agents IA)** de l'onglet **Serveur MCP** pilote le serveur local qui
permet à des agents IA comme
Claude Desktop, Claude Code ou Cursor de chercher dans votre courrier.

<!-- screenshot: settings-mcp-fr.png -->

| Option | Par défaut | Effet |
|---|---|---|
| **Activer le serveur MCP** | Décochée | Le serveur démarre. La première fois, l'application crée un jeton d'accès aléatoire de 64 caractères hexadécimaux. |
| **Boîtes mail visibles par l'agent** | Aucune cochée | La liste reprend les boîtes mail ouvertes dans Mbox Viewer. L'agent ne peut chercher et lire que dans celles qui sont cochées. |
| **Autoriser les modifications des tags et des dossiers** | Décochée | L'agent peut créer des tags et des dossiers, étiqueter des messages et les ajouter à des dossiers virtuels ou les en retirer. |
| **Dossier d'export des pièces jointes** | Aucun | C'est le seul dossier où l'agent a le droit d'enregistrer des pièces jointes. **Choisir…** désigne un dossier et **Effacer** le retire. |
| **Jeton d'accès** | Créé à la première activation | La section affiche les 4 premiers caractères du jeton. **Régénérer le jeton…** le remplace après une confirmation. |
| **Afficher le journal d'audit** | Sans objet | Le bouton montre le fichier `mcp-audit.jsonl` dans le Finder ou l'Explorateur de fichiers. |

> Attention : Un e-mail peut contenir des instructions destinées à l'agent, ce qu'on appelle une
> injection de prompt. Quand **Autoriser les modifications des tags et des dossiers** est coché,
> un tel message pourrait amener l'agent à étiqueter ou à classer vos messages. N'activez
> l'option que si vous en avez besoin, et vérifiez ce que fait l'agent.

> Attention : L'agent peut écrire dans le dossier d'export toute pièce jointe qu'il lit, y compris
> celle qu'un e-mail malveillant lui demande. Évitez un dossier qui ouvre, exécute ou synchronise
> automatiquement les fichiers.

Les changements de règles s'appliquent à la prochaine requête de l'agent. La première
installation et un nouveau jeton demandent de redémarrer le client. Une boîte mail nouvellement
partagée est tout de suite accessible aux outils, mais la liste des ressources du client ne se met
à jour qu'après un redémarrage.

## Boutons de Connecter un client

La partie **Connecter un client** de la section MCP réunit les boutons qui transmettent la
configuration à un client. Ils restent grisés tant que le serveur est éteint.

| Bouton | Ce qu'il fait |
|---|---|
| **Exporter l'extension Claude Desktop** | Le bouton enregistre un fichier `.mcpb`, nommé par défaut `Mbox Viewer.mcpb` et placé dans votre dossier Téléchargements. Double-cliquez dessus pour l'installer dans Claude Desktop. |
| **Copier le jeton** | Le jeton d'accès complet part dans le presse-papiers. Collez-le quand Claude Desktop le demande. |
| **Copier pour Claude Desktop** | Le bouton copie un document JSON avec une entrée `mcpServers` destinée à `claude_desktop_config.json`. Cursor accepte le même JSON dans `~/.cursor/mcp.json`. |
| **Copier pour Claude Code** | Le bouton copie une commande `claude mcp add --scope user mbox-viewer` à lancer dans un terminal. |
| **Copier pour les autres clients** | Le bouton copie une ligne de commande générique qui démarre le serveur avec le jeton dans une variable d'environnement. |

Les trois derniers boutons se trouvent sous **Autres façons de se connecter**. Chaque texte copié
contient le chemin absolu de l'application et votre jeton. Si vous déplacez l'application,
copiez-le de nouveau. La page [Configurer Claude Desktop](/docs/mcp/claude-desktop) détaille pas à
pas l'extension et la méthode manuelle.

> Remarque : Sur macOS, le bouton d'export reste grisé tant que l'application tourne depuis une
> image disque ou un téléchargement en quarantaine. Déplacez Mbox Viewer dans le dossier
> Applications et ouvrez-le depuis cet endroit.

## Options de mise à jour

L'onglet **Mises à jour** vous prévient quand une nouvelle version de Mbox Viewer sort. Il ne
télécharge et n'installe jamais rien. La page
[Journal des modifications et versions](/docs/about/changelog#comment-installer-une-nouvelle-version)
explique comment installer une nouvelle version, et vos boîtes mail, vos tags et vos dossiers
restent en place.

| Élément | Par défaut | Effet |
|---|---|---|
| **Me prévenir quand une nouvelle version sort** | Décochée | Une fois la case cochée, l'application lit un petit fichier sur GitHub environ 5 secondes après son ouverture. Elle saute cette vérification quand la précédente date de moins de 24 heures. Une fenêtre annonce ensuite chaque nouvelle version que vous n'avez pas écartée. |
| Ligne de version | Sans objet | Elle indique la version en cours d'exécution. Elle affiche par exemple « Vous avez la version {{version}}. » |
| **Vérifier maintenant** | Sans objet | Le bouton vérifie aussitôt, que la case soit cochée ou non. Il affiche « Vérification… » pendant la requête. |
| Ligne d'état | Vide | Elle donne le résultat de la dernière vérification depuis l'ouverture de l'application. Elle affiche « À jour. » ou « La vérification a échoué. Réessayez plus tard. ». Quand une version plus récente existe, elle affiche « La version X est disponible : » avec le numéro de cette version, suivi d'un lien **Voir la release** qui ouvre la page de la version dans votre navigateur. |

La requête n'envoie rien sur vous ni sur votre courrier. Comme pour toute page web, GitHub voit
l'adresse IP de votre ordinateur. La page
[Confidentialité](/docs/about/privacy#l-application-se-connecte-t-elle-a-internet) liste cette
connexion avec les autres.

Quand la vérification du démarrage trouve une version plus récente, une fenêtre intitulée
« Mbox Viewer X est disponible » rappelle la version que vous avez. Elle attend qu'aucune autre
fenêtre ne soit ouverte.

| Bouton | Effet |
|---|---|
| **Plus tard** | Le bouton ferme la fenêtre. L'application n'annonce plus cette version. `Échap` fait de même. |
| **Voir la release** | Le bouton ouvre la page de la version dans votre navigateur et ferme la fenêtre. L'application n'annonce plus cette version. |

Une version ultérieure est annoncée une fois de la même manière. L'onglet Mises à jour affiche
toujours une version écartée quand vous cliquez sur **Vérifier maintenant**.

## Où sont enregistrés les paramètres ?

Mbox Viewer range ses données dans deux dossiers par système. Il ne modifie jamais vos fichiers
`.mbox`.

| Contenu | macOS | Windows |
|---|---|---|
| `settings.json` (langue, proposition du modèle de recherche IA, serveur MCP et vérification des mises à jour) | `~/Library/Application Support/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\` |
| Liste des boîtes mail et index | Même dossier | Même dossier |
| Tags et dossiers virtuels | Même dossier, sous-dossier `annotations/` | Même dossier, sous-dossier `annotations\` |
| Modèle de recherche IA, s'il est installé | Même dossier, sous-dossier `models/` | Même dossier, sous-dossier `models\` |
| Journaux | `~/Library/Logs/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` |
| Journal d'audit MCP | Fichier `mcp-audit.jsonl` du dossier des journaux | Fichier `mcp-audit.jsonl` du dossier des journaux |

Sur macOS, l'application écrit `settings.json` avec des droits qui réservent la lecture à votre
compte, parce que le fichier contient le jeton d'accès. Chaque écriture passe par un fichier
temporaire, et un plantage ne laisse donc jamais un fichier à moitié écrit.

## Que contient settings.json ?

Le fichier contient la langue, la proposition du modèle de recherche IA au démarrage, les règles
du serveur MCP et la vérification des mises à jour. Un fichier absent équivaut aux
réglages par défaut. Un fichier corrompu donne aussi les réglages par défaut, et l'application
écrit alors un avertissement dans son journal.

| Champ | Valeurs | Par défaut |
|---|---|---|
| `language` | `"system"`, `"en"` ou `"fr"` | `"system"` |
| `mcp.enabled` | `true` ou `false` | `false` |
| `mcp.token` | 64 caractères hexadécimaux en minuscules, ou `null` | `null` jusqu'à la première activation du serveur |
| `mcp.allowed_mailboxes` | Liste d'identifiants de boîtes mail | Liste vide |
| `mcp.allow_writes` | `true` ou `false` | `false` |
| `mcp.export_dir` | Chemin absolu d'un dossier, ou `null` | `null` |
| `model.prompt` | `"ask"` ou `"never"` | `"ask"` |
| `model.snoozed_until` | Heure Unix en secondes jusqu'à laquelle la fenêtre du démarrage reste masquée, ou `null` | `null` |
| `model.status` | `"not_installed"`, `"installing"`, `"installed"` ou `"failed"` | `"not_installed"` |
| `model.installed_at` | Heure Unix en secondes de l'installation, ou `null` | `null` |
| `updates.check` | `true` ou `false`. C'est la case **Me prévenir quand une nouvelle version sort**. | `false` |
| `updates.skipped` | La version de la dernière fenêtre de mise à jour que vous avez fermée, ou `null` | `null` |
| `updates.last_checked` | Heure Unix en secondes de la dernière vérification, ou `null` | `null` |

Voici un fichier avec le serveur activé et une boîte mail partagée.

```json
{
  "language": "fr",
  "mcp": {
    "enabled": true,
    "token": "<64 hexadecimal characters>",
    "allowed_mailboxes": ["<mailbox id>"],
    "allow_writes": false,
    "export_dir": null
  },
  "model": {
    "status": "not_installed",
    "prompt": "ask",
    "installed_at": null,
    "snoozed_until": null
  },
  "updates": {
    "check": false,
    "skipped": null,
    "last_checked": null
  }
}
```

L'application gère elle-même l'objet `model`. Elle modifie `model.prompt` et
`model.snoozed_until` à travers les boutons de la fenêtre du démarrage et la case de la section
**Modèle local**, et elle conserve ses propres `model.status` et `model.installed_at` quand un
réglage change. De même, l'application écrit `updates.last_checked` après chaque vérification,
réussie ou non, et le conserve quand un réglage change. `updates.skipped` change quand vous fermez
la fenêtre de mise à jour.

> Attention : Un jeton qui ne compte pas exactement 64 caractères hexadécimaux en minuscules
> éteint le serveur. Ne modifiez le fichier que lorsque Mbox Viewer est fermé, et passez plutôt
> par la fenêtre Paramètres quand c'est possible.

## Quels dossiers peuvent servir de dossier d'export ?

Le dossier d'export doit exister et être désigné par son chemin absolu. Mbox Viewer refuse les
emplacements ci-dessous et affiche « Le dossier d'export doit être un dossier existant, autre que
la racine du disque, votre dossier personnel ou les dossiers de données de l'app. »

- La racine d'un disque est refusée.
- Votre dossier personnel lui-même est refusé. Tout dossier situé sous un dossier caché de votre
  dossier personnel, comme `~/.ssh`, l'est aussi.
- Les dossiers de démarrage sont refusés. Sur macOS, l'application refuse
  `~/Library/LaunchAgents`, `~/Library/LaunchDaemons`, `~/Library/StartupItems` et leurs
  équivalents sous `/Library`. Sur Windows, elle refuse le dossier Démarrage de l'utilisateur et
  celui de tous les utilisateurs.
- Le dossier de données et le dossier des journaux de Mbox Viewer sont refusés, de même que tout
  dossier qu'ils contiennent.

Un sous-dossier de Documents créé exprès pour cet usage convient très bien.

## Que retient encore l'application ?

Quelques commodités sont mémorisées en dehors des Paramètres, dans le stockage local de la
fenêtre de l'application.

| Élément | Ce qui est conservé |
|---|---|
| Ordre de tri | L'application garde le dernier choix entre **Plus récents**, **Plus anciens** et **Pertinence**. Le tri par défaut est **Plus récents**. |
| Dernière boîte mail | La boîte mail sélectionnée à la fermeture se rouvre au démarrage suivant. |
| Recherches récentes | L'application garde les 10 dernières recherches et les liste sous **Recherches récentes** dans la zone de recherche. |
| Fichiers récents | L'écran d'accueil liste les 8 derniers fichiers mbox ouverts sous **Ouverts récemment**. |
| Bouton **Recherche IA** | L'application garde l'état du bouton **Recherche IA** de la barre de recherche. Il est désactivé par défaut. |

## Comment réinitialiser les paramètres ?

1. Quittez Mbox Viewer.
2. Supprimez `settings.json` du dossier de données indiqué plus haut.
3. Rouvrez Mbox Viewer. La langue revient à **Langue du système** et le serveur MCP est éteint.
   Le modèle de recherche IA reste installé.

Supprimer le fichier supprime aussi le jeton d'accès MCP. Quand vous réactivez le serveur,
l'application crée un nouveau jeton, et chaque client connecté en aura besoin. Vos boîtes mail,
vos index, vos tags et vos dossiers virtuels restent à leur place.
