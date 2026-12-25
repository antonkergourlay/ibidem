---
title: Ouvrir des fichiers .eml, des dossiers et des Maildir
description: Ouvrez un fichier .eml ou .emlx, tout un dossier ou un dossier Maildir. Mbox Viewer importe les messages dans une copie mbox et l'indexe.
section: getting-started
order: 7
updated: 2026-12-03
published: 2026-12-02
related:
  - getting-started/choose-your-export-path
  - getting-started/open-your-first-mbox
  - getting-started/export-from-apple-mail
  - getting-started/export-from-thunderbird
  - getting-started/where-your-data-lives
  - troubleshooting/indexing
faq:
  - q: Quels fichiers Mbox Viewer peut-il ouvrir ?
    a: >-
      Mbox Viewer ouvre les fichiers `.mbox` et `.mbx`, les fichiers `.mbox.gz` et `.mbx.gz`, les
      archives `.zip` qui contiennent des fichiers mbox, les fichiers `.eml` et `.emlx` isolés, les
      dossiers qui contiennent des fichiers `.eml` ou `.emlx` et les dossiers Maildir. Toute source
      autre qu'un fichier mbox simple est d'abord copiée dans un fichier mbox, puis indexée comme
      n'importe quel fichier mbox.
  - q: Mbox Viewer modifie-t-il mes fichiers .eml ?
    a: >-
      Non. L'application se contente de lire les fichiers `.eml` et `.emlx` et les dossiers qui les
      contiennent. Elle écrit la copie importée dans le dossier `imports` de son dossier de données.
  - q: Pourquoi un dossier importé occupe-t-il de la place dans le dossier de données ?
    a: >-
      L'import est une copie complète des messages au format mbox. L'application l'enregistre sous
      `imports/<identifiant de la boîte>.mbox`. Elle occupe à peu près la taille des fichiers de
      messages, et l'index de recherche s'y ajoute. Une réindexation écrit la nouvelle copie à côté
      de l'ancienne : il faut donc environ deux fois la taille de la source jusqu'à la fin.
  - q: Quels fichiers d'un dossier sont importés ?
    a: >-
      Tous les fichiers dont le nom se termine par `.eml` ou `.emlx` sont importés, dans le dossier
      comme dans tous ses sous-dossiers. Les fichiers et les dossiers cachés sont ignorés, tout comme
      les fichiers d'une autre extension. Les messages sont ajoutés dans l'ordre alphabétique de
      leurs chemins.
  - q: Pourquoi mon dossier est-il refusé ?
    a: >-
      Le dossier ne contient aucun fichier `.eml` ou `.emlx`, ou il en contient plus de 500 000. Dans
      les deux cas, rien n'est importé et l'application affiche une erreur qui en donne la raison.
  - q: Que se passe-t-il si j'ajoute des messages au dossier plus tard ?
    a: >-
      La boîte mail affiche **Fichier modifié** dès que l'application a vérifié le dossier de
      nouveau. Mbox Viewer le sait parce qu'il surveille le nombre de fichiers de messages du
      dossier, leur taille totale et leur date de modification la plus récente.
      Choisissez **Réindexer** pour importer de nouveau le dossier et chercher dans les nouveaux
      messages.
  - q: Les liens symboliques sont-ils suivis pendant l'import ?
    a: >-
      Pas quand ils mènent hors du dossier. Un lien symbolique qui pointe à l'extérieur du dossier
      ouvert n'est pas suivi : l'import ne lit donc jamais de fichiers situés ailleurs sur le disque.
  - q: Mes tags survivent-ils à un nouvel import ?
    a: >-
      Oui. Comme pour un fichier mbox, les tags et les dossiers virtuels sont rattachés au
      Message-ID de chaque message. Un message garde ses tags quand le dossier est importé de
      nouveau.
  - q: Quelle date reçoit un message sans en-tête Date ?
    a: >-
      Il reçoit la date de modification de son fichier. L'import inscrit cette date dans la ligne
      d'enveloppe du message, et l'index s'en sert pour le tri et pour `before:` et `after:`.
  - q: Un agent IA peut-il chercher dans un dossier importé ?
    a: >-
      Oui. Une source importée est une boîte mail ordinaire : vous pouvez la partager avec le serveur
      MCP comme les autres. L'agent la voit sous le nom affiché dans la barre latérale.
  - q: Comment Mbox Viewer reconnaît-il un dossier Maildir ?
    a: >-
      Un dossier qui a un sous-dossier `cur` ou `new` à sa racine est un Maildir. Chaque fichier de
      `cur` et de `new` est importé comme un message, et le sous-dossier `tmp` est ignoré.
  - q: Les sous-dossiers d'un Maildir deviennent-ils des libellés ?
    a: >-
      Oui. Un message de `.Sent` reçoit le libellé Sent, un message de `.Archive.2020` reçoit
      Archive/2020, et les messages placés à la racine du Maildir reçoivent Inbox. Cherchez-les avec
      `label:` ou cliquez sur le libellé dans la barre latérale.
  - q: Les indicateurs Maildir comme lu ou répondu sont-ils conservés ?
    a: >-
      Non. Mbox Viewer ignore les indicateurs écrits après `:2,` dans les noms de fichiers. Un message
      marqué comme supprimé dans son nom de fichier est importé comme les autres.
  - q: Retirer de la liste supprime-t-il mes fichiers .eml ?
    a: >-
      Non. **Retirer de la liste** supprime l'index et la copie importée dans `imports`. Les fichiers
      `.eml` et `.emlx` et leur dossier restent à leur place.
