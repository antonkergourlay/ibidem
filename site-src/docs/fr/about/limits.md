---
title: Limites et problèmes connus
description: Cette page réunit les limites de taille de Mbox Viewer {{version}} et les problèmes connus sur macOS, sur Windows et avec les agents IA.
section: about
order: 2
updated: 2026-12-07
related:
  - sort-and-classify/dynamic-folders
  - sort-and-classify/export-messages
  - troubleshooting/indexing
  - troubleshooting/search-finds-nothing
  - troubleshooting/mcp
  - sort-and-classify/virtual-folders
  - search/ai-search
faq:
  - q: Existe-t-il une taille maximale pour un fichier mbox ?
    a: >-
      Non, le fichier n'a pas de taille maximale. L'application le lit en flux, et des exports
      Gmail Takeout de plusieurs gigaoctets s'indexent normalement. Les limites portent sur les
      messages pris un par un et sur certaines actions.
  - q: Existe-t-il une taille maximale pour un fichier zip ou .gz ?
    a: >-
      Non, aucune taille maximale fixe ne s'applique, et les archives zip64 de plus de 4 Go s'ouvrent
      aussi. La limite vient de l'espace libre du disque qui contient le dossier de données, qui doit
      accueillir le fichier mbox décompressé plus 5 %.
  - q: Que se passe-t-il quand le disque se remplit pendant une extraction ?
    a: >-
      L'extraction s'arrête, la copie partielle est supprimée et la boîte mail affiche une erreur
      dans la langue de l'application. L'archive elle-même n'est jamais modifiée. Quand l'archive
      sous-estime sa taille, l'extraction s'arrête avant qu'il reste moins de 1 Gio libre sur le
      disque.
  - q: Que devient un message de plus de 64 Mio ?
    a: >-
      Seuls ses 64 premiers Mio sont analysés et indexés, et son corps est coupé à 8 Mio avec la
      marque `[… content truncated …]`. Jusqu'à 256 Mio, toutes les pièces jointes du message
      sont listées. Au-delà, seules celles des 64 premiers Mio le sont.
  - q: Combien de boîtes mail peuvent être indexées en même temps ?
    a: >-
      Deux boîtes mail s'indexent en même temps. Les suivantes attendent avec l'état
      **En attente** et démarrent dans l'ordre où vous les avez ouvertes.
  - q: Combien de messages un dossier virtuel peut-il recevoir d'un coup ?
    a: >-
      **Enregistrer dans un dossier** ajoute jusqu'à 500 000 messages en une action, et un dossier
      dynamique contient au plus 500 000 messages. Un résultat plus grand est refusé avec le message « Trop de résultats (…) pour un dossier ». Resserrez
      la recherche, puis enregistrez-la de nouveau.
  - q: Quelle longueur peut avoir le nom d'un tag ou d'un dossier ?
    a: >-
      Un nom peut compter jusqu'à 60 caractères. Il doit être unique dans la boîte mail, sans
      tenir compte de la casse, et il ne peut pas contenir de guillemets.
  - q: Mbox Viewer fonctionne-t-il sous Linux ?
    a: >-
      Oui. Depuis la version 0.5.1, chaque version publiée propose une AppImage et un paquet
      `.deb` pour x86_64. Il n'existe pas de version ARM pour Linux, et les fichiers Linux ne sont
      pas signés.
  - q: Mbox Viewer peut-il envoyer des e-mails ou y répondre ?
    a: >-
      Non. Mbox Viewer ouvre, cherche et classe des fichiers mbox. Il n'envoie pas de courrier, ne
      se connecte à aucun serveur de messagerie et ne synchronise aucun compte.
  - q: Les tags sont-ils partagés entre deux boîtes mail ?
    a: >-
      Non. Chaque boîte mail a ses propres tags et ses propres dossiers virtuels. Un export de
      messages ne les emporte pas : sauvegardez le dossier `annotations` pour les conserver.
  - q: Quelles pièces jointes la recherche lit-elle ?
    a: >-
      La recherche lit le texte des pièces jointes PDF, Word, PowerPoint, Excel, OpenDocument, texte
      brut, CSV, Markdown, HTML, RTF et `.eml` de 20 Mio au plus. Elle indexe les 2 premiers Mio de texte
      de chacune et ne lit aucun texte dans les images.
  - q: Quelle place et quelle mémoire demande la recherche IA ?
    a: >-
      Le modèle facultatif occupe 149 Mo sur le disque et environ 200 Mo de mémoire quand il est
      chargé. Les données préparées occupent environ 28 Mo pour 100 000 messages, et l'application
      décharge le modèle après 5 minutes d'inactivité.
  - q: Pourquoi l'application n'est-elle pas signée ?
    a: >-
      Les versions publiées n'ont ni Developer ID d'Apple ni certificat Authenticode de Windows,
      et les fichiers Linux ne portent aucune signature GPG. macOS et Windows affichent donc un avertissement au premier lancement, et les pages
      d'installation expliquent comment autoriser l'application une fois.
