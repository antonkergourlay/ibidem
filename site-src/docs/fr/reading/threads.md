---
title: Conversations et fils de discussion
description: Mbox Viewer regroupe les messages en conversations et les affiche dans le volet de lecture. L'opérateur thread permet de chercher un seul fil.
section: reading
order: 3
updated: 2026-12-02
related:
  - reading/reading-pane
  - reading/addresses-and-links
  - mcp/claude-desktop
  - reading/similar-messages
screenshots:
  - file: reading-pane.png
    alt: >-
      Volet de lecture de Mbox Viewer (interface en anglais) avec un message et, sous son corps,
      une section Conversation (2 messages) qui liste le message d'origine et sa réponse
    caption: >-
      La section Conversation liste tous les messages du fil par date et met en évidence celui que
      vous lisez.
faq:
  - q: Mbox Viewer regroupe-t-il les messages en conversations ?
    a: >-
      Oui, et c'est le volet de lecture qui les regroupe. La liste garde une ligne par message. Le
      volet de lecture affiche les autres messages du même fil sous le corps. Cette section s'intitule « Conversation (N messages) ».
  - q: Pourquoi la section Conversation n'apparaît-elle pas ?
    a: >-
      La section n'apparaît que si le fil compte au moins deux messages dans la boîte mail. Un
      message sans réponse et sans message antérieur dans le même fichier mbox n'a pas de section
      Conversation.
  - q: Dans quel ordre les messages d'une conversation sont-ils listés ?
    a: >-
      Ils sont listés du plus ancien au plus récent. Le message que vous lisez est mis en évidence
      dans la liste.
  - q: Comment Mbox Viewer décide-t-il que deux messages font partie du même fil ?
    a: >-
      Mbox Viewer utilise l'en-tête de fil Gmail `X-GM-THRID` quand le message en a un. Sinon, il cherche dans l'ordre la première
      entrée de `References`, `In-Reply-To` et le `Message-ID` du message lui-même. L'objet ne compte pas.
  - q: Une conversation peut-elle réunir plusieurs fichiers mbox ?
    a: >-
      Non. Chaque boîte mail a son propre index, et un fil ne contient donc que des messages du même
      fichier mbox. Une réponse rangée dans une autre archive n'apparaît pas dans la section
      Conversation.
  - q: Combien de messages une conversation peut-elle afficher ?
    a: >-
      Le volet de lecture affiche jusqu'à 200 messages d'un fil. Au-delà, il montre les 200 messages
      les plus anciens.
  - q: Comment rechercher tous les messages d'un fil ?
    a: >-
      Utilisez l'opérateur `thread:` suivi de l'identifiant du fil. Un fil Gmail donne une requête
      comme `thread:1784394528463917153`. Vous trouverez l'identifiant dans l'en-tête `X-GM-THRID`
      ou `References` en cliquant sur **Afficher la source**.
  - q: Pourquoi deux réponses avec le même objet sont-elles dans des conversations différentes ?
    a: >-
      Mbox Viewer regroupe les messages d'après leurs en-têtes et ignore l'objet. Si le logiciel de
      messagerie n'a écrit ni `References` ni `In-Reply-To`, la réponse ouvre un nouveau fil.
  - q: Un agent IA peut-il lire une conversation entière ?
    a: >-
      Oui. L'outil MCP `get_thread` renvoie les messages d'un fil autour d'un message donné. Il en
      renvoie 10 par défaut et 50 au plus. Le texte de chaque message est coupé à 2 000 caractères
      et la réponse entière ne dépasse pas 40 000 caractères.
---

Mbox Viewer garde une ligne par message dans la liste et affiche la conversation dans le volet de
lecture. Quand le message ouvert appartient à un fil d'au moins deux messages, une section
intitulée « Conversation (N messages) » apparaît sous le corps. Elle liste tous les messages du fil
du plus ancien au plus récent, et un clic sur l'un d'eux l'ouvre.

<!-- screenshot: reading-pane.png -->

## Où voir le reste d'une conversation ?

Ouvrez un message et faites défiler le volet de lecture jusqu'en bas. La section **Conversation**
donne trois informations pour chaque message du fil.

| Colonne | Contenu |
|---|---|
| Expéditeur | Le nom ou l'adresse de l'expéditeur. Le texte « (expéditeur inconnu) » remplace un expéditeur absent. |
| Aperçu | Les premiers mots du corps. |
| Date | Une date courte. Survolez-la pour lire la date et l'heure complètes. |

