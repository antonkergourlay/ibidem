---
title: Dates, tailles et pièces jointes
description: Mbox Viewer filtre les messages par date, par âge, par taille et par pièce jointe. Cette page donne les formats et les unités que chaque opérateur accepte.
section: search
order: 3
updated: 2026-12-02
related:
  - search/operators
  - search/search-basics
  - search/save-a-search-as-a-folder
faq:
  - q: Comment trouver les messages d'une seule journée ?
    a: >-
      Associez `after:` au jour voulu et `before:` au lendemain. La requête
      `after:2026/03/12 before:2026/03/13` renvoie les messages du 12 mars 2026. `after:` inclut sa
      date et `before:` exclut la sienne, si bien que la paire couvre exactement le 12 mars.
  - q: La date 12/03/2024 désigne-t-elle le 12 mars ou le 3 décembre ?
    a: >-
      Elle désigne le 12 mars 2024. Quand l'année vient en dernier, Mbox Viewer lit le jour avant
      le mois. Écrivez `2024/03/12` pour lever toute ambiguïté.
  - q: Quel fuseau horaire les recherches par date utilisent-elles ?
    a: >-
      Elles utilisent le fuseau horaire de votre ordinateur. `after:2026/03/12` commence le 12 mars
      à minuit en heure locale. L'application applique le décalage d'été ou d'hiver en vigueur à
      cette date.
  - q: Combien dure un mois pour newer_than et older_than ?
    a: >-
      Un mois compte 30 jours et une année 365 jours. `older_than:1m` trouve les messages envoyés
      il y a plus de 30 fois 24 heures. Gmail compte de la même façon.
  - q: Peut-on chercher les messages de plus de 1,5 Mo ?
    a: >-
      Oui, mais la requête exige un nombre entier. Tapez `larger:1536K`, car `larger:1.5M` est
      refusé avec un avertissement. Le formulaire **Recherche avancée** convertit 1,5 **Mo** en
      `larger:1536K` à votre place.
  - q: Une taille de 1M vaut-elle 1 000 000 octets ?
    a: >-
      Non. `K`, `M` et `G` sont des puissances de 1024. `1M` correspond donc à 1 048 576 octets. Un
      nombre sans unité compte des octets.
  - q: Pourquoi un message pèse-t-il plus lourd que ses pièces jointes ?
    a: >-
      La taille compte le message entier tel qu'il est stocké dans le fichier mbox. Elle inclut les
      en-têtes, le texte et les pièces jointes sous leur forme encodée, qui occupe plus de place
      que les fichiers d'origine.
  - q: Pourquoi has:attachment ignore-t-il certains messages avec des images ?
    a: >-
      Une image affichée dans le corps HTML ne compte pas comme une pièce jointe. Tous les autres
      fichiers joints comptent. Cela vaut aussi pour une partie marquée « inline » que le corps
      n'affiche pas.
  - q: Comment trouver tous les PDF de mon archive ?
    a: >-
      Tapez `filename:pdf`. L'opérateur reconnaît l'extension et chaque mot du nom d'une pièce
      jointe, donc `filename:facture` trouve aussi « Facture-2024.pdf ».
---

Mbox Viewer filtre les messages par date, par âge, par taille et par pièce jointe grâce à huit
opérateurs. Les dates suivent le fuseau horaire de votre ordinateur. `after:` inclut sa date et
`before:` l'exclut. Les tailles s'écrivent avec `K`, `M` et `G` en puissances de 1024 et doivent
être des nombres entiers. Chaque filtre de cette page se combine avec des mots et d'autres
opérateurs. La requête `from:sophie has:attachment after:2026/01/01` en utilise trois.

## Quels formats de date puis-je taper ?

`after:` et `before:` acceptent sept formats. Le jour et le mois prennent un ou deux chiffres et
l'année en prend quatre. Une date n'utilise qu'un seul type de séparateur.

| Format | Exemple | Sens |
|---|---|---|
| `AAAA/MM/JJ` | `after:2026/03/12` | 12 mars 2026 |
| `AAAA-MM-JJ` | `after:2026-03-12` | 12 mars 2026 |
| `JJ/MM/AAAA` | `after:12/03/2026` | 12 mars 2026 (jour en premier) |
| `JJ-MM-AAAA` | `after:12-03-2026` | 12 mars 2026 (jour en premier) |
| `AAAA/MM` | `after:2026/03` | 1er mars 2026 |
| `AAAA-MM` | `after:2026-03` | 1er mars 2026 |
| `AAAA` | `after:2026` | 1er janvier 2026 |

> Attention : comme en France, une date dont l'année vient en dernier se lit toujours en
> commençant par le jour. `03/12/2026` désigne le 3 décembre 2026 et pas le 12 mars. Mettez
> l'année en premier si vous partagez une requête avec quelqu'un habitué à l'ordre américain.

