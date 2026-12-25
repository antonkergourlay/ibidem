---
title: Confidentialité
description: Mbox Viewer fonctionne hors ligne et garde votre courrier sur votre ordinateur. Voyez ce qu'il stocke, ce qu'il bloque et ce qu'un agent IA peut lire.
section: about
order: 1
updated: 2026-12-08
related:
  - mcp/permissions
  - reading/attachments
  - reading/reading-pane
  - getting-started/where-your-data-lives
  - search/ai-search
faq:
  - q: Mbox Viewer envoie-t-il mes e-mails quelque part ?
    a: >-
      Non. Votre courrier ne quitte jamais votre ordinateur, et l'application n'envoie ni
      télémétrie ni identifiant. Elle n'a pas de compte et ne se connecte au réseau que si vous
      cliquez sur quelque chose ou activez une option. Cette page liste chaque connexion que
      l'application peut ouvrir, et quand.
  - q: Mbox Viewer modifie-t-il mon fichier mbox ?
    a: >-
      Non. L'application ouvre le fichier en lecture seule. L'index, les tags et les dossiers
      virtuels sont rangés dans le dossier de données de l'application.
  - q: Pourquoi des images manquent-elles dans certains e-mails HTML ?
    a: >-
      Mbox Viewer bloque les images distantes par défaut, car un expéditeur peut s'en servir pour
      savoir que vous avez ouvert le message. Cliquez sur **Afficher les images** pour les charger
      dans le message affiché, ou sur **Toujours afficher les images** pour ne plus les bloquer.
  - q: Un e-mail peut-il exécuter du code dans Mbox Viewer ?
    a: >-
      Non. Les e-mails HTML sont nettoyés, puis affichés dans un cadre isolé où les scripts ne
      s'exécutent jamais. Un lien ne s'ouvre dans votre navigateur que si vous cliquez dessus.
  - q: Mbox Viewer peut-il ouvrir une pièce jointe dangereuse ?
    a: >-
      L'application refuse d'ouvrir directement les exécutables, les scripts, les installateurs et
      les images disque. Enregistrez-les d'abord si vous en avez besoin. Elle demande une
      confirmation avant d'ouvrir une archive, un document à macros ou un fichier HTML.
  - q: Que voit un agent IA de mon courrier ?
    a: >-
      Un agent ne voit rien tant que vous n'avez pas activé le serveur MCP et coché une boîte
      mail. Il lit ensuite les seules boîtes cochées, et ce qu'il lit part chez le fournisseur de
      son modèle comme tout fichier que vous lui confiez.
  - q: Les fichiers journaux contiennent-ils mes e-mails ?
    a: >-
      Non. Les journaux ne contiennent jamais le corps des messages ni les pièces jointes. Le
      journal d'audit MCP note l'outil, la boîte mail et un résumé des arguments, qui peut inclure
      la requête de recherche.
  - q: Comment effacer de l'application toute trace de mon courrier ?
    a: >-
      Retirez la boîte mail de la barre latérale pour supprimer son index, puis supprimez le
      dossier de données et le dossier des journaux de l'application. Votre fichier `.mbox` reste
      à sa place.
  - q: Que révèle le téléchargement du modèle de recherche IA ?
    a: >-
      Il révèle à Hugging Face l'adresse IP de votre ordinateur et le nom des deux fichiers du
      modèle. La requête ne porte ni cookie ni compte, et rien de votre courrier n'est envoyé.
  - q: Mon courrier est-il chiffré sur le disque ?
    a: >-
      Non. Mbox Viewer n'ajoute aucun chiffrement. L'index et les annotations sont aussi protégés
      que le reste de votre dossier utilisateur. Activez FileVault sur macOS ou BitLocker sur
      Windows pour chiffrer le disque.
---

