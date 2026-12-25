---
title: Problèmes d'indexation
description: Débloquez une boîte mail restée En attente, marquée Fichier modifié, Fichier introuvable ou Index à reconstruire, ou indexée avec trop peu de messages.
section: troubleshooting
order: 2
updated: 2026-12-06
related:
  - getting-started/open-your-first-mbox
  - getting-started/open-eml-files-and-folders
  - troubleshooting/search-finds-nothing
  - about/limits
  - sort-and-classify/tags
  - command-line/index-mailboxes
screenshots:
  - file: sidebar.png
    alt: La barre latérale de Mbox Viewer liste les boîtes mail, les libellés, les tags et les dossiers virtuels.
    caption: La barre latérale affiche le nombre de messages de chaque boîte mail. Une boîte mail qui n'est pas prête affiche son état à la place.
faq:
  - q: Combien de temps dure l'indexation ?
    a: >-
      L'indexation lit tout le fichier une fois, et sa durée augmente donc avec la taille du
      fichier. La barre latérale affiche le pourcentage et le volet principal le nombre de
      messages lus. Rouvrir une boîte mail déjà indexée est instantané.
  - q: Pourquoi une boîte mail indique-t-elle En attente ?
    a: >-
      Mbox Viewer indexe au plus 2 boîtes mail en même temps. Les suivantes attendent avec l'état
      **En attente** et démarrent dans l'ordre où vous les avez ouvertes. Vous pouvez annuler une
      boîte en attente depuis son menu dans la barre latérale.
  - q: Pourquoi la barre latérale indique-t-elle Fichier modifié ?
    a: >-
      Le fichier `.mbox` n'a plus la taille ou la date de modification enregistrées lors de
      l'indexation. Cliquez sur **Réindexer** pour indexer la version actuelle. Vos tags et vos
      dossiers virtuels survivent à la réindexation.
  - q: Pourquoi la barre latérale indique-t-elle Index à reconstruire ?
    a: >-
      L'index vient d'une version précédente de l'application, ou une indexation ne s'est pas
      terminée, ou encore les fichiers de l'index sont illisibles. Le fichier lui-même n'a pas
      changé. L'application reconstruit d'elle-même les deux premiers cas quand vous ouvrez la
      boîte mail, et **Réindexer** règle le troisième.
  - q: Que faire quand la barre latérale indique Fichier introuvable ?
    a: >-
      Replacez le fichier au chemin affiché dans le volet principal, ou choisissez **Retirer de
      la liste** et ouvrez le fichier à son nouvel emplacement. Les tags et les dossiers virtuels
      reviennent quand vous rouvrez le même fichier.
  - q: La réindexation efface-t-elle mes tags et mes dossiers virtuels ?
    a: >-
      Non. Les tags et les dossiers virtuels sont rangés dans un fichier à part et rattachés au
      Message-ID de chaque message. Ils survivent à la réindexation, même quand des messages ont
      été ajoutés au fichier.
  - q: Peut-on chercher pendant l'indexation d'une boîte mail ?
    a: >-
      Pas pendant une première indexation, car la recherche ne démarre qu'à la fin de celle-ci.
      Quand vous réindexez un fichier qui n'a pas changé, l'ancien index reste interrogeable
      jusqu'à ce que le nouveau le remplace.
  - q: Pourquoi le nombre de messages diffère-t-il de celui de mon client mail ?
    a: >-
      Mbox Viewer compte chaque message qu'il trouve dans le fichier. Il ignore les messages que
      Thunderbird a marqués comme supprimés sans avoir encore compacté le dossier. Le texte placé
      avant le premier séparateur de message est ignoré lui aussi.
  - q: L'indexation modifie-t-elle mon fichier mbox ?
    a: >-
      Non. Mbox Viewer ouvre le fichier en lecture seule et n'y écrit jamais. L'index se trouve
      dans le dossier de données de l'application.
  - q: Pourquoi un dossier importé indique-t-il Fichier modifié ?
    a: >-
      Le dossier n'a plus le même nombre de fichiers `.eml` et `.emlx`, la même taille totale ou la
      même date de modification la plus récente. Cliquez sur **Réindexer** pour importer de nouveau
      le dossier et reconstruire son index.
  - q: Pourquoi un dossier est-il refusé quand je le dépose ?
    a: >-
      Le dossier ne contient aucun fichier `.eml` ou `.emlx`, ou il en contient plus de 500 000. Dans
      un dossier, Mbox Viewer ne lit que ces deux extensions et il ignore les fichiers cachés.
  - q: Pourquoi mbox-viewer --index se termine-t-il avec le code 5 ou 6 ?
    a: >-
      Le code 5 signifie que l'application ou une autre commande utilisait le dossier de données :
      la commande n'a donc rien changé. Quittez l'application et relancez la commande, ou ajoutez
      `--wait 6h` pour qu'elle attende. Le code 6 signifie que l'indexation, ou la préparation à la
      recherche IA qui la suit, a échoué pour au moins une boîte mail, que le résultat et les lignes
      d'erreur désignent. Une fois la cause corrigée,
      `mbox-viewer --update` réindexe seulement les boîtes mail dont la source a changé ou dont la
      dernière indexation a échoué.