## Comment `after:` et `before:` fonctionnent-ils ensemble ?

`after:` garde les messages à partir de minuit au début de sa date. `before:` garde les messages
jusqu'à minuit au début de sa date, et ce jour-là est exclu. Minuit s'entend à l'heure locale de
votre ordinateur.

| Pour trouver | Tapez |
|---|---|
| une journée | `after:2026/03/12 before:2026/03/13` |
| un mois | `after:2026/03 before:2026/04` |
| une année | `after:2025 before:2026` |
| tout depuis une date | `after:2026/01/01` |
| tout avant une date | `before:2020` |

L'application prend la date d'un message dans son en-tête `Date`. Si cet en-tête manque ou est
illisible, elle utilise la date de la ligne `From ` qui ouvre chaque message dans le fichier mbox.

## Comment chercher selon l'âge d'un message ?

`newer_than:` et `older_than:` comptent à rebours à partir de l'heure actuelle. La valeur est un
nombre entier suivi d'une unité. L'unité s'écrit indifféremment en minuscule ou en majuscule.

| Unité | Durée | Exemple |
|---|---|---|
| `d` | 1 jour (24 heures) | `newer_than:7d` |
| `w` | 7 jours | `newer_than:2w` |
| `m` | 30 jours | `older_than:6m` |
| `y` | 365 jours | `older_than:3y` |

`newer_than:7d` garde les messages envoyés dans les 168 dernières heures. Le décompte part de
l'heure actuelle et ne commence pas à minuit. Une archive exportée il y a des années peut ne rien
renvoyer pour `newer_than:`, car l'âge se mesure à partir d'aujourd'hui.

## Comment filtrer par taille ?

`larger:` garde les messages strictement plus gros que la valeur. `smaller:` garde ceux qui sont
strictement plus petits. La taille couvre le message entier tel qu'il est stocké dans le fichier
mbox. Elle inclut les en-têtes et les pièces jointes encodées.

| Valeur | Octets |
|---|---|
| `500` | 500 |
| `500K` | 512 000 |
| `2M` | 2 097 152 |
| `1G` | 1 073 741 824 |

Les unités ignorent la casse, et un `B` ou un `o` final est accepté : `10MB` et `10Mo` valent
donc `10M`. La valeur doit être un nombre entier. `larger:1.5M` déclenche un avertissement
(Taille invalide pour larger : « 1.5M ») et le filtre est ignoré. Dans le formulaire
**Recherche avancée**, choisissez **supérieure à** ou **inférieure à**, puis **Mo**, **Ko** ou
**octets**. Le formulaire convertit lui-même une valeur décimale : 1,5 **Mo** devient
`larger:1536K`.

L'application affiche la taille de chaque message à côté de sa date dans la liste. Un message de
plus de 64 Mio n'est indexé que sur ses 64 premiers Mio, mais sa taille réelle reste utilisée par
`larger:` et `smaller:`.

## Comment trouver les messages avec pièces jointes ?

`has:attachment` garde les messages qui portent au moins une pièce jointe. `-has:attachment` garde
tous les autres. Dans la liste, un trombone signale ces messages.

Une image affichée dans le corps HTML n'est pas une pièce jointe pour la recherche. L'application
ne la compte que si le corps n'y fait pas référence. Toutes les autres parties de type fichier
comptent. Cela vaut aussi pour une partie marquée « inline » que le corps n'affiche pas.

## Comment chercher dans les noms des pièces jointes ?

`filename:` cherche dans les noms des pièces jointes. L'application indexe le nom complet et
chaque mot qu'il contient. Tout caractère qui n'est ni une lettre ni un chiffre sépare deux mots.

| Requête | Trouve une pièce jointe nommée |
|---|---|
| `filename:pdf` | `Facture-2024.pdf`, `scan.PDF` |
| `filename:facture` | `Facture-2024.pdf`, `facture_mars.xlsx` |
| `filename:2024` | `Facture-2024.pdf` |
| `filename:factur*` | `Facture-2024.pdf`, `facturation.docx` |

Une recherche par mots simples regarde aussi dans les noms des pièces jointes. Utilisez
`filename:` quand le mot trouverait sinon trop d'objets et de corps de messages.

## Peut-on mélanger ces filtres dans une requête ?

Oui. Chaque opérateur de cette page se combine avec les autres et avec des mots simples.

- `has:attachment larger:5M older_than:1y` liste les messages de plus de 5 Mio avec pièce jointe datant de plus d'un an.
- `from:brightline filename:pdf after:2026` trouve les PDF de cette année envoyés par un
  expéditeur.
- `{filename:jpg filename:png} -in:sent` trouve les images reçues.

La page [Enregistrer une recherche dans un dossier](/docs/search/save-a-search-as-a-folder)
explique comment garder un tel résultat dans un dossier virtuel.