Mbox Viewer garde votre courrier sur votre ordinateur. L'application n'a ni compte ni télémétrie.
Elle n'ouvre une connexion réseau que si vous cliquez sur quelque chose ou activez une option, et
le tableau de la section
[L'application se connecte-t-elle à Internet ?](#l-application-se-connecte-t-elle-a-internet)
les liste toutes. Elle lit
les fichiers `.mbox` en lecture seule et écrit son index, ses réglages, les tags et les dossiers
virtuels dans un dossier de données de votre compte utilisateur. Les images distantes sont
bloquées et les scripts contenus dans les e-mails ne s'exécutent jamais. Un agent IA ne peut lire
votre courrier qu'après que vous avez activé le serveur MCP et coché une boîte mail.

## Que stocke l'application, et où ?

| Élément | macOS | Windows |
|---|---|---|
| Liste des boîtes mail et index | `~/Library/Application Support/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\` |
| Tags et dossiers virtuels | `annotations/` dans le même dossier | `annotations\` dans le même dossier |
| Réglages et jeton MCP | `settings.json` dans le même dossier | `settings.json` dans le même dossier |
| Modèle de recherche IA, s'il est installé | `models/` dans le même dossier | `models\` dans le même dossier |
| Données préparées pour la recherche IA | `vectors.bin` dans le dossier d'index de chaque boîte | `vectors.bin` dans le dossier d'index de chaque boîte |
| Journaux et journal d'audit MCP | `~/Library/Logs/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` |
| Pièces jointes que vous ouvrez | `mbox-viewer-attachments/` dans le dossier temporaire du système | `%TEMP%\mbox-viewer-attachments\` |

L'index contient le texte de vos messages, car la recherche en a besoin. Le fichier `vectors.bin`
contient des nombres calculés à partir de l'objet et du corps de chaque message. Il reçoit donc la
même protection que l'index et disparaît avec lui. Traitez le dossier de
données avec le même soin que les fichiers `.mbox`. Sur macOS, `settings.json` n'est lisible et
modifiable que par votre compte. La page
[Où sont stockées vos données](/docs/getting-started/where-your-data-lives) décrit chaque fichier.

## L'application se connecte-t-elle à Internet ?

L'application n'ouvre aucune connexion tant que vous ne cliquez sur rien et n'activez aucune
option. Le tableau liste chaque connexion que Mbox Viewer peut établir, avec le moment où elle a
lieu, sa destination et ce qu'elle envoie.

| Connexion | Quand | Vers où | Ce qui est envoyé |
|---|---|---|---|
| Téléchargement du modèle de recherche IA | Quand vous cliquez sur le bouton qui installe le modèle, dans la fenêtre qui le propose ou dans l'onglet **Recherche IA** des Paramètres. Ce bouton s'appelle **Installer**, **Réessayer**, **Télécharger** ou **Télécharger de nouveau**. La commande `mbox-viewer --install-model` ou `--reinstall-model` fait de même. | `huggingface.co`, avec des redirections uniquement vers les serveurs de téléchargement de Hugging Face et de GitHub, listés sous le tableau | Comme pour tout téléchargement, Hugging Face voit le nom des fichiers et l'adresse IP de votre ordinateur. La requête ne porte ni cookie, ni compte, ni rien qui concerne votre courrier. |
| Vérification des mises à jour | Au démarrage, au plus une fois par jour, et seulement si **Me prévenir quand une nouvelle version sort** est coché dans l'onglet **Mises à jour** des Paramètres. Elle a lieu aussi à chaque clic sur **Vérifier maintenant** dans cet onglet. | `github.com`, avec des redirections uniquement vers les serveurs de téléchargement de Hugging Face et de GitHub, listés sous le tableau | Rien ne part sur vous ni sur votre courrier. L'application demande une adresse fixe, et la requête ne contient ni numéro de version ni identifiant. GitHub voit votre adresse IP. |
| Images distantes d'un e-mail | Quand vous cliquez sur **Afficher les images** dans un message, ou pour tous les messages une fois **Toujours afficher les images distantes** coché dans l'onglet **Général** des Paramètres (le bouton **Toujours afficher les images** le coche) | Les serveurs nommés dans l'e-mail | Les requêtes habituelles d'images partent. Un expéditeur peut ainsi savoir que vous avez ouvert le message, et c'est pourquoi l'application les bloque par défaut. |
| Un lien sur lequel vous cliquez | Quand vous cliquez sur un lien `http` ou `https` | Votre navigateur par défaut l'ouvre | Le navigateur traite la requête. L'application n'envoie rien. |
| Composant WebView2 | Sur Windows, quand l'installateur constate que l'ordinateur n'a pas ce composant | Microsoft | L'installateur le télécharge. L'application elle-même n'y prend aucune part. |

Le serveur MCP n'ouvre aucun port réseau et n'envoie rien sur Internet de lui-même. Ce qu'un agent
IA lit part chez le fournisseur de son modèle, comme l'explique la section
[Que peut lire un agent IA ?](#que-peut-lire-un-agent-ia).

Un lien `mailto:` copie l'adresse au lieu d'ouvrir un logiciel de messagerie. Les autres types de
liens sont ignorés.

Le téléchargement du modèle et la vérification des mises à jour passent uniquement par HTTPS et
suivent au plus 5 redirections. Chaque redirection doit mener à l'un des serveurs de téléchargement
de Hugging Face ou de GitHub, et l'application refuse toute autre adresse. Ces serveurs sont
`huggingface.co`, tout serveur dont le nom se termine par `.hf.co`, `github.com`,
`objects.githubusercontent.com` et `release-assets.githubusercontent.com`.

Le téléchargement du modèle récupère deux fichiers depuis `huggingface.co` en HTTPS. Ils pèsent
149 Mo au total. L'application vérifie chaque fichier avec une somme SHA-256 inscrite dans son
code. Hugging Face voit l'adresse IP de votre ordinateur et le nom des fichiers.
La requête ne porte ni cookie, ni compte, ni rien qui concerne votre courrier. Le modèle tourne
ensuite sur votre ordinateur. Le serveur MCP ne le télécharge jamais, et la ligne de commande ne le
télécharge que si vous lancez `--install-model` ou `--reinstall-model`.

La vérification des mises à jour est désactivée sur une nouvelle installation. Une fois activée,
l'application lit un petit fichier, `latest.json`, à l'adresse
`https://github.com/baptgb/mbox-viewer/releases/latest/download/latest.json`, environ 5 secondes
après son ouverture et au plus une fois toutes les 24 heures. La requête est un unique GET en
HTTPS qui porte le User-Agent `mbox-viewer-update-check`. Elle ne porte ni cookie, ni numéro de
version, ni identifiant. La ligne de commande, le serveur MCP et l'image Docker ne vérifient
jamais les mises à jour. L'application ne télécharge ni n'installe jamais une nouvelle version.
**Voir la release** ouvre la page de la version dans votre navigateur, et la page
[Journal des modifications et versions](/docs/about/changelog) explique comment l'installer.

Le projet lui-même est vérifié chaque jour pour repérer les dépendances qui ont des vulnérabilités
connues. La page [Vérification de sécurité](/docs/about/security) explique ce qui est vérifié et
où se trouve le rapport.

## Comment l'application vous protège-t-elle d'un e-mail malveillant ?

| Risque | Ce que fait Mbox Viewer |
|---|---|
| Pixels espions | Les images distantes sont bloquées par défaut, et le message indique combien l'ont été. |
| Scripts dans le HTML | Le HTML est nettoyé, puis affiché dans un cadre isolé où les scripts ne s'exécutent jamais. |
| Liens piégés | Un lien ne s'ouvre que sur un clic, et seuls les liens `http`, `https` et `mailto:` fonctionnent. |
| Pièces jointes dangereuses | Les exécutables, les scripts, les installateurs et les images disque ne peuvent pas être ouverts directement. |
| Pièces jointes à risque | Les archives, les documents à macros et les fichiers HTML ne s'ouvrent qu'après votre confirmation. |
| Fichiers ouverts | Une pièce jointe ouverte porte l'attribut de quarantaine de macOS ou la marque Mark-of-the-Web de Windows. |

La page [Pièces jointes](/docs/reading/attachments) explique comment ouvrir et enregistrer les
fichiers.

## Que peut lire un agent IA ?

Le serveur MCP est désactivé par défaut. Une fois activé, un agent de votre ordinateur ne peut
lire que les boîtes mail que vous cochez sous **Boîtes mail visibles par l'agent**. Il ne peut pas
modifier les tags ou les dossiers tant que **Autoriser les modifications des tags et des
dossiers** reste décoché. Il ne peut enregistrer des pièces jointes que dans le
**Dossier d'export des pièces jointes** que vous choisissez.

Le serveur ne répond qu'à un client local qui détient le jeton d'accès. Il n'ouvre aucun port
réseau et n'affiche aucune fenêtre. Ses réponses ne contiennent jamais de HTML brut ni les octets
d'une pièce jointe. Le texte extrait d'une pièce jointe ne parvient à l'agent que s'il appelle
`get_attachment_text`.

> Attention : ce que l'agent lit part chez le fournisseur de son modèle, comme tout fichier que
> vous confiez à l'agent. Ne partagez que les boîtes mail que vous acceptez de lui faire traiter,
> et lisez les conditions de confidentialité de votre client.

> Attention : un e-mail peut contenir un texte écrit pour manipuler l'agent, ce qu'on appelle
> une injection de prompt. Laissez les modifications interdites et le dossier d'export vide tant
> que vous n'en avez pas besoin, et relisez ce que l'agent propose.

Chaque appel de l'agent est noté dans le fichier `mcp-audit.jsonl` du dossier des journaux. Le journal
d'audit ne contient jamais le contenu des messages. La page
[Autorisations et modèle de sécurité](/docs/mcp/permissions) décrit chaque règle.

## Que contiennent les journaux ?

Les journaux ne contiennent jamais le corps des messages, les pièces jointes ou le jeton MCP. Ils
peuvent contenir les chemins de vos fichiers `.mbox` et les noms de vos boîtes mail. Le journal
d'audit note aussi un résumé des arguments de chaque appel de l'agent, qui peut inclure une
requête de recherche ou des identifiants de messages. Relisez un journal avant de le partager. La
page [Signaler un problème](/docs/troubleshooting/report-a-problem) liste ce qu'il faut retirer.

## Comment supprimer mes données ?

1. Dans la barre latérale, faites un clic droit sur chaque boîte mail et choisissez
   **Retirer de la liste**. Son index est supprimé, et ses tags et dossiers sont mis de côté dans
   `annotations/removed/`.
2. Quittez Mbox Viewer.
3. Supprimez le dossier de données et le dossier des journaux listés plus haut. Le dossier de
   données contient aussi le modèle de recherche IA, que le bouton **Supprimer le
   modèle…** des Paramètres efface à lui seul.
4. Supprimez l'application elle-même, ou désinstallez-la sur Windows depuis
   **Paramètres › Applications**.

Ces étapes ne touchent jamais à vos fichiers `.mbox`. Supprimez-les vous-même si vous n'en avez
plus besoin.