---

Mbox Viewer lit un fichier `.mbox` une fois et construit un index de recherche dans son dossier
de données. Pendant ce travail, la barre latérale affiche **Indexation… 42 %** sous la boîte mail
et le volet principal compte les messages lus. Quand l'index est prêt, une notification annonce
que la boîte mail est prête et donne son nombre de messages. La plupart des problèmes
d'indexation apparaissent sous forme d'état dans la barre latérale, et chaque état a sa solution
dans le menu de la boîte mail. Le fichier lui-même n'est jamais modifié.

## Que signifie chaque état ?

<!-- screenshot: sidebar.png -->

| État dans la barre latérale | Ce qui s'est passé | Que faire |
|---|---|---|
| **Indexation… 42 %** | L'application lit le fichier et construit l'index. | Patientez, ou choisissez **Annuler l'indexation**. |
| **Réindexation… 42 %** | L'application reconstruit l'index d'un fichier qui n'a pas changé. | Continuez à chercher, car l'ancien index reste utilisable. |
| **En attente** | 2 autres boîtes mail sont en cours d'indexation. | Attendez que l'une d'elles se termine. |
| **Fichier modifié** | Le fichier a changé depuis l'indexation. | Cliquez sur **Réindexer**. |
| **Index à reconstruire** | L'index est périmé, incomplet ou illisible. | Ouvrez la boîte mail, puis cliquez sur **Réindexer** si rien ne redémarre. |
| **Fichier introuvable** | Le fichier n'est plus au chemin enregistré. | Remettez-le en place, ou retirez la boîte mail et rouvrez le fichier. |
| **Erreur** | L'indexation a été annulée ou s'est arrêtée sur une erreur. Le volet principal en donne la raison. | Cliquez sur **Réindexer**, puis signalez le problème s'il revient. |

Sélectionnez la boîte mail pour lire l'explication complète dans le volet principal. Ce volet
propose aussi les boutons **Réindexer** et **Retirer de la liste**. Les mêmes actions figurent
dans le menu de la boîte mail, qui s'ouvre d'un clic droit sur son nom dans la barre latérale.

## Pourquoi l'application réindexe-t-elle un fichier auquel je n'ai pas touché ?

L'application compare la taille et la date de modification du fichier avec les valeurs qu'elle a
enregistrées. La moindre différence fait passer la boîte mail à **Fichier modifié**. Ces
événements changent ces valeurs :

- Thunderbird compacte un dossier ou y range du courrier qui vient d'arriver.
- Un service de synchronisation comme iCloud Drive, Dropbox ou OneDrive remplace le fichier par
  une nouvelle copie.
- Vous copiez de nouveau le fichier par-dessus l'ancienne copie.

Travaillez sur une copie du fichier qu'aucun autre programme ne touche. La page
[Exporter depuis Thunderbird](/docs/getting-started/export-from-thunderbird) montre comment
copier le fichier d'un dossier hors du profil.

Une nouvelle version de Mbox Viewer peut aussi changer le format de l'index. La boîte mail affiche
alors **Index à reconstruire** et la reconstruction démarre dès que vous l'ouvrez. Une indexation
interrompue parce que vous avez quitté l'application redémarre de la même façon. Après
**Annuler l'indexation**, cliquez sur **Réindexer** quand vous voulez indexer le fichier.

## Que se passe-t-il avec les fichiers .eml et les dossiers importés ?

Un fichier `.eml`, un fichier `.emlx` ou un dossier qui en contient est d'abord importé dans
`imports/<identifiant de boîte>.mbox`, dans le dossier de données, puis cette copie est indexée.
L'import suit les règles décrites dans
[Ouvrir des fichiers .eml, des dossiers et des Maildir](/docs/getting-started/open-eml-files-and-folders).

| Symptôme | Cause | Que faire |
|---|---|---|
| Un fichier `.eml` ou `.emlx` affiche **Fichier modifié** | Sa taille ou sa date de modification a changé. | Cliquez sur **Réindexer** pour l'importer de nouveau. |
| Un dossier affiche **Fichier modifié** | Le nombre de fichiers `.eml` et `.emlx`, leur taille totale ou la date de modification la plus récente a changé. | Cliquez sur **Réindexer** pour importer de nouveau le dossier. |
| Un dossier déposé est refusé | Il ne contient aucun fichier `.eml` ou `.emlx`. | Vérifiez l'extension des fichiers de messages, ou déposez le dossier qui les contient. |
| Un dossier déposé est refusé | Il contient plus de 500 000 fichiers de messages. | Répartissez-le dans plusieurs dossiers et ouvrez-les un par un. |
| Des messages manquent | Leurs fichiers sont cachés, ont une autre extension ou se trouvent derrière un lien symbolique qui mène hors du dossier. | Copiez les fichiers dans le dossier sous un nom qui se termine par `.eml`. |
| Le dossier de données grossit après un import | La copie importée occupe à peu près la taille des fichiers de messages. | **Retirer de la liste** supprime la copie avec l'index. |

