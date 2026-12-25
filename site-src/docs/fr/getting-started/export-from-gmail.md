---
title: Exporter vos e-mails Gmail avec Google Takeout
description: Exportez Gmail avec Google Takeout et ouvrez le .zip tel quel dans Mbox Viewer, parties d'un export scindé comprises, avec libellés, état lu et fils.
section: getting-started
order: 4
updated: 2026-12-03
related:
  - getting-started/choose-your-export-path
  - getting-started/open-your-first-mbox
  - getting-started/export-from-apple-mail
  - getting-started/where-your-data-lives
  - sort-and-classify/virtual-folders
faq:
  - q: Google Takeout exporte-t-il Gmail au format mbox ?
    a: >-
      Oui. Takeout exporte la messagerie sous la forme d'un fichier `.mbox`, placé dans une archive
      `.zip` ou `.tgz`. Il se trouve dans le dossier du courrier de l'archive, qui s'appelle
      `Takeout/Mail/` pour un compte en anglais.
  - q: Dois-je décompresser le zip de Takeout ?
    a: >-
      Non. Mbox Viewer ouvre le fichier `.zip` tel quel. Il trouve les fichiers `.mbox` qu'il
      contient, copie chacun d'eux dans son dossier de données et indexe ces copies. Une
      archive `.tgz` doit être décompressée avant.
  - q: Google a scindé mon export en plusieurs fichiers zip. Que faire ?
    a: >-
      Sélectionnez tous les fichiers zip ensemble dans la fenêtre d'ouverture, ou déposez-les
      ensemble sur la fenêtre. Mbox Viewer réunit en une seule boîte mail les parties mbox qui
      partagent un même nom de base, et il suit l'ordre de leurs numéros. Une partie ouverte seule
      devient une boîte mail avec un avertissement qui réclame les autres parties.
  - q: Quel espace disque l'ouverture du zip demande-t-elle ?
    a: >-
      Il faut environ la taille décompressée du fichier mbox plus 5 % sur le disque du dossier de
      données. Mbox Viewer vérifie l'espace libre avant d'extraire le fichier. Il refuse l'import
      avec un message qui donne les deux tailles quand le fichier ne tient pas.
  - q: Mes libellés Gmail sont-ils conservés dans l'export ?
    a: >-
      Oui. Takeout écrit les libellés de chaque message dans un en-tête `X-Gmail-Labels`. Mbox
      Viewer les affiche sous **Libellés** dans la barre latérale avec leur nombre de messages, et
      l'opérateur `label:` permet de les rechercher.
  - q: Combien de temps Google met-il à préparer l'export ?
    a: >-
      Google fixe lui-même ce délai, qui va de quelques minutes pour une petite boîte à plusieurs
      heures ou jours pour une grande. Google vous envoie un e-mail avec le lien de téléchargement
      quand l'archive est prête.
  - q: L'export contient-il le spam et la corbeille ?
    a: >-
      Oui, si vous exportez tout le courrier. Ajoutez `-in:spam -in:trash` à une recherche dans Mbox
      Viewer pour écarter ces messages des résultats.
  - q: Puis-je exporter seulement certains libellés ?
    a: >-
      Oui. Dans Takeout, cliquez sur **Toutes les données de messagerie incluses** sous Messagerie,
      puis cochez uniquement les libellés voulus. L'export ne contient alors que les
      messages qui portent ces libellés.
  - q: Mbox Viewer sait-il quels messages étaient non lus ou suivis ?
    a: >-
      Oui. Takeout exporte ces états sous forme de libellés, comme Non lus, Suivis et Important dans
      un compte en français. Cherchez `is:unread`, `is:starred` ou `is:important` pour les
      retrouver, et `is:read` pour les messages sans le libellé des non lus.
  - q: Ouvrir l'export modifie-t-il quelque chose dans mon compte Gmail ?
    a: >-
      Non. Mbox Viewer travaille sur le fichier présent sur votre ordinateur et ne se connecte
      jamais à Gmail. Ce que vous faites dans l'application, comme ajouter un tag ou classer un
      message, ne remonte pas jusqu'à votre compte.
  - q: Les conversations restent-elles regroupées ?
    a: >-
      Oui. Takeout écrit l'identifiant du fil Gmail dans chaque message. Mbox Viewer s'en sert pour
      lister les messages d'une conversation sous le message ouvert.
  - q: Mon Gmail est en français. Les libellés système fonctionnent-ils quand même ?
    a: >-
      Oui. Les opérateurs `is:` et `in:` reconnaissent les noms anglais et les noms français des
      libellés système. `in:inbox` trouve aussi « Boîte de réception » et `is:unread` trouve aussi
      « Non lus ».
---