---

En plus des fichiers `.mbox`, Mbox Viewer ouvre les fichiers `.eml`, les fichiers `.emlx` d'Apple
Mail, des dossiers entiers qui en contiennent et les dossiers Maildir. Il importe les messages dans un fichier mbox qui
lui appartient, puis indexe cette copie comme n'importe quel fichier mbox. La recherche, les tags,
les dossiers virtuels et le serveur MCP fonctionnent ensuite sur la boîte importée exactement comme
sur un fichier mbox. Les dossiers Maildir, les archives `.zip` et les fichiers `.mbox.gz` demandent
Mbox Viewer 0.8.0 ou une version ultérieure, et cette page décrit la version {{version}}.

## Quelles sources puis-je ouvrir ?

| Source | Ce que lit Mbox Viewer | Nom de la boîte mail |
|---|---|---|
| Un fichier `.eml` | Un message au format standard des e-mails, sans enveloppe mbox | Le nom du fichier sans son extension |
| Un fichier `.emlx` | Un message enregistré par Apple Mail. L'application lit le nombre d'octets de la première ligne et le message qui suit. Elle ignore la liste de propriétés placée à la fin. | Le nom du fichier sans son extension |
| Plusieurs fichiers `.eml` à la fois | Tous les fichiers sélectionnés, dans une seule boîte mail | Le nom du dossier qui les contient |
| Un dossier | Tous les fichiers `.eml` et `.emlx` du dossier et de ses sous-dossiers | Le nom du dossier |
| Un dossier Maildir | Chaque fichier de ses sous-dossiers `cur` et `new`, et de ceux de ses sous-dossiers Maildir | Le nom du dossier |

La plupart des logiciels de messagerie enregistrent un message en fichier `.eml` quand vous le
glissez sur le bureau ou que vous choisissez **Enregistrer sous**. Apple Mail conserve chaque
message de son propre stockage dans un fichier `.emlx`.

## Comment ouvrir un fichier .eml ou un dossier ?

| Que voulez-vous ouvrir ? | Comment faire |
|---|---|
| Un fichier `.eml` ou `.emlx` | Cliquez sur **Ouvrir** et sélectionnez le fichier, ou déposez-le sur la fenêtre |
| Plusieurs fichiers `.eml` | Sélectionnez-les ensemble dans la fenêtre d'ouverture, ou déposez-les ensemble sur la fenêtre |
| Un dossier | Cliquez sur **Ouvrir un dossier de fichiers .eml** sur l'écran d'accueil ou dans le menu de la flèche à côté de **Ouvrir**, choisissez **Fichier › Ouvrir un dossier…** (`⌘⇧O` sur macOS, `Ctrl+Maj+O` sur Windows) ou déposez le dossier sur la fenêtre |

Mbox Viewer commence par importer les messages. L'import les écrit dans un fichier mbox du dossier
de données de l'application, puis l'indexation démarre comme l'explique la page
[Ouvrir votre premier fichier mbox](/docs/getting-started/open-your-first-mbox). La barre de
progression et l'état **Indexation… N %** fonctionnent de la même façon.

Plusieurs fichiers `.eml` sélectionnés ou déposés d'un coup donnent une seule boîte mail. Elle porte le nom du dossier qui les contient. Si les fichiers viennent de dossiers
différents, c'est le dossier le plus profond qui les contient tous.

