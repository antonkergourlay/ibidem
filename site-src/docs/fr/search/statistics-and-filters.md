---
title: Statistiques et filtres
description: Le panneau Filtres compte les expéditeurs, les mois et les libellés d'une recherche. Les agents IA obtiennent les mêmes comptes avec get_statistics.
section: search
order: 7
updated: 2026-12-02
published: 2026-12-02
related:
  - search/search-basics
  - search/operators
  - search/labels
  - mcp/tools
  - about/command-line
screenshots:
  - file: filters-panel.png
    alt: >-
      Le panneau Filters de Mbox Viewer (interface en anglais) affiche les principaux expéditeurs,
      une bande de barres mensuelles et le nombre de messages par libellé pour une recherche sur le
      libellé Projects/Atlas. Une puce qui nomme ce libellé apparaît au-dessus des sept résultats.
    caption: >-
      Un clic sur le libellé Projects/Atlas dans le panneau a ajouté le filtre et sa puce, et chaque
      nombre porte désormais sur les sept messages trouvés.
faq:
  - q: Comment ouvrir le panneau Filtres ?
    a: >-
      Cliquez sur le bouton **Filtres** dans l'en-tête de la liste des messages. Le panneau montre
      les principaux expéditeurs, les mois et les libellés de la recherche en cours. Cliquez de
      nouveau sur le bouton pour le fermer.
  - q: Que fait un clic sur un filtre ?
    a: >-
      Il ajoute l'opérateur correspondant à votre requête, et la liste ne garde que les messages
      qui correspondent aussi à ce filtre. Une puce au-dessus de la liste des messages montre le
      filtre ajouté, et sa croix le retire.
  - q: Les comptes suivent-ils ma recherche ?
    a: >-
      Oui. Les comptes portent sur les messages qui correspondent à la requête en cours. Avec une
      requête vide, ils portent sur toute la boîte mail.
  - q: Quels comptes le panneau affiche-t-il ?
    a: >-
      Il affiche les expéditeurs les plus fréquents, le nombre de messages par mois sous forme de
      petites barres et les libellés avec leurs comptes. Les listes les plus longues s'arrêtent aux
      entrées les plus fréquentes.
  - q: Dans quel fuseau horaire les mois sont-ils comptés ?
    a: >-
      Les mois et les jours de la semaine sont comptés dans le fuseau horaire de votre ordinateur,
      comme les filtres `after:` et `before:`. Un clic sur un mois trouve donc les messages que sa
      barre compte.
  - q: Puis-je compter les messages par domaine ?
    a: >-
      Oui. Appelez l'outil MCP `get_statistics` avec `group_by` réglé sur `domain`, ou lancez
      `--stats <mailbox> "<query>" --group-by domain` en ligne de commande. Le domaine est la partie
      de l'adresse de l'expéditeur après le @.
  - q: Les filtres modifient-ils ma boîte mail ou mes tags ?
    a: >-
      Non. Les filtres lisent l'index et modifient seulement votre requête. Ils n'écrivent rien
      dans le fichier `.mbox`, les tags ou les dossiers virtuels.
  - q: Pourquoi le compte d'un filtre diffère-t-il du nombre de résultats après un clic ?
    a: >-
      Les deux nombres sont égaux, car un clic sur un expéditeur trouve cette adresse exacte et un
      clic sur un mois utilise le même fuseau horaire que le compte. S'ils diffèrent, l'index a été
      reconstruit ou la requête a changé entre-temps. Relancez la recherche pour rafraîchir le
      panneau.
  - q: Un agent IA peut-il lire ces statistiques ?
    a: >-
      Oui. `get_statistics` renvoie les mêmes groupes que le panneau pour n'importe quelle requête
      sur une boîte mail partagée. Il ne demande aucune autorisation supplémentaire, car il ne fait
      que lire.
---

Le panneau Filtres montre qui a écrit les messages d'une recherche, quand ils ont été
envoyés et quels libellés ils portent. Chaque ligne donne un compte, et un clic sur une ligne
resserre la recherche. Les agents IA obtiennent les mêmes comptes avec l'outil MCP
`get_statistics`, et les scripts avec la commande `--stats`. Les comptes viennent de l'index, donc
ils s'affichent tout de suite, y compris sur une grosse boîte mail.