---

Mbox Viewer {{version}} ouvre des fichiers mbox de toute taille, mais il borne les messages pris un par
un, certaines actions groupées et les réponses qu'il donne aux agents IA. Ces bornes gardent
l'application réactive et limitent la mémoire utilisée. Les tableaux ci-dessous donnent chaque
limite avec sa valeur tirée du code source. Les dernières sections listent les problèmes connus et
la façon de les contourner.

## Que fait Mbox Viewer, et qu'est-ce qui sort de son périmètre ?

L'application ouvre, cherche et classe les fichiers `.mbox` et `.mbx`. Elle copie aussi dans un
fichier mbox qui lui appartient les fichiers `.mbox.gz` et `.mbx.gz`, les archives `.zip` qui
contiennent des fichiers mbox, les fichiers `.eml` et `.emlx`, les dossiers qui en contiennent et
les dossiers Maildir. Les pages [Ouvrir votre premier fichier mbox](/docs/getting-started/open-your-first-mbox)
et [Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders)
l'expliquent. Elle fonctionne sur
macOS 10.15 Catalina ou plus récent, sur Windows 10 et 11 en version x64 et sur Linux x86_64 avec
WebKitGTK 4.1. L'interface existe en
anglais et en français. L'[image Docker](/docs/command-line/docker) n'a pas de fenêtre : la
lecture dans la fenêtre demande l'application de bureau.

Ces fonctions sont volontairement exclues :

- L'application n'envoie pas de courrier et ne permet ni de répondre ni de transférer.
- L'application ne se connecte à aucun serveur de messagerie, compte IMAP ou service en ligne.
- L'application ne modifie pas le fichier `.mbox`, qu'elle ouvre en lecture seule.
- L'application ne lit pas les fichiers `.pst`, `.ost`, `.olm` ou `.msg` d'Outlook.
- L'application n'ouvre pas les archives `.tgz` ou `.tar.gz`, qu'il faut décompresser avant.
- L'application ne lit pas les indicateurs des noms de fichiers Maildir, comme lu ou répondu.
- L'application ne met pas un index à jour par petites touches. Un fichier modifié est réindexé
  en entier.

## Quelles limites s'appliquent aux fichiers et aux messages ?

| Élément | Limite | Au-delà |
|---|---|---|
| Taille d'un fichier `.mbox` | Aucune limite fixe | Le fichier est lu en flux. |
| Fichiers de messages dans un dossier importé ou un Maildir | 500 000 | Le dossier est refusé et rien n'est importé. |
| Espace disque libre pour un import | Environ la taille de la source, et le double pendant une réindexation | L'import s'arrête sur une erreur de disque, et une réindexation garde la copie précédente. |
| Taille d'une archive `.zip` | Aucune limite fixe, zip64 compris | L'entrée est extraite en flux continu. |
| Espace disque libre pour extraire un fichier `.zip` ou `.gz` | La taille décompressée plus 5 % | L'import est refusé avant de commencer, avec l'espace nécessaire et l'espace disponible. |
| Taille décompressée enregistrée dans un fichier `.gz` | Exacte jusqu'à 4 Gio | Au-delà, l'application vérifie l'espace libre pendant l'écriture et s'arrête avant qu'il reste moins de 1 Gio libre. |
| Boîtes contenues dans des archives `.zip` | 500 par archive, et 500 boîtes par ouverture de plusieurs archives | L'ouverture est refusée et rien n'est extrait. |
| Parties d'un export Takeout scindé | À ouvrir ensemble, dans une même sélection | Une partie ouverte seule devient sa propre boîte mail et affiche un avertissement. |
| Boîtes mail indexées en même temps | 2 | Les autres attendent avec l'état **En attente**. |
| Partie analysée d'un message | 64 Mio | Seul le début est indexé et affiché. |
| Corps affiché dans le volet de lecture | 8 Mio | Le corps se termine par `[… content truncated …]`. |
| Pièces jointes d'un très gros message | 256 Mio | Jusqu'à 256 Mio, toutes les pièces jointes du message sont listées. Au-delà, seules celles des 64 premiers Mio le sont. |
| Corps HTML affiché automatiquement | 5 242 880 caractères | La version texte s'affiche avec un bouton **Afficher le HTML (peut être lent)**. |
| Images intégrées d'un message | 200 images de 2 Mio au plus, et 20 Mio en tout | Les images suivantes ne sont pas intégrées. |
| Messages d'une conversation dans le volet de lecture | 200 | Les messages suivants du fil ne sont pas listés. |
| Adresse e-mail copiée | 2 048 octets | Une adresse plus longue n'est pas copiée. |
| Pièce jointe lue pour son texte | 20 Mio | Le contenu d'un fichier PDF, Office ou OpenDocument n'est pas indexé, et le nom reste cherchable. Un fichier texte, CSV, Markdown, HTML ou RTF est lu sur ses 20 premiers Mio. |
| Texte indexé par pièce jointe | 2 Mio | La suite du texte est ignorée. |
| Texte de pièce jointe gardé pour les extraits | 64 Kio par message, pour toutes ses pièces jointes ensemble | Une correspondance plus loin trouve le message, et la ligne montre le début du corps au lieu d'un extrait. |