## Quels fichiers l'import d'un dossier prend-il en compte ?

Mbox Viewer parcourt le dossier et tous ses sous-dossiers :

- Il importe chaque fichier dont le nom se termine par `.eml` ou `.emlx`.
- Il ignore les fichiers cachés, comme `.DS_Store`, et tous les fichiers d'une autre extension.
- Il ignore les dossiers cachés. Sur un Mac, cela comprend `~/Library` : ouvrir votre dossier
  personnel n'importe donc pas les messages qu'Apple Mail y range.
- Il compte comme une erreur un sous-dossier qu'il ne peut pas lire. La boîte mail affiche alors son
  nombre d'erreurs.
- Il ajoute les messages dans l'ordre alphabétique de leurs chemins.
- Il ne suit pas un lien symbolique qui mène hors du dossier.
- Il lit les fichiers un par un : un gros dossier ne remplit donc pas la mémoire.

Un dossier sans aucun fichier `.eml` ou `.emlx` est refusé avec une erreur. Il en va de même pour
un dossier qui en contient plus de 500 000. Répartissez un dossier plus gros dans plusieurs
dossiers et ouvrez-les un par un.

## Comment ouvrir un dossier Maildir ?

Le format Maildir range chaque message dans son propre fichier. Un dossier Maildir contient un
sous-dossier `cur` pour les messages déjà vus par un client de messagerie, un sous-dossier `new`
pour les nouveaux messages et un sous-dossier `tmp` pour les livraisons en cours. Des serveurs de
messagerie comme Dovecot et Courier, des outils de synchronisation comme mbsync et OfflineIMAP, et
Thunderbird avec son stockage maildir écrivent cette structure.

Ouvrez un dossier Maildir comme n'importe quel dossier. Déposez-le sur la fenêtre ou choisissez
**Fichier › Ouvrir un dossier…** (`⌘⇧O` sur macOS, `Ctrl+Maj+O` sur Windows). Mbox Viewer traite un
dossier comme un Maildir quand il a un sous-dossier `cur` ou `new` à sa racine :

- Il importe chaque fichier de `cur` et de `new` comme un message. Le nom du fichier n'a pas
  d'importance.
- Il ignore `tmp`, qui contient des messages dont la livraison n'est pas terminée.
- Il ignore les fichiers cachés, les fichiers dont le nom commence par un point et les fichiers
  isolés placés à côté de `cur` et de `new`. Il ne suit jamais un lien symbolique.
- Il inclut les sous-dossiers Maildir++. Ce sont des dossiers dont le nom commence par un point,
  comme `.Sent` ou `.Archive.2020`, et qui ont leurs propres `cur` ou `new`.
- Il inclut les dossiers imbriqués ordinaires qui ont leurs propres `cur` ou `new`. Dans
  `Archive/2020/cur`, le dossier `Archive/2020` en fait partie. Dovecot appelle cette organisation
  la structure FS.

Un dossier sans `cur` ni `new` à sa racine est importé comme un dossier de fichiers `.eml`, même
quand certains de ses sous-dossiers sont des Maildir. Les fichiers de messages de ces sous-dossiers
n'ont pas l'extension `.eml`, et l'import les ignore donc. Pour lire un tel Maildir, ouvrez le
sous-dossier qui contient `cur` et `new`.

## Quels libellés reçoivent les messages d'un Maildir ?

Chaque message reçoit un libellé qui nomme le dossier d'où il vient. Mbox Viewer liste ces libellés
sous **Libellés** dans la barre latérale, et l'opérateur `label:` les cherche comme il cherche les
libellés d'un export Gmail.

| Emplacement du fichier du message | Libellé |
|---|---|
| `cur` ou `new` à la racine du Maildir | Inbox |
| `.Sent/cur` | Sent |
| `.Archive.2020/new` | Archive/2020 |
| `Archive/2020/cur` | Archive/2020 |

Le point initial d'un dossier Maildir++ disparaît, et chaque point à l'intérieur de son nom devient
un `/`. Un nom de dossier encodé à la manière d'IMAP, comme `&AOk-` pour é, est décodé. Une recherche comme `label:Archive/2020` trouve alors les messages de ce dossier. L'import
écrit le libellé dans un en-tête `X-Mbox-Viewer-Labels`, le premier en-tête de chaque message de la
copie, et le volet de lecture ne montre pas cet en-tête parmi les en-têtes du message. L'application
ne lit le libellé que dans ce premier en-tête, tel qu'il a été écrit : un en-tête du même nom placé
dans un message n'ajoute donc aucun libellé. Un fichier mbox simple dont les messages commencent par
cet en-tête reçoit lui aussi ces libellés, comme avec l'en-tête `X-Gmail-Labels` d'un export Gmail.

