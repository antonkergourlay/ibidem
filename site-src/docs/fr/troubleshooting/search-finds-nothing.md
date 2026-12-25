---
title: La recherche ne trouve rien
description: Comprenez pourquoi une recherche dans Mbox Viewer ne renvoie rien ou trop peu, et corrigez la requête, les dates, les formes des mots ou la boîte mail choisie.
section: troubleshooting
order: 3
updated: 2026-12-02
related:
  - search/search-basics
  - search/operators
  - search/dates-sizes-attachments
  - troubleshooting/indexing
screenshots:
  - file: help-dialog.png
    alt: La fenêtre d'aide de Mbox Viewer liste chaque opérateur de recherche avec un exemple et son effet.
    caption: La touche ? ouvre l'aide sur les opérateurs de recherche et les raccourcis clavier.
faq:
  - q: Pourquoi ma recherche ne renvoie-t-elle aucun message ?
    a: >-
      Le plus souvent, un des mots tapés n'apparaît sous cette forme exacte dans aucun message. La
      recherche exige tous les mots et ne reconnaît ni le pluriel ni les formes conjuguées.
      Retirez les mots un par un, ou ajoutez `*` à la fin d'un mot pour trouver ses formes plus
      longues.
  - q: Mbox Viewer cherche-t-il dans toutes les boîtes mail ouvertes à la fois ?
    a: >-
      Non. Une recherche porte seulement sur la boîte mail sélectionnée dans la barre latérale.
      Sélectionnez l'autre boîte mail et relancez la recherche.
  - q: Pourquoi « facture » ne trouve-t-il pas « factures » ?
    a: >-
      La recherche ne ramène pas les mots à leur racine et compare des mots entiers. Tapez
      `factur*` pour trouver « facture », « factures » et « facturé », ou reliez les formes avec
      `OR`.
  - q: La recherche lit-elle le contenu des pièces jointes ?
    a: >-
      Oui. Depuis la version 0.6.0, la recherche lit le texte des pièces jointes PDF, Office,
      OpenDocument, RTF, texte, HTML et `.eml` de 20 Mio au plus. Les images et les pages scannées n'ont
      pas de texte : utilisez `filename:` pour les trouver par leur nom.
  - q: La recherche tient-elle compte des majuscules ?
    a: >-
      Non. La recherche ignore la casse et les accents. La requête `reunion` trouve « Réunion » et
      `RESUME` trouve « résumé ».
  - q: Pourquoi ma recherche par date oublie-t-elle des messages ?
    a: >-
      L'opérateur `before:` exclut la date donnée, et une date dont l'année vient en dernier se
      lit jour d'abord. `before:2024/07/01` s'arrête au 30 juin, et `12/03/2024` désigne le
      12 mars 2024.
  - q: Que signifie une pastille d'avertissement sous la barre de recherche ?
    a: >-
      Une pastille signale qu'une partie de la requête a été ignorée ou lue autrement. Un
      opérateur inconnu est par exemple cherché comme du texte, et une parenthèse non fermée est
      refermée en fin de requête. Corrigez la partie que la pastille désigne.
  - q: Pourquoi la boîte mail indique-t-elle qu'elle n'est pas prête ?
    a: >-
      La boîte mail est encore en cours d'indexation, ou son fichier a changé et doit être
      réindexé. Attendez que la barre latérale affiche le nombre de messages, ou cliquez sur
      **Réindexer**.
  - q: La recherche inclut-elle le spam et la corbeille d'un export Gmail ?
    a: >-
      Oui. La recherche couvre tous les messages de la boîte mail, y compris ceux qui portent les
      libellés Spam et Trash. Ajoutez `-in:spam -in:trash` à la requête pour les écarter.
---

Quand une recherche dans Mbox Viewer ne renvoie rien, la requête est presque toujours plus stricte
que prévu. Chaque mot tapé doit figurer dans le message, les mots ne correspondent que sous leur
forme exacte et la recherche porte sur la seule boîte mail sélectionnée. La liste affiche alors
« Aucun message ne correspond à votre recherche. » Passez les vérifications ci-dessous dans
l'ordre. La plupart des corrections tiennent en une modification de la requête.

## La bonne boîte mail est-elle sélectionnée et prête ?

La recherche porte sur la boîte mail sélectionnée dans la barre latérale. Elle ne parcourt pas
toutes les boîtes mail ensemble. Sélectionnez la boîte mail qui contient les messages et relancez
la recherche.