Google Takeout exporte votre courrier Gmail dans un fichier `.mbox` placé dans une archive `.zip`.
Rendez-vous sur [takeout.google.com](https://takeout.google.com), sélectionnez uniquement la
messagerie, créez l'export et téléchargez l'archive quand Google vous envoie le lien par e-mail.
Ouvrez le fichier `.zip` tel quel dans Mbox Viewer. Vous n'avez pas besoin de le décompresser. Les
libellés, l'état lu ou non lu, les suivis et les conversations sont conservés. Quand Google scinde
un gros export en plusieurs fichiers zip, ouvrez-les tous ensemble. L'ouverture directe du
fichier `.zip` demande Mbox Viewer 0.8.0 ou une version ultérieure, et ce guide décrit la version
{{version}}.

## Comment créer l'export ?

1. Ouvrez [takeout.google.com](https://takeout.google.com) et connectez-vous au compte Google dont
   vous voulez le courrier.
2. Cliquez sur **Tout désélectionner**, puis cochez **Messagerie**.
3. Si vous le souhaitez, cliquez sur **Toutes les données de messagerie incluses** et gardez
   seulement les libellés voulus.
4. Cliquez sur **Étape suivante**.
5. Choisissez le mode de réception, comme un lien de téléchargement envoyé par e-mail, et
   demandez un export unique.
6. Choisissez **Fichiers ZIP** comme type de fichier, pour que Mbox Viewer ouvre l'archive
   directement. Choisissez la plus grande taille d'archive proposée, pour réduire le risque que le
   courrier soit scindé.
7. Cliquez sur **Créer une exportation**.

Google prépare l'archive en arrière-plan. Pour une grande boîte, cela peut prendre des heures ou
des jours. Google vous prévient par e-mail quand l'archive est prête. La page d'aide de Google
[Comment télécharger vos données Google](https://support.google.com/accounts/answer/3024190?hl=fr)
précise que l'archive expire après sept jours environ et qu'elle ne peut être téléchargée que cinq
fois.

> Remarque : Takeout est un service de Google, qui peut renommer ses boutons à tout moment. Les
> étapes ci-dessus correspondent à la page Takeout au moment de la rédaction, et la page d'aide de
> Google donne les intitulés à jour.

## Comment ouvrir le zip de Takeout ?

Ouvrez le fichier `.zip` comme un fichier mbox. Cliquez sur **Ouvrir**, appuyez sur `⌘O` sur macOS
ou `Ctrl+O` sur Windows, ou déposez le fichier sur la fenêtre. Mbox Viewer procède alors dans cet
ordre :

1. Il liste les fichiers `.mbox`, `.mbx`, `.mbox.gz` et `.mbx.gz` de l'archive, où qu'ils se
   trouvent. Takeout les
   place dans le dossier du courrier, qui s'appelle `Takeout/Mail/` pour un compte en anglais. Les autres fichiers de l'archive sont ignorés.
2. Quand l'archive contient plusieurs fichiers mbox, il les ouvre l'un après l'autre et place
   chacun dans sa propre boîte mail.
3. Il vérifie que le disque de son dossier de données peut accueillir le fichier décompressé plus
   5 %.
4. Il extrait le fichier en flux continu dans son propre dossier `imports`. L'archive n'est donc
   jamais chargée en mémoire.
5. Il indexe la copie comme n'importe quel fichier mbox.

La boîte mail prend le nom du fichier mbox sans son extension. Pour un compte en anglais, ce nom
est `All mail Including Spam and Trash`. Quand l'archive contient plusieurs fichiers mbox, le nom
du zip vient en premier et donne un nom comme
`takeout-20261203T101500Z-001: All mail Including Spam and Trash`. Le nom exact des fichiers dépend
de la langue de votre compte Google.

Si vous avez choisi `.tgz` dans Takeout, décompressez d'abord l'archive et ouvrez le fichier
`.mbox` du dossier du courrier. Mbox Viewer lit les archives `.zip` mais pas les archives `.tgz`.

> Attention : L'export contient toute votre boîte mail en clair. Gardez l'archive dans un dossier
> qui n'est pas synchronisé avec un espace partagé. La copie qu'extrait Mbox Viewer se trouve dans
> le [dossier de données](/docs/getting-started/where-your-data-lives).

## Que faire si Google a scindé l'export en plusieurs fichiers zip ?

La page d'aide de Google indique que les archives qui dépassent la taille maximale choisie sont
scindées en plusieurs fichiers. Elle ne décrit pas les noms des fichiers. Dans les exports observés
jusqu'ici, les fichiers zip portent des noms comme `takeout-20261203T101500Z-001.zip` et
`takeout-20261203T101500Z-002.zip`. La boîte mail qu'ils contiennent est découpée de la même façon,
en `All mail Including Spam and Trash-001.mbox`, `All mail Including Spam and Trash-002.mbox` et
ainsi de suite.

1. Téléchargez toutes les parties dans un même dossier.
2. Dans Mbox Viewer, cliquez sur **Ouvrir** et sélectionnez tous les fichiers zip à la fois, ou
   déposez-les ensemble sur la fenêtre.

Mbox Viewer repère les parties mbox qui partagent un nom de base suivi d'un suffixe comme `-001`
ou `-002`.
Il les réunit dans l'ordre de leurs numéros en une seule boîte mail. Cette boîte prend le nom de
base, qui est `All mail Including Spam and Trash` pour un compte en anglais, et son info-bulle
donne le nombre de parties. La vérification de l'espace disque porte sur toutes les parties
ensemble. Le suffixe doit compter exactement trois chiffres et le fichier zip doit venir de
Takeout : une boîte nommée d'après une année, comme `Archive-2019`, n'est donc jamais prise pour
une partie. Un seul fichier zip qui contient plusieurs parties, par exemple des parties que vous
avez de nouveau compressées ensemble, est réuni de la même façon.

Une partie ouverte seule est importée seule. Sa boîte mail affiche un avertissement avec le numéro
de la partie, qui vous invite à ouvrir toutes les parties ensemble. Retirez cette boîte de la
liste, puis ouvrez tous les fichiers zip à la fois.

## Que lit Mbox Viewer dans un export Gmail ?

| Donnée Gmail | Forme dans l'export Takeout | Dans Mbox Viewer |
|---|---|---|
| Libellés | En-tête `X-Gmail-Labels` | Section **Libellés** de la barre latérale, opérateur `label:` |
| Conversations | En-tête `X-GM-THRID` | Liste de la conversation sous le message ouvert |
| Non lus, suivis, importants | Libellés système | `is:unread`, `is:read`, `is:starred`, `is:important` |
| Boîte de réception, envoyés, brouillons, spam, corbeille | Libellés système | `in:inbox`, `in:sent`, `in:drafts`, `in:spam`, `in:trash` |
| Libellés imbriqués | Noms de libellés avec `/` | `label:Projets/Atlas` |

Un clic sur un libellé dans la barre latérale n'affiche que ses messages. Un second clic affiche de
nouveau tout. L'opérateur `in:anywhere` trouve tous les messages, spam et corbeille compris.

## Quels noms français les opérateurs reconnaissent-ils ?

Un compte Gmail en français exporte ses libellés système sous leur nom français. Les opérateurs
`is:` et `in:` acceptent les deux langues :

| Opérateur | Libellés trouvés |
|---|---|
| `is:unread` | Unread, Non lus |
| `is:starred` | Starred, Suivis |
| `is:important` | Important |
| `in:inbox` | Inbox, Boîte de réception |
| `in:sent` | Sent, Envoyés, Messages envoyés |
| `in:drafts` | Drafts, Draft, Brouillons |
| `in:spam` | Spam |
| `in:trash` | Trash, Corbeille |

## Quelles recherches servent souvent sur un export Gmail ?

| Objectif | Requête |
|---|---|
| Écarter le spam et la corbeille | `-in:spam -in:trash` |
| Retrouver les messages envoyés | `in:sent` |
| Retrouver les messages suivis avec une pièce jointe | `is:starred has:attachment` |
| Retrouver les non lus d'un expéditeur | `is:unread from:alice` |
| Parcourir un libellé sur une année | `label:Factures after:2025/01/01 before:2026/01/01` |

Pour garder un ensemble de résultats, cliquez sur **Enregistrer dans un dossier** au-dessus de la
liste des résultats et choisissez un dossier virtuel. La page
[Dossiers virtuels](/docs/sort-and-classify/virtual-folders) explique leur fonctionnement.

## Que faire si j'exporte de nouveau plus tard ?

Un nouvel export Takeout produit une nouvelle archive. Ouvrez-la comme une nouvelle boîte mail, ou
mettez-la à la place de l'ancienne archive, avec le même nom et au même emplacement, puis
choisissez **Réindexer**. Mbox Viewer extrait alors de nouveau l'archive. Les tags et les dossiers
virtuels sont rattachés au Message-ID de chaque message. Ils reviennent donc sur les messages
encore présents dans le nouvel export.

## Quelles sont les limites d'un zip Takeout ?

| Élément | Limite |
|---|---|
| Formats d'archive ouverts directement | `.zip`, y compris les archives zip64 de plus de 4 Go |
| Entrées listées dans une archive | Les fichiers qui se terminent par `.mbox`, `.mbx`, `.mbox.gz` ou `.mbx.gz` |
| Espace libre nécessaire | La taille décompressée du fichier mbox, plus 5 % |
| Archives à décompresser avant | `.tgz` et `.tar.gz` |

Une extraction qui échoue en cours de route, par exemple quand le disque se remplit, supprime la
copie partielle et laisse l'archive intacte. Des données abîmées au milieu d'une entrée comptent
pour une erreur dans la boîte mail, et les messages extraits avant restent consultables.