Le nom de fichier d'un message Maildir peut se terminer par des indicateurs placés après `:2,`,
comme `S` pour lu, `R` pour répondu, `F` pour suivi ou `T` pour supprimé. Mbox Viewer ignore ces
indicateurs. Un message marqué comme supprimé est importé comme les autres, et `is:unread` ou
`is:starred` ne trouvent rien dans un Maildir.

## Comment la copie importée est-elle construite ?

L'import écrit chaque message dans `imports/<identifiant de la boîte>.mbox`, à l'intérieur du
[dossier de données de l'application](/docs/getting-started/where-your-data-lives). Chaque message
commence par une ligne d'enveloppe `From ` standard :

| Partie de l'enveloppe | Valeur |
|---|---|
| Expéditeur | L'adresse de l'expéditeur, ou `MAILER-DAEMON` quand le message n'en a pas |
| Date | L'en-tête `Date` du message, ou la date de modification du fichier quand cet en-tête manque |

L'import suit la convention mboxrd : il ajoute un `>` devant chaque ligne du corps qui commence par
`From `. L'application retire ce `>` à l'affichage, et vous lisez donc le texte d'origine. La copie
appartient à l'application, et vous n'avez jamais besoin de l'ouvrir ni de la modifier.

> Remarque : vos fichiers `.eml` et `.emlx` ne sont jamais modifiés. L'import se contente de les
> lire.

## Comment Mbox Viewer voit-il que la source a changé ?

L'application enregistre une signature de la source au moment de l'import. La signature d'un
fichier `.eml` ou `.emlx` est comparée au démarrage et à l'ouverture. Elle l'est aussi chaque fois
que vous lisez un message. Un dossier est vérifié en arrière-plan après chaque démarrage et chaque
ouverture. Une recherche le vérifie de nouveau au plus une fois par minute.

| Source | Signature |
|---|---|
| Fichier `.eml` ou `.emlx` | La taille et la date de modification du fichier |
| Dossier | Le nombre de fichiers `.eml` et `.emlx`, leur taille totale et la date de modification la plus récente |
| Dossier Maildir | Le nombre de fichiers de messages, leur taille totale, la date de modification la plus récente et le nombre de messages de chaque sous-dossier |

Un message déplacé vers un autre dossier Maildir change donc la signature, et son libellé est mis à
jour au prochain import. Un changement d'indicateur renomme le fichier dans le même dossier et ne
compte pas comme une modification. Quand la signature diffère, la boîte mail affiche **Fichier
modifié**. Rouvrir le dossier l'importe
de nouveau tout de suite. Sinon, choisissez **Réindexer** dans le menu de la boîte mail pour
importer de nouveau la source et reconstruire l'index. Un dossier qui ne contient plus aucun
fichier de messages affiche une erreur à la place. Vos tags
et vos dossiers virtuels restent sur leurs messages, car ils sont rattachés au Message-ID. Quand le
fichier ou le dossier a disparu, la boîte mail affiche **Fichier introuvable**.

## Que se passe-t-il quand je retire la boîte mail ?

**Retirer de la liste** supprime l'index et la copie importée dans `imports`. Vos fichiers `.eml`
et `.emlx` et leur dossier restent sur le disque. Si vous rouvrez la même source, elle est importée
de nouveau.

## Quelles sont les limites ?

| Élément | Limite |
|---|---|
| Fichiers de messages dans un dossier, sous-dossiers compris | 500 000 |
| Extensions lues dans un dossier | `.eml` et `.emlx` |
| Fichiers lus dans un Maildir | Chaque fichier de `cur` et de `new`, quelle que soit son extension |
| Indicateurs Maildir dans les noms de fichiers | Ignorés |
| Liens symboliques qui mènent hors du dossier | Non suivis |
| Place occupée par la copie importée | À peu près la taille totale des fichiers de messages |
| Drapeaux et couleurs posés dans Apple Mail | Non lus |

Les autres limites d'une boîte mail, comme les 64 Mio analysés par message, figurent dans
[Limites et problèmes connus](/docs/about/limits).