La boîte mail doit aussi être prête. Pendant sa première indexation, la barre latérale affiche
**Indexation… 42 %** et la recherche n'est pas encore disponible. Si la barre latérale affiche
**Fichier modifié** ou **Index à reconstruire**, une action peut échouer avec le message « La boîte
mail « Nom » n'est pas prête : attendez la fin de l'indexation ou réindexez-la. » Cliquez sur
**Réindexer**, et consultez [Problèmes d'indexation](/docs/troubleshooting/indexing) pour le détail
de chaque état.

## Un filtre de la barre latérale reste-t-il dans la requête ?

Un clic sur un libellé, un tag ou un dossier de la barre latérale écrit un filtre dans la barre de
recherche. Ce filtre ressemble à `label:"Inbox"` ou à `tag:"Client Atlas"`. Les mots que vous tapez
ensuite se combinent avec lui. Cliquez sur **Effacer la recherche** (la croix de la barre de
recherche) pour repartir de tous les messages, ou cliquez de nouveau sur l'élément sélectionné dans
la barre latérale.

## Tous les mots figurent-ils vraiment dans le message ?

Plusieurs mots séparés par des espaces doivent tous apparaître dans le même message. Une requête
de 5 mots échoue dès qu'il en manque un. Ces formes assouplissent la requête :

| Vous cherchez | Tapez |
|---|---|
| Les messages qui contiennent l'un ou l'autre mot | `facture OR reçu`, ou `{facture reçu}` |
| Un mot et ses formes plus longues | `factur*` |
| Une expression exacte | `"compte rendu"` |
| Tout sauf un mot | `atlas -budget` |

La recherche ne réduit pas les mots à leur racine. La requête `facture` ne trouve pas « factures »,
et `réunion` ne trouve pas « réunions ». Ajoutez `*` à la fin du mot pour trouver tous les mots qui
commencent ainsi.

## Le mot se trouve-t-il là où l'application cherche ?

Les mots simples sont cherchés dans l'objet, les adresses de l'expéditeur et des destinataires, le
corps, les noms des pièces jointes et le texte des pièces jointes PDF, Office, OpenDocument, RTF, texte
et HTML. Une partie du texte n'est pas indexée du tout :

- Les pièces jointes de plus de 20 Mio, les fichiers chiffrés et les formats comme `.doc` ou `.zip`
  ne sont trouvables que par leur nom. Utilisez `filename:pdf` ou `filename:facture` pour les
  chercher.
- Une boîte mail indexée avant la version 0.6.0 n'a pas de texte de pièce jointe tant que
  l'application n'a pas reconstruit son index.
- Le texte contenu dans une image, y compris un document scanné, ne peut pas être cherché.
- Un opérateur de champ limite la recherche à ce champ. La requête `subject:budget` manque un
  message qui ne parle du budget que dans son corps.

## Les dates et les tailles sont-elles écrites comme l'application les lit ?

Les dates causent souvent des résultats vides. L'application les lit en heure locale.

| Règle | Exemple |
|---|---|
| `after:` inclut la date donnée. | `after:2024/01/01` commence le 1er janvier 2024. |
| `before:` exclut la date donnée. | `before:2024/07/01` s'arrête au 30 juin 2024. |
| Une date dont l'année vient en dernier commence par le jour. | `12/03/2024` désigne le 12 mars 2024. |
| L'aide liste les formats acceptés. | L'application accepte `2024/03/12`, `2024-03-12`, `12/03/2024`, `2024/03` et `2024`. |
| Les durées acceptent les unités `d`, `w`, `m` et `y`. | `newer_than:7d` couvre les 7 derniers jours. |
| Les unités de taille `K`, `M` et `G` sont des puissances de 1024. | `larger:5M` trouve les messages de plus de 5 Mio. |

Un message sans en-tête `Date` lisible prend la date de sa ligne de séparation `From `. Quand cette
ligne n'a pas de date non plus, le message est daté du 1er janvier 1970 et les filtres de date
peuvent l'écarter. La page [Dates, tailles et pièces jointes](/docs/search/dates-sizes-attachments)
donne tous les formats.

## Que signifient les pastilles d'avertissement ?

La recherche n'échoue jamais sur une requête mal formée. Elle cherche ce qu'elle a pu lire et
affiche une pastille d'avertissement sous la barre de recherche pour le reste. Lisez la pastille
avant de modifier quoi que ce soit d'autre.

| Avertissement | Ce que l'application a fait |
|---|---|
| Opérateur inconnu « `foo:` » (recherché comme texte) | Elle a cherché `foo:bar` comme des mots simples. Vérifiez l'orthographe de l'opérateur. |
| Guillemets non fermés (l'expression court jusqu'à la fin de la requête) | L'expression a pris tous les mots jusqu'à la fin. Fermez les guillemets. |
| Parenthèse non fermée | Elle a refermé le groupe en fin de requête. |
| Date invalide pour after : « 2024/13/01 » | Elle a ignoré la date. Utilisez l'un des formats acceptés. |
| Tag inconnu : « Nom » | Aucun tag de cette boîte mail ne porte ce nom, et rien ne correspond. Vérifiez le nom dans la barre latérale. |
| Valeur manquante après `from:` (opérateur ignoré) | L'opérateur n'avait pas de valeur et a été ignoré. |

<!-- screenshot: help-dialog.png -->

## Comment vérifier une requête pas à pas ?

1. Appuyez sur `/` pour aller dans la barre de recherche, puis videz-la.
2. Tapez un seul mot distinctif, comme un nom de famille, et appuyez sur `Entrée`.
3. Ajoutez un opérateur à la fois, comme `from:` ou `after:`, et surveillez le nombre de
   résultats.
4. Quand le nombre tombe à zéro, la dernière partie ajoutée est en cause.

Le chevron de la barre de recherche ouvre la **Recherche avancée**, un formulaire qui écrit les
opérateurs à votre place. La touche `?` ouvre la liste des **Opérateurs de recherche** avec un
exemple pour chacun. La page [Référence des opérateurs](/docs/search/operators) détaille chaque
opérateur.

## Et si le message manque vraiment ?

Si un message dont vous connaissez l'existence n'apparaît jamais, vérifiez qu'il a été indexé.
Effacez la recherche, triez par date et faites défiler jusqu'à sa date. S'il n'y est pas, le
message se trouve peut-être dans un autre fichier mbox, ou l'export est incomplet. Thunderbird,
par exemple, range chaque dossier dans un fichier mbox distinct. La page
[Problèmes d'indexation](/docs/troubleshooting/indexing) explique pourquoi certains messages sont
ignorés.