La source brute, affichée avec **Afficher la source**, et les pièces jointes enregistrées lisent
toujours le message entier dans le fichier.

## Quelles limites s'appliquent à la recherche, aux tags et aux dossiers ?

| Élément | Limite |
|---|---|
| Résultats chargés dans la liste | 50 par page, et la liste charge la suite pendant le défilement |
| Suggestions d'expéditeurs | 10 |
| Messages par export, depuis l'application, `--export` ou `export_messages` | 10 000, et 2 Gio au total |
| Recherches récentes mémorisées | 10 |
| Messages ajoutés par **Enregistrer dans un dossier** | 500 000 par action |
| Messages d'un dossier dynamique | 500 000. Au-delà, l'actualisation échoue et le dossier garde ses messages précédents. |
| Requête d'un dossier dynamique | 2 000 caractères |
| Noms de tags et de dossiers | 60 caractères au plus. Un nom est unique dans la boîte mail et ne contient pas de guillemets. Un nom comme `f_3a9c01`, qui a la forme de l'identifiant d'un tag ou d'un dossier, est refusé. |
| Couleurs de tag | 16 |
| Fichiers listés sous **Ouverts récemment** sur l'écran d'accueil | 8 |

La recherche ne ramène pas les mots à leur racine. Elle lit le texte des pièces jointes PDF,
Office, OpenDocument, RTF, texte, HTML et `.eml`, mais pas le texte des images ou des pages scannées,
comme l'explique la page [Chercher dans les pièces jointes](/docs/search/attachments-content). Un
mot de plus de 64 octets est coupé à ses 64 premiers octets dans l'index. Le surlignage d'une
recherche par préfixe comme `factur*` se limite aux correspondances les plus fréquentes, mais les
résultats eux-mêmes sont complets. La page
[La recherche ne trouve rien](/docs/troubleshooting/search-finds-nothing) explique l'effet de ces
règles sur une requête.

## Quelles limites s'appliquent à la recherche IA ?

La [recherche IA](/docs/search/ai-search) demande un modèle facultatif que vous
téléchargez une seule fois. Ces limites ne s'appliquent que s'il est installé.

| Élément | Limite |
|---|---|
| Téléchargement du modèle | Le modèle se télécharge une seule fois et pèse 149 Mo. Si la copie habituelle a disparu, le téléchargement du modèle d'origine pèse 531 Mo et demande votre accord. |
| Espace disque libre pour l'installation | La taille du téléchargement plus 5 % |
| Mémoire quand le modèle est chargé | Environ 200 Mo. L'application décharge le modèle après 5 minutes sans recherche IA ni préparation. |
| Données préparées | Environ 28 Mo pour 100 000 messages, rangés avec l'index de chaque boîte |
| Texte comparé par message | L'objet et les 2 000 premiers caractères du corps. Les lignes citées, la signature et le texte des pièces jointes sont laissés de côté. |
| Texte comparé par requête ou par message | 512 unités de texte, soit environ 3 500 caractères |
| Résultats trouvés par le sens | 1 000 par recherche au plus. Les messages trop éloignés de la requête sont écartés. |
| Boîtes préparées en même temps | 1, après les indexations en cours |

Le modèle ignore l'ordre des mots et la négation. Il peut aussi manquer une reformulation qui ne
partage aucune notion avec la requête. Les correspondances par mots-clés restent toujours dans les
résultats du bouton **Recherche IA**.

## Quelles limites s'appliquent aux agents IA ?

Le serveur MCP borne ses réponses pour garder petit le contexte de l'agent.

