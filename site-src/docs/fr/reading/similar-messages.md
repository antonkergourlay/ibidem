---
title: Messages similaires
description: Le volet de lecture liste les messages proches de celui que vous lisez, d'après les mots de son objet, de son corps et de ses pièces jointes.
section: reading
order: 5
updated: 2026-12-03
published: 2026-12-02
related:
  - reading/reading-pane
  - reading/threads
  - search/attachments-content
  - mcp/tools
screenshots:
  - file: similar-messages.png
    alt: >-
      Le volet de lecture (interface en anglais) affiche le rapport du troisième trimestre envoyé
      par Michael Chen. Sous son corps, la section Conversation liste trois messages et la section
      Similar messages liste cinq messages d'autres conversations.
    caption: >-
      La section Messages similaires liste un message par conversation avec son expéditeur, son
      objet et sa date. Un clic sur l'un d'eux l'ouvre.
faq:
  - q: Comment trouver les messages proches de celui que je lis ?
    a: >-
      Ouvrez le message et faites défiler jusqu'à la section **Messages similaires**, qui suit son
      corps.
      La section liste les messages dont les mots sont les plus proches, et un clic sur l'un d'eux
      l'ouvre.
  - q: Comment Mbox Viewer décide-t-il que deux messages se ressemblent ?
    a: >-
      Il compare les mots marquants de l'objet, du corps, des noms des pièces jointes et de leur
      texte avec le reste de la boîte mail. Les messages qui partagent le plus de ces mots arrivent en tête. Quand le
      modèle de recherche IA est installé, l'application compare aussi le sujet des
      messages.
  - q: Pourquoi les copies du message manquent-elles dans la liste ?
    a: >-
      La liste écarte le message lui-même, les autres messages de sa conversation et ses copies
      qui portent le même Message-ID, pour que les résultats apportent du nouveau. La section
      **Conversation** liste déjà les réponses du fil.
  - q: Combien de messages similaires l'application affiche-t-elle ?
    a: >-
      Le volet de lecture affiche les cinq messages les plus proches, et le plus proche vient en
      tête. Il garde un message par conversation. Un agent IA peut en demander jusqu'à 50 avec l'outil MCP `search_similar`.
  - q: Pourquoi n'y a-t-il pas de section Messages similaires sous un message ?
    a: >-
      L'application masque la section quand aucun autre message n'est assez proche. Le message est
      trop court ou emploie des mots absents du reste de la boîte mail. Un message
      qui ne contient qu'une image ou une réponse d'une ligne n'a souvent aucun voisin proche.
  - q: La liste dépend-elle de ma recherche en cours ?
    a: >-
      Non. L'application compare le message à toute la boîte mail, quelle que soit la requête de la
      barre de recherche. Seule la boîte mail du message ouvert est parcourue.
  - q: Les résultats sont-ils triés par date ?
    a: >-
      Non. Le message le plus proche arrive en premier. La date figure sur chaque ligne pour
      situer chaque message dans le temps.
  - q: Puis-je obtenir les messages similaires en ligne de commande ?
    a: >-
      Oui. `mbox-viewer --similar <mailbox> <id>` affiche les messages proches d'un message, et
      `--json` les donne en JSON. La ligne de commande lit l'index construit par l'application.
---

La section **Messages similaires** du volet de lecture liste les messages qui ressemblent à celui
que vous lisez. Elle aide à retrouver une ancienne discussion sur le même sujet, une autre facture
du même fournisseur ou un message renvoyé sous un nouvel objet. La version 0.6.0 l'a ajoutée. La
comparaison se fait dans l'index, et l'index reste sur votre ordinateur.

## Comment voir les messages similaires ?

1. Sélectionnez un message dans la liste.
2. Dans le volet de lecture, faites défiler sous le corps jusqu'à la section **Messages
   similaires**.
3. La section liste les messages les plus proches avec leur expéditeur, leur objet et leur date.
   Cliquez sur l'un d'eux pour l'ouvrir.

La section montre un message par conversation, le plus proche, pour qu'un long fil ne remplisse pas
la liste. Ouvrez ce message pour voir le reste de sa conversation.

<!-- screenshot: similar-messages.png -->

La section fonctionne comme la section **Conversation** décrite dans
[Conversations et fils de discussion](/docs/reading/threads). Le message ouvert depuis la liste
devient le message sélectionné, et ses propres messages similaires remplacent la liste.

## Comment l'application les trouve-t-elle ?

L'application choisit les mots qui caractérisent le mieux le message. Elle les prend dans l'objet,
le corps, les noms des pièces jointes et le texte des pièces jointes, et garde ceux qui sont fréquents dans ce message et rares
dans le reste de la boîte mail. Elle lance ensuite une recherche avec ces mots et classe les
résultats par pertinence. Les mots courants comme « bonjour » ou « merci » ne pèsent presque rien.
Un nom de projet ou un numéro de référence pèse lourd.

Trois sortes de messages sont écartées des résultats :

- le message lui-même ;
- les autres messages de la même conversation, que la section **Conversation** liste par date ;
- chaque message qui porte le même Message-ID, comme une copie classée sous un autre libellé Gmail.

## Qu'est-ce qui change avec le modèle de recherche IA ?

Quand le [modèle de recherche IA](/docs/search/ai-search) est installé et que le
message affiché est préparé, l'application construit une seconde liste. Elle y réunit les messages
dont le sujet est le plus proche du message affiché, même s'ils partagent peu de mots avec lui.
L'application fusionne les deux listes par fusion des rangs réciproques, si bien qu'un message
placé haut dans les deux listes arrive en tête. Les mêmes messages sont écartés, et le modèle
tourne sur votre ordinateur. Quand le modèle est absent, la section ne compare que des mots.

## Pourquoi la section manque-t-elle ?

L'application masque la section **Messages similaires** quand aucun autre message n'est assez
proche, ce qui arrive quand le message offre trop peu de mots marquants. C'est le cas d'un message qui ne contient qu'une image, d'une réponse d'une ligne
ou d'un texte dont les mots n'apparaissent nulle part ailleurs dans la boîte mail. Cherchez plutôt
un mot du message, ou servez-vous du [panneau Filtres](/docs/search/statistics-and-filters)
pour regarder le même expéditeur ou le même mois.

## Un agent IA peut-il trouver des messages similaires ?

Oui. L'outil MCP `search_similar` prend une boîte mail et un identifiant de message, et renvoie les
messages similaires sous forme de résultats de recherche. Il en renvoie 10 par défaut et 50 au plus. La ligne de
commande donne la même liste avec `mbox-viewer --similar <mailbox> <id>`. La
[Référence des outils](/docs/mcp/tools) donne les paramètres.