Réindexer une source importée relit la source et écrit une nouvelle copie. Vos tags et vos
dossiers virtuels restent sur leurs messages, car ils sont rattachés au Message-ID.

## Que deviennent mes tags quand je réindexe ?

Vos tags et vos dossiers virtuels sont conservés. Ils sont stockés dans
`annotations/<identifiant de la boîte mail>.json`, à l'écart de l'index, et chacun est rattaché
à l'en-tête **Message-ID** de son message. Un message sans Message-ID est reconnu par une
empreinte de son contenu. La réindexation, l'ajout de messages au fichier et le déplacement du
fichier conservent tous les annotations.

**Retirer de la liste** supprime l'index de la boîte mail. Ses annotations partent dans
`annotations/removed/` et reviennent quand vous rouvrez le même fichier.

## Comment corriger Fichier introuvable ?

L'application retient le chemin complet de chaque fichier. Quand le fichier est déplacé, renommé
ou rangé sur un disque débranché, la boîte mail affiche **Fichier introuvable** et le volet
principal indique le chemin attendu.

1. Si le fichier se trouve sur un disque externe, branchez le disque, puis quittez et rouvrez
   Mbox Viewer. L'application vérifie chaque fichier au démarrage.
2. Si vous avez déplacé ou renommé le fichier exprès, ouvrez-le à son nouvel emplacement avec
   **Ouvrir** ou `⌘O` (`Ctrl+O` sur Windows).
3. Choisissez **Retirer de la liste** sur l'ancienne entrée qui affiche encore
   **Fichier introuvable**.

L'application indexe le fichier à son nouvel emplacement et lui rend ses tags et ses dossiers
virtuels. Elle reconnaît le fichier à sa taille et à sa date de modification, qu'un déplacement
ne change pas.

## Pourquoi la boîte mail contient-elle moins de messages que prévu ?

Mbox Viewer découpe le fichier sur les lignes `From ` qui ouvrent chaque message. Certains
messages manquent au compte pour les raisons suivantes :

| Cas | Comportement |
|---|---|
| Thunderbird a marqué un message comme supprimé sans compacter le dossier. | Le message est ignoré. |
| Le fichier commence par du texte avant la première ligne `From `. | Ce texte est ignoré. |
| Une ligne du corps commence par « From here on » ou un texte semblable. | Elle ne coupe pas le message, car elle n'a ni expéditeur ni date. |
| Un message ne peut pas être analysé. | Il est indexé avec ce qui a pu être lu, et son objet peut devenir « (unreadable message) ». |
| Le fichier ne contient aucune ligne `From ` valide. | La boîte mail est vide et affiche « Cette boîte mail ne contient aucun message. » |

Un fichier `.pst` n'est pas un fichier mbox et donne une boîte mail vide. Un dossier Maildir ne
s'ouvre que si ses fichiers de messages se terminent par `.eml`. Sinon, exportez d'abord le
courrier au format mbox. La page
[Exporter vos e-mails Gmail avec Google Takeout](/docs/getting-started/export-from-gmail) explique la marche à
suivre pour Gmail.

## Que se passe-t-il avec les très gros messages et les très gros fichiers ?

Les fichiers de plusieurs gigaoctets, comme un export Gmail Takeout, s'indexent normalement.
L'application lit le fichier en flux et ne le charge pas en mémoire. Un message de plus de
64 Mio n'est indexé que sur ses 64 premiers Mio. Son corps est coupé à 8 Mio avec la marque
`[… content truncated …]`. Jusqu'à 256 Mio, toutes ses pièces jointes restent listées. Au-delà,
seules celles des 64 premiers Mio le sont. La page
[Limites et problèmes connus](/docs/about/limits) liste toutes les bornes.

Si le fichier rétrécit ou disparaît pendant la lecture, l'indexation s'arrête sur une erreur.
C'est le cas quand un service de synchronisation remplace le fichier ou quand un disque est
débranché. Cliquez sur **Réindexer** une fois le fichier stable.

## Où sont stockés les index ?

Dans le dossier de données, chaque boîte mail a son propre dossier d'index sous `indexes/`. Vous
pouvez supprimer un index sans risque, car l'application sait toujours le reconstruire à partir
du fichier `.mbox`. Sauvegardez plutôt le dossier `annotations`, puisque les tags et les dossiers
virtuels ne peuvent pas être reconstruits.

| Élément | macOS | Windows |
|---|---|---|
| Index | `~/Library/Application Support/com.mboxviewer.viewer/indexes/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\indexes\` |
| Tags et dossiers virtuels | `~/Library/Application Support/com.mboxviewer.viewer/annotations/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\annotations\` |
| Journaux | `~/Library/Logs/com.mboxviewer.viewer/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\logs\` |

Si l'indexation échoue encore après **Réindexer**, ouvrez un ticket avec les dernières lignes de
`Mbox Viewer.log`. La page [Signaler un problème](/docs/troubleshooting/report-a-problem) indique
ce qu'il faut joindre.