Le message que vous lisez est mis en évidence. Cliquez sur une autre ligne pour ouvrir ce message
dans le même volet. Un bouton **Copier** apparaît à côté de chaque expéditeur quand vous survolez
la ligne, et il copie l'adresse de l'expéditeur. La page
[Copier les adresses et ouvrir les liens](/docs/reading/addresses-and-links) décrit ce bouton.

La section Conversation ne tient pas compte de la recherche en cours et liste toujours le fil
entier. Les messages que la recherche écarte de la liste y figurent quand même.

## Comment Mbox Viewer construit-il un fil ?

Mbox Viewer calcule un identifiant de fil pour chaque message au moment de l'indexation. Il retient
le premier des en-têtes suivants que le message possède.

1. `X-GM-THRID` contient l'identifiant de fil Gmail. Google Takeout l'écrit dans chaque message.
2. La première entrée de `References` est en général le `Message-ID` du premier message de la
   conversation.
3. `In-Reply-To` contient le `Message-ID` du message auquel on répond.
4. Le `Message-ID` du message lui-même vient en dernier.

Un message qui n'a aucun de ces en-têtes forme un fil à lui seul. Mbox Viewer compare les
identifiants sans les chevrons et sans tenir compte de la casse. Les messages qui partagent le même
identifiant appartiennent à la même conversation.

| Origine du fichier mbox | Regroupement des fils |
|---|---|
| Gmail (Google Takeout) | Les fils suivent `X-GM-THRID`, si bien que les conversations sont les mêmes que dans Gmail. |
| Thunderbird, Apple Mail et autres logiciels | Les fils suivent `References`, `In-Reply-To` et `Message-ID`. |

> Remarque : Mbox Viewer ne regroupe pas les messages par objet. Deux messages intitulés
> `Re: Budget` forment des conversations distinctes si leurs en-têtes ne les relient pas. Une
> réponse écrite par un logiciel qui supprime les en-têtes `References` et `In-Reply-To` ouvre un
> nouveau fil.

## Quelles sont les limites d'une conversation ?

- Le volet de lecture affiche jusqu'à 200 messages d'un fil. Les fils plus longs montrent leurs
  200 messages les plus anciens.
- Un fil ne contient que des messages de la même boîte mail, car chaque fichier mbox a son propre
  index.
- La liste des messages ne replie pas les conversations. Chaque message garde sa propre ligne, ses
  propres tags et ses propres dossiers virtuels.

## Comment rechercher un seul fil ?

L'opérateur `thread:` trouve tous les messages dont l'identifiant de fil correspond à la valeur
indiquée.

1. Ouvrez un message de la conversation et cliquez sur **Afficher la source**.
2. Dans un export Gmail, repérez l'en-tête `X-GM-THRID`. Dans les autres exports, repérez la
   première entrée de `References` ou le `Message-ID` du premier message.
3. Recherchez `thread:` suivi de cette valeur.

| Exemple | Ce qu'il trouve |
|---|---|
| `thread:1784394528463917153` | Les messages d'un fil Gmail |
| `thread:"abc123@mail.example.com"` | Les messages dont le fil commence par ce `Message-ID` |
| `thread:1784394528463917153 has:attachment` | Les messages de ce fil qui ont une pièce jointe |

L'opérateur se combine avec tous les autres. La liste des résultats affiche alors le fil avec le
tri habituel. Vous pouvez enregistrer ces résultats dans un dossier virtuel avec **Enregistrer
dans un dossier**. Vous pouvez aussi sélectionner les messages chargés avec `⌘A` ou `Ctrl+A`, puis
appuyer sur `t` pour leur appliquer des tags.

## Un agent IA peut-il lire une conversation ?

Oui. Un agent connecté par le serveur MCP peut appeler `get_thread` avec l'identifiant de n'importe
quel message du fil. L'outil retourne par ordre de date une fenêtre du fil autour de ce message.
Cette fenêtre contient 10 messages par défaut et 50 au plus. Le texte de chaque message est coupé
à 2 000 caractères et la réponse entière ne dépasse pas 40 000 caractères. Pour connecter un agent,
consultez [Configurer Claude Desktop](/docs/mcp/claude-desktop).