## Comment ouvrir le panneau Filtres ?

Cliquez sur le bouton **Filtres** dans l'en-tête de la liste des messages. Le panneau reste ouvert
quand vous changez la recherche, et ses comptes suivent chaque nouvelle requête. Cliquez de
nouveau sur le bouton pour le fermer.

Le panneau a trois parties :

- **Principaux expéditeurs** liste les adresses d'expéditeur les plus fréquentes avec leur
  nombre de messages.
- **Mois** dessine une petite barre par mois, dont la hauteur suit le nombre de messages.
- **Libellés** liste les libellés Gmail des messages trouvés avec leurs comptes.

Chaque compte porte sur les messages qui correspondent à la requête de la barre de recherche.
Avec une requête vide, le panneau décrit toute la boîte mail.

## Comment resserrer une recherche avec un filtre ?

Cliquez sur un expéditeur, un mois ou un libellé. L'application ajoute l'opérateur correspondant à
la requête et relance la recherche. Un expéditeur ajoute `from:"<address>"`, qui trouve cette
adresse exacte et pas une adresse plus longue comme `john.<address>`. Un libellé ajoute
`label:"<name>"`. Un mois ajoute `after:` et `before:` autour de lui, si bien que mars 2024 ajoute
`after:2024/03/01 before:2024/04/01`. La nouvelle condition s'ajoute aux autres avec ET, et le
résultat ne garde que les messages qui remplissent les deux.

Une puce au-dessus de la liste des messages montre chaque filtre ajouté ainsi, par exemple « De :
olivia@example.com », « Mois : mars 2024 » ou « Libellé : Projets ». Cliquez sur la croix d'une
puce pour retirer ce filtre et élargir de nouveau la recherche. Vous pouvez empiler plusieurs
filtres, un expéditeur et un mois par exemple, et les retirer dans n'importe quel ordre. Quand vous
retirez une puce au clavier, le focus passe à la puce suivante, si bien que vous pouvez en retirer
plusieurs à la suite.

<!-- screenshot: filters-panel.png -->

## Quelles statistiques un agent IA ou un script peut-il obtenir ?

L'outil MCP `get_statistics` et la commande `--stats` comptent les messages d'une requête selon un
critère. Ils renvoient d'abord les groupes les plus gros. Les mois et les jours de la semaine
suivent au contraire l'ordre du calendrier.

| `group_by` | Regroupe les messages par |
|---|---|
| `sender` | Adresse de l'expéditeur, en minuscules |
| `domain` | Domaine de l'adresse de l'expéditeur, comme `example.com` |
| `month` | Mois de la date, écrit `YYYY-MM` et compté dans le fuseau horaire de l'ordinateur |
| `label` | Libellé Gmail |
| `weekday` | Jour de la semaine, de `1` pour lundi à `7` pour dimanche, dans le même fuseau |

La réponse contient le nombre total de messages trouvés, `total`, et une liste `buckets` dont
chaque élément porte une clé `key` et un compte `count`. Le paramètre `limit` fixe le nombre de
groupes. Il accepte de 1 à 100 et vaut 20 par défaut. Pour les mois, les groupes sont les mois les
plus récents qui ont des messages. Un message qui porte plusieurs libellés compte une fois dans
chacun, donc la somme des libellés peut dépasser le total. Un message sans date ne compte dans
aucun mois et aucun jour.

```sh
mbox-viewer --stats "All mail" 'after:2024/01/01' --group-by domain
```

La [Référence des outils](/docs/mcp/tools) liste chaque paramètre de `get_statistics`, et la page
[Ligne de commande](/docs/about/command-line) décrit la sortie de `--stats`.

## À quoi servent les filtres ?

- Trouver qui vous envoie le plus de lettres d'information, avec la requête
  `label:"Category Promotions"` et la partie **Principaux expéditeurs** du panneau.
- Repérer les mois chargés d'un projet, avec une requête comme `atlas` et la bande des **Mois**.
- Vérifier quels libellés touche une recherche avant de l'enregistrer comme
  [dossier virtuel](/docs/search/save-a-search-as-a-folder).
- Laisser un agent répondre à « qui m'écrit le plus au sujet des factures ? » avec
  `get_statistics`. Il évite ainsi de lire des centaines de messages.