| Outil | Limite |
|---|---|
| `search_messages` | 20 résultats par page par défaut et 50 au plus. Le décalage s'arrête à 10 000 et la requête à 2 000 caractères. Les extraits font 200 caractères au plus. |
| `get_message` | Le texte est coupé à 20 000 caractères et signalé comme tronqué. |
| `get_thread` | L'outil donne 10 messages par défaut et 50 au plus. Chaque message est limité à 2 000 caractères et la réponse entière à 40 000. |
| `suggest_senders` | L'outil donne 10 adresses au plus. |
| `get_attachment_text` | L'outil renvoie 20 000 caractères par défaut et 200 000 au plus. |
| `get_statistics` | L'outil renvoie 20 groupes par défaut et 100 au plus. |
| `search_similar` | L'outil renvoie 50 messages au plus. |
| `search_all_mailboxes` | L'outil renvoie 20 résultats par page par défaut et 50 au plus. Il ne parcourt que les boîtes partagées. |
| `export_messages` | Un appel écrit 10 000 messages et 2 Gio au plus. Le fichier va seulement dans le dossier d'export. |
| `set_message_tags`, `add_to_folder`, `remove_from_folder` | Chaque appel traite 200 messages au plus. |
| Tous les outils | Une réponse compte 120 000 caractères au plus, ou 200 000 caractères de texte pour `get_attachment_text`, et ne contient jamais de HTML brut ni les octets d'une pièce jointe. |

Le serveur traite 2 appels en même temps. La [Référence des outils](/docs/mcp/tools) donne la
plage de chaque paramètre.

## Quels sont les problèmes connus ?

| Problème | Contournement |
|---|---|
| macOS dit que l'application « est endommagée » au premier lancement. | Lancez `xattr -cr "/Applications/Mbox Viewer.app"` dans le Terminal. |
| SmartScreen bloque l'installateur sur Windows. | Cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**. |
| L'AppImage Linux ne démarre pas, ou réclame `libfuse.so.2`. | Lancez `chmod +x` sur le fichier et installez la bibliothèque FUSE 2, comme le montre [Installer sur Linux](/docs/getting-started/install-linux). |
| Sous Linux, une AppImage tourne depuis un point de montage temporaire. | Gardez le fichier `.AppImage` à un emplacement fixe. Les agents IA lancent ce fichier. |
| Sur macOS, une application lancée depuis l'image disque ou depuis Téléchargements tourne depuis un chemin temporaire. | Déplacez-la dans Applications avant de configurer un agent IA. |
| Sur Windows, un chemin qui contient `"`, `%`, `$` ou un accent grave ne peut pas être écrit dans une ligne de commande. | Utilisez **Exporter l'extension Claude Desktop** ou **Copier pour Claude Desktop**, ou installez l'application dans un autre dossier. |
| Dans PowerShell, le script `claude.ps1` installé par npm pour Claude Code peut avaler le `--`. | Lancez la commande copiée depuis `cmd.exe`. |
| macOS demande au client IA, par exemple Claude, l'accès à `~/Documents`, `~/Desktop` ou `~/Downloads`. | Autorisez le client dans **Réglages Système › Confidentialité et sécurité › Fichiers et dossiers**. |
| Une boîte mail nouvellement partagée n'apparaît pas dans les ressources du client. | Redémarrez le client. Les outils voient la boîte mail tout de suite. |
| Claude Desktop redemande le jeton après une mise à jour de l'extension. | Cliquez sur **Copier le jeton** et collez le même jeton. |
| Des messages qui partagent un Message-ID partagent aussi leurs tags et leurs dossiers. | Aucun contournement n'existe, car c'est le Message-ID qui identifie le message. |
| Pendant la première indexation, on peut créer des tags et des dossiers, mais pas encore les appliquer. | Attendez la fin de l'indexation. |
| Un dossier dynamique dont la requête utilise `newer_than:` ou `older_than:` ne suit pas l'horloge. | Cliquez sur le bouton d'actualisation du dossier dans la barre latérale. |
| La recherche IA confond « le paiement est arrivé » et « le paiement n'est jamais arrivé ». | Cherchez un mot-clé que contient le message, ou désactivez **Recherche IA**. |
| Le téléchargement du modèle de recherche IA échoue derrière un proxy ou un pare-feu qui bloque `huggingface.co` ou `*.hf.co`. | Autorisez ces hôtes pour l'ordinateur, puis cliquez de nouveau sur **Installer**. Le téléchargement reprend là où il s'était arrêté. |
| Une version antérieure à 0.7.0 ne lit pas les tags et les dossiers d'une boîte mail qui a un dossier dynamique. Son serveur MCP les indique comme indisponibles, tout comme une extension Claude Desktop exportée par cette version. L'application de cette version renomme le fichier en `<id de la boîte>.json.bak-<date>` dans le dossier `annotations` et démarre sans tags ni dossiers. | Exportez de nouveau l'extension Claude Desktop après chaque mise à jour. Si vous revenez à une version antérieure puis refaites la mise à jour, quittez l'application et redonnez au fichier `.bak-` le plus récent le nom `<id de la boîte>.json`. |

## Où suivre les évolutions ?

Le journal des modifications du dépôt liste chaque version, et la
[page des versions](https://github.com/baptgb/mbox-viewer/releases) propose les installateurs. Si
une limite bloque votre travail, décrivez votre cas dans une discussion. La page
[Signaler un problème](/docs/troubleshooting/report-a-problem) indique où la publier.
