---
title: Recherche IA
description: La recherche IA retrouve les messages sur un sujet sans les mots exacts, en français et en anglais, avec un modèle local facultatif de 149 Mo.
section: search
order: 9
updated: 2026-12-07
published: 2026-12-03
related:
  - search/search-basics
  - reading/similar-messages
  - about/privacy
  - settings/reference
  - mcp/tools
  - about/command-line
  - command-line/settings-and-ai-model
screenshots:
  - file: ai-search-dialog.png
    alt: >-
      La fenêtre qui propose d'activer la recherche IA avec un modèle local (interface en anglais),
      au-dessus de la liste des messages, avec un dessin qui relie la requête March invoice à trois messages, trois
      exemples de requêtes, la taille du téléchargement de 149 Mo, une note sur le serveur MCP et
      les boutons Never, Not now et Install
    caption: >-
      La fenêtre propose le modèle dès que votre première boîte mail est prête. Elle montre des
      exemples de ce que trouve la recherche IA et la taille du téléchargement.
faq:
  - q: Faut-il le modèle pour utiliser Mbox Viewer ?
    a: >-
      Non. Toutes les fonctions marchent sans lui, et la recherche par mots-clés reste identique.
      Le modèle ajoute seulement la recherche IA et de meilleurs messages similaires.
  - q: Quelle est la taille du téléchargement ?
    a: >-
      Le téléchargement fait 149 Mo et comprend deux fichiers. L'application stocke aussi environ
      28 Mo de données préparées pour 100 000 messages, dans le dossier d'index de chaque boîte.
  - q: La recherche IA envoie-t-elle mon courrier sur Internet ?
    a: >-
      Non. Le modèle tourne sur votre ordinateur, et vos messages n'en sortent jamais. Le
      téléchargement du modèle n'envoie rien sur votre courrier, et la page
      [Confidentialité](/docs/about/privacy) liste chaque connexion que l'application peut
      établir.
  - q: D'où vient le modèle ?
    a: >-
      Il vient de Hugging Face. Le modèle est potion-multilingual-128M de The Minish Lab, publié
      sous licence MIT, et l'application en télécharge une copie int8 quatre fois plus petite. Elle
      vérifie chaque fichier avec une somme SHA-256 inscrite dans son code avant d'installer quoi
      que ce soit.
  - q: Puis-je chercher en français et trouver des messages en anglais ?
    a: >-
      Oui. Le modèle rapproche les textes français et anglais qui parlent du même sujet, si bien
      qu'une requête dans une langue trouve des messages dans l'autre. Le modèle couvre une
      centaine de langues, et l'application est testée en français et en anglais.
  - q: Pourquoi un résultat porte-t-il le badge Par le sens ?
    a: >-
      Le badge signale un message qui ne contient pas vos mots au sens de la recherche par
      mots-clés. L'application l'a trouvé parce que son sujet est proche de votre requête.
  - q: Les opérateurs comme from ou after marchent-ils encore avec la recherche IA activée ?
    a: >-
      Oui. Les opérateurs, les exclusions et les mots placés sous un opérateur filtrent toujours
      les résultats. Seuls les mots libres de la requête sont comparés par le sens.
  - q: Comment supprimer le modèle ?
    a: >-
      Ouvrez les **Paramètres**, allez dans l'onglet **Recherche IA** et cliquez sur **Supprimer le
      modèle…**. L'application efface le modèle et les données préparées de chaque boîte, et le
      bouton **Recherche IA** propose de nouveau l'installation. La fenêtre du démarrage ne propose plus le
      modèle.
  - q: Pourquoi l'application ne trouve-t-elle pas un message que je sais présent ?
    a: >-
      Le modèle compare des sujets et peut manquer une reformulation qui ne partage aucune notion
      avec votre requête. Désactivez **Recherche IA** et cherchez un mot que contient le message, ou
      ajoutez un synonyme.
  - q: Comment empêcher la fenêtre du démarrage de revenir ?
    a: >-
      Cliquez sur **Jamais** dans la fenêtre, ou décochez **Proposer l'installation au démarrage**
      dans les Paramètres. **Plus tard** masque la fenêtre pendant 7 jours. Après la suppression
      du modèle, la fenêtre ne revient plus tant que vous ne recochez pas la case.
  - q: Un agent IA peut-il chercher par le sens ?
    a: >-
      Oui, dès que le modèle est installé dans l'application. Les outils MCP `search_messages` et
      `search_all_mailboxes` acceptent `mode`, et le serveur ne télécharge jamais rien lui-même.
  - q: Pouvez-vous donner un exemple ?
    a: >-
      Oui. Avec **Recherche IA** activé, la requête `facture de mars` trouve aussi un message
      intitulé « March invoice » et un autre intitulé « Votre règlement du 03/2026 », alors
      qu'aucun des deux ne contient les mots tapés. La section [Exemples](#exemples) en donne
      quatre autres.
  - q: Puis-je installer le modèle depuis un terminal ?
    a: >-
      Oui. Fermez l'application, puis lancez `mbox-viewer --install-model`. L'option
      `--allow-fallback` accepte d'avance le téléchargement plus lourd depuis le serveur de secours,
      `--model-status` indique si le modèle est installé et `--uninstall-model --yes` le supprime.
      La page [Gérer les réglages et le modèle IA depuis un
      terminal](/docs/command-line/settings-and-ai-model) donne les détails.
---

La recherche IA retrouve les messages qui parlent d'un sujet, même quand ils ne contiennent pas
les mots que vous tapez. Elle cherche par le sens et fonctionne en français comme en anglais. Une
recherche sur `vol annulé` peut trouver « Votre voyage à Lisbonne n'aura pas lieu », et une
requête en français comme `facture impayée` peut trouver une relance en anglais au sujet d'une
facture non réglée. Elle demande un petit modèle de langue, téléchargé une seule fois à votre
demande, qui tourne sur votre ordinateur. Dans Mbox Viewer {{version}}, ce modèle est facultatif :
l'application fonctionne exactement comme avant tant que vous ne l'installez pas.

## Qu'apporte la recherche IA ?

La recherche par mots-clés trouve les messages qui contiennent vos mots. La recherche IA
transforme chaque message et chaque requête en une suite de nombres qui décrit son sujet, puis
cherche les messages dont le sujet est le plus proche de la requête. Elle ajoute trois choses à
l'application.

- Le bouton **Recherche IA** de la barre de recherche trouve les messages qui traitent du même sujet que
  votre requête. La requête et les messages peuvent être en français comme en anglais.
- La section **Messages similaires** du volet de lecture trouve les messages qui traitent du même
  sujet que le message affiché, même s'ils emploient d'autres mots.
- Un agent IA et la ligne de commande peuvent demander le même type de recherche avec un réglage
  `mode`.

Le modèle est potion-multilingual-128M de The Minish Lab. Il couvre une centaine de langues et est
publié sous licence MIT. Son vocabulaire vient de BAAI/bge-m3, qui est lui aussi publié sous licence MIT.

## Exemples

Chaque ligne ci-dessous montre une requête tapée avec **Recherche IA** activé, puis l'objet de
messages qu'elle trouve aussi. Aucun de ces objets ne contient les mots de la requête, et certains
sont dans l'autre langue.

- `facture de mars` trouve « March invoice », « Invoice for March services » et « Votre règlement
  du 03/2026 ».
- `problème de connexion wifi` trouve « Can't connect to the network », « Le routeur ne répond
  plus » et « Box en panne depuis hier ».
- `rendez-vous chez le dentiste` trouve « Dental appointment confirmation » et « Rappel :
  consultation du 12 mai ».
- `réservation d'hôtel à Lisbonne` trouve « Your booking confirmation, Lisbon » et « Confirmation
  de séjour ».
- `remboursement en retard` trouve « Refund status » et « Votre avoir sera crédité sous 10 jours ».

Les mots exacts restent en tête : un numéro de commande ou une adresse se retrouvent comme avant.
La fenêtre du démarrage montre les trois premiers exemples sous le titre « Vous tapez / il trouve
aussi ».

## Ce qu'elle ne fait pas

La recherche IA compare le sujet de votre requête avec le sujet de chaque message. Elle ne lit pas
la requête comme le ferait une personne, si bien que certaines requêtes marchent mieux en
mots-clés.

- Elle ne comprend pas la négation. Une requête comme `messages sans facture` trouve des messages
  qui parlent de factures, car le mot « sans » change à peine le sujet. Utilisez plutôt un
  opérateur précédé d'un signe moins : `-facture` écarte les messages qui contiennent ce mot.
- Elle ne cherche pas les identifiants exacts. Un numéro de commande comme `A-48213` ou une adresse
  e-mail porte peu de sens, et la recherche par mots-clés est le bon outil pour les retrouver. Avec
  **Recherche IA** activé, le classement hybride garde les correspondances exactes en tête.
- Elle ignore l'ordre des mots. « Olivia a payé Noah » et « Noah a payé Olivia » se ressemblent
  pour le modèle.
- Une requête courte faite d'un seul mot courant, comme `réunion` ou `information`, lui donne peu
  de matière. Décrivez plutôt le sujet en quelques mots. Par exemple, tapez `réunion budget
  déplacée à vendredi`.

## Deux façons d'utiliser l'IA

Mbox Viewer propose deux façons distinctes d'utiliser l'IA avec votre courrier. Elles diffèrent par
l'endroit où va votre courrier.

| | Recherche IA | Serveur MCP |
|---|---|---|
| Ce qu'elle fait | Elle retrouve les messages sur un sujet quand vous cherchez dans l'application. | Il permet à un agent IA externe de rechercher et de lire les boîtes mail que vous choisissez. |
| Où elle tourne | Un modèle local tourne sur cet ordinateur et fonctionne hors connexion après son téléchargement. | L'agent tourne dans Claude Desktop, Claude Code ou un autre client MCP. |
| Où va votre courrier | Votre courrier reste sur cet ordinateur. | Ce que l'agent lit est transmis à son fournisseur de modèle (Anthropic pour Claude, ou un autre). |
| Comment l'activer | Installez le modèle, puis cliquez sur **Recherche IA** dans la barre de recherche. | Activez le serveur MCP dans les **Paramètres**. |

La fenêtre qui propose le modèle présente la seconde option en ces termes.

> Pour laisser un agent IA externe lire votre courrier (Claude Desktop, Claude Code ou un autre
> client MCP), activez le serveur MCP dans les Paramètres. Ce que cet agent lit est transmis à son
> fournisseur de modèle (Anthropic pour Claude, ou un autre), contrairement à la recherche IA, qui
> reste sur cet ordinateur.

Dans la fenêtre, **Paramètres** est un bouton. Il ferme la fenêtre et ouvre les Paramètres sur la
section du serveur MCP. La [présentation du serveur MCP](/docs/mcp/overview) explique comment
connecter un agent et quelles boîtes mail il peut lire.

## Comment installer le modèle ?

Mbox Viewer propose le modèle dans une fenêtre une fois par démarrage, quand au moins une boîte
mail est ouverte. Lors de votre première utilisation, la fenêtre apparaît dès que votre première
boîte mail est prête. Voici son texte.

> **Activer la recherche IA avec un modèle local ?**
>
> Mbox Viewer pourra alors retrouver les messages qui parlent d'un sujet même s'ils ne contiennent
> pas les mots que vous tapez, en français comme en anglais, et proposer des messages similaires
> plus pertinents.
>
> **Vous tapez / il trouve aussi**
>
> - `facture de mars` trouve « March invoice », « Invoice for March services » et « Votre
>   règlement du 03/2026 ».
> - `problème de connexion wifi` trouve « Can't connect to the network », « Le routeur ne répond
>   plus » et « Box en panne depuis hier ».
> - `rendez-vous chez le dentiste` trouve « Dental appointment confirmation » et « Rappel :
>   consultation du 12 mai ».
>
> Les mots exacts restent en tête : un numéro de commande ou une adresse se retrouvent comme avant.
>
> Il faut pour cela un téléchargement unique de 149 Mo. Le modèle est enregistré dans le dossier de
> données de l'application sur cet ordinateur, et vous pouvez le supprimer à tout moment dans les
> Paramètres.
>
> Après ce téléchargement, le modèle fonctionne hors connexion, et la recherche IA n'envoie rien
> sur Internet.
>
> Pour laisser un agent IA externe lire votre courrier (Claude Desktop, Claude Code ou un autre
> client MCP), activez le serveur MCP dans les Paramètres. Ce que cet agent lit est transmis à son
> fournisseur de modèle (Anthropic pour Claude, ou un autre), contrairement à la recherche IA, qui
> reste sur cet ordinateur.

Au-dessus des exemples, un petit dessin relie la requête `facture de mars` aux trois messages
qu'elle trouve. Les exemples et le paragraphe sur le serveur MCP restent dans la fenêtre pendant le
téléchargement.

<!-- screenshot: ai-search-dialog.png -->

La fenêtre offre trois boutons.

| Bouton | Effet |
|---|---|
| **Installer** | Le téléchargement démarre, et la fenêtre affiche sa progression. Vous pouvez fermer la fenêtre, et le téléchargement continue en arrière-plan. |
| **Plus tard** | La fenêtre se ferme et revient dans 7 jours. |
| **Jamais** | La fenêtre ne revient plus. Vous pouvez toujours installer le modèle depuis les Paramètres. |

Le bouton **Recherche IA** de la barre de recherche ouvre la même fenêtre à tout moment tant que le
modèle n'est pas installé. Sans le modèle, le bouton a un contour en pointillés, et son info-bulle
indique « Recherche IA : installer le modèle local (149 Mo, une fois) ». Pendant le
téléchargement, un trait fin sous son libellé montre la progression, et un clic ouvre la fenêtre
avec la progression et **Annuler**.

Vous pouvez aussi installer le modèle à tout moment depuis les Paramètres.

1. Cliquez sur le bouton en forme d'engrenage de la barre du haut pour ouvrir les **Paramètres**.
2. Dans l'onglet **Recherche IA**, cliquez sur **Installer**.
3. Attendez que l'état indique « Installé ». La section affiche la progression du
   téléchargement, et **Annuler** l'arrête.

Un téléchargement annulé ou interrompu reprend là où il s'était arrêté au prochain clic sur
**Installer**. Quand le modèle est installé, l'application prépare vos boîtes mail en
arrière-plan. Les sections suivantes décrivent cette étape.

## Que télécharge l'application, et depuis où ?

L'application télécharge deux fichiers depuis Hugging Face en HTTPS. Leurs adresses désignent une
révision fixe, et leurs tailles et leurs sommes SHA-256 sont inscrites dans le code de
l'application.

| Fichier | Origine | Taille |
|---|---|---|
| `model.safetensors` | `huggingface.co/soubruno/potion-multilingual-128M-int8`, une copie int8 du modèle officiel | 130 Mo |
| `tokenizer.json` | `huggingface.co/minishlab/potion-multilingual-128M`, le dépôt officiel | 18,6 Mo |

L'application ne suit une redirection que vers `huggingface.co` et vers les serveurs de
téléchargement de Hugging Face, dont le nom se termine par `.hf.co`. Elle s'arrête dès qu'un
fichier dépasse sa taille prévue. Un fichier dont la taille ou la somme de contrôle diffère de la
valeur attendue est supprimé, et rien n'est installé. Les fichiers ne contiennent que des données :
l'application n'exécute jamais rien de ce qu'elle télécharge.

Si la copie int8 n'est plus disponible, l'application propose de télécharger le modèle d'origine à
la place. Ce téléchargement pèse 531 Mo. L'application le convertit ensuite sur votre ordinateur en un modèle
identique de 149 Mo. Elle ne lance ce téléchargement qu'après votre accord sur la nouvelle taille.

> Remarque : comme pour tout téléchargement, Hugging Face voit l'adresse IP de votre ordinateur et
> le nom des deux fichiers. La requête ne porte ni cookie, ni compte, ni rien qui concerne votre
> courrier.

## Où sont stockés le modèle et les données préparées ?

Le modèle va dans le dossier de données de l'application, où se trouvent aussi les index. Les
données préparées d'une boîte mail vont dans un fichier nommé `vectors.bin`, que l'application
range dans le dossier d'index de cette boîte.

| Élément | macOS | Windows | Linux |
|---|---|---|---|
| Modèle (149 Mo) | `~/Library/Application Support/com.mboxviewer.viewer/models/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\models\` | `~/.local/share/com.mboxviewer.viewer/models/` |
| Données préparées d'une boîte | `indexes/<id de la boîte>/vectors.bin` dans le même dossier | `indexes\<id de la boîte>\vectors.bin` dans le même dossier | `indexes/<id de la boîte>/vectors.bin` dans le même dossier |

Les données préparées occupent environ 28 Mo pour 100 000 messages. Une boîte de 500 000 messages
demande donc environ 140 Mo. Elles sont supprimées avec l'index quand vous retirez la boîte de la
liste. Le modèle occupe environ 200 Mo de mémoire pendant que l'application s'en sert, et
l'application le décharge après 5 minutes sans recherche IA ni préparation.

La page [Où sont stockées vos données](/docs/getting-started/where-your-data-lives) décrit les
autres fichiers du dossier de données.

## Comment l'application prépare-t-elle une boîte mail ?

L'application calcule un vecteur par message. Elle lit l'objet et les 2 000 premiers caractères du
corps. Elle laisse de côté les lignes citées et tout ce qui suit une ligne de signature. Le texte
des pièces jointes n'est pas utilisé.

- Une boîte ouverte après l'installation est préparée juste après son indexation.
- Une boîte indexée avant l'installation est préparée en arrière-plan. L'application prépare une
  boîte à la fois, et une recherche IA fait passer sa boîte en tête de la file.
- Une préparation interrompue reprend au démarrage suivant.
- Après une réindexation, l'application vérifie chaque message avec son vecteur et ne prépare que
  les messages qui ont changé. Tant que cette vérification n'est pas terminée, la recherche IA
  affiche son avertissement de couverture et les résultats viennent des mots-clés.

La préparation est rapide : dans les tests des développeurs, une boîte de 50 000 messages courts a
pris environ une seconde sur un Apple M1 Pro. L'onglet **Recherche IA** des Paramètres indique
combien de boîtes sont prêtes et où en est la boîte en cours de préparation. Vous
pouvez chercher pendant la préparation d'une boîte. Un avertissement sous la barre de recherche
indique alors combien de messages la recherche IA couvre déjà. Il peut par exemple afficher
« La recherche IA couvre 12 000 messages sur 50 000 pour l'instant ».

## Comment utiliser la recherche IA ?

1. Sélectionnez une boîte mail et tapez votre requête dans la barre **Rechercher dans les
   messages**.
2. Cliquez sur le bouton **Recherche IA** à droite de la barre. Il reste activé jusqu'au clic suivant.
3. Parcourez les résultats. Les messages qui contiennent vos mots viennent d'abord, et les messages
   trouvés uniquement par le sens portent le badge **Par le sens**.

Sans le modèle, un clic sur **Recherche IA** ouvre la fenêtre qui installe le modèle. Une fois le
modèle installé, le bouton active et désactive la recherche IA. Quand vous l'activez, la liste passe
au tri **Pertinence**, et vous pouvez toujours choisir **Plus récents** ou **Plus anciens**. Le
bouton garde son état jusqu'à la fermeture de l'application.

Décrivez le sujet en quelques mots, comme vous le feriez à quelqu'un. La requête marche le mieux
avec des noms et des verbes qui nomment le sujet, comme `renouvellement du contrat` ou
`delivery delay`. Les opérateurs filtrent toujours les résultats : `from:olivia réunion budget`
compare « réunion budget » par le sens et ne garde que les messages d'Olivia.

| Partie de la requête | Avec **Recherche IA** activé |
|---|---|
| Mots libres et expressions entre guillemets | Ils sont comparés par le sens et correspondent aussi comme mots-clés. |
| `from:`, `label:`, `after:`, `has:attachment`, `tag:` et les autres opérateurs | Ils filtrent les résultats comme d'habitude. |
| Un mot précédé d'un signe moins, comme `-newsletter` | Il exclut les messages qui le contiennent. |
| Une requête faite seulement d'opérateurs | Elle est lancée comme une recherche par mots-clés, et un avertissement le signale. |

## Comment la recherche IA classe-t-elle les résultats ?

Avec **Recherche IA** activé, l'application lance deux recherches et fusionne leurs résultats.

1. La recherche par mots-clés de la requête complète classe les messages qui contiennent vos mots.
2. La recherche par le sens classe les messages qui passent les filtres de la requête selon la
   proximité de leur sujet avec les mots libres de la requête. Elle garde les 1 000 messages les
   plus proches et écarte ceux qui sont trop éloignés de la requête.
3. L'application fusionne les deux listes par fusion des rangs réciproques. Chaque message reçoit
   la somme de 1 / (60 + son rang) sur les listes qui le contiennent, et la somme la plus haute
   passe en tête. À égalité, le message le plus récent passe devant.

Un message bien classé dans les deux listes arrive en tête. Les correspondances exactes par
mots-clés restent donc en haut de la liste, et les messages trouvés uniquement par le sens les
suivent. Le total affiché en tête de liste compte les messages des deux listes.

La fusion utilise les 1 000 meilleures correspondances par mots-clés. Quand une requête en trouve
davantage, les autres suivent la liste fusionnée par pertinence, et toutes les correspondances
exactes restent donc dans les résultats. Un tri par date les range toutes par date.

## Qu'est-ce qui change pour les messages similaires ?

Quand le modèle est installé et que le message affiché est préparé, la section **Messages
similaires** fusionne deux listes de la même façon. Une liste réunit les messages qui partagent le
plus de mots distinctifs avec le message affiché. L'autre réunit les messages dont le sujet est le
plus proche du sien. La section écarte toujours le message lui-même, sa conversation et ses copies
qui portent le même Message-ID. Quand le modèle est absent, la section ne compare que des mots. La page
[Messages similaires](/docs/reading/similar-messages) décrit cette méthode.

## Un agent IA ou la ligne de commande peuvent-ils chercher par le sens ?

Oui. Tous deux utilisent le modèle installé dans l'application, et aucun des deux ne télécharge
quoi que ce soit.

| Outil | Réglage | Valeurs |
|---|---|---|
| Outils MCP `search_messages` et `search_all_mailboxes` | `mode` | `keyword` (par défaut), `semantic` ou `hybrid` |
| Ligne de commande `--search` et `--search-all` | `--mode` | `keyword` (par défaut), `semantic` ou `hybrid` |

Le mode `hybrid` fonctionne comme le bouton **Recherche IA**. Le mode `semantic` ne renvoie que les
messages trouvés par le sens, et il les classe par proximité ou par date. Sans le modèle, `semantic` et
`hybrid` échouent avec le code `model_not_installed`. Les pages
[Référence des outils](/docs/mcp/tools) et [Ligne de commande](/docs/about/command-line) donnent
les détails.

## Comment supprimer ou réinstaller le modèle ?

1. Ouvrez les **Paramètres** et allez dans l'onglet **Recherche IA**.
2. Cliquez sur **Supprimer le modèle…** et confirmez.

L'application arrête les préparations, supprime le dossier `models` et supprime le fichier
`vectors.bin` de chaque boîte. Le bouton **Recherche IA** propose de nouveau l'installation, et la
recherche ne porte plus que sur
les mots-clés. Vos boîtes mail, vos index, vos tags et vos dossiers restent tels quels.

**Télécharger de nouveau** remplace les fichiers du modèle par une copie neuve et garde les données
préparées. Servez-vous-en quand l'état indique que le modèle est illisible.

## Quelles sont les autres limites de la recherche IA ?

Le modèle est petit et rapide, et il compare le sujet général de textes courts. Les limites
suivantes découlent de ce choix, en plus des cas décrits dans
[Ce qu'elle ne fait pas](#ce-qu-elle-ne-fait-pas).

- Il peut manquer une reformulation qui ne partage aucune notion avec votre requête. Dans les
  tests des développeurs, il a classé le message attendu en tête pour 10 requêtes sur 12.
- Il lit l'objet et les 2 000 premiers caractères du corps. Le texte des pièces jointes et la fin
  des longs messages ne sont pas comparés.
- Les noms propres rares portent peu de sens. Cherchez-les comme mots-clés.

La recherche par mots-clés garde toutes les correspondances exactes dans les résultats, ce qui
couvre la plupart de ces cas. Le badge **Par le sens** vous indique quels résultats viennent
uniquement du modèle.

## Que signifient les avertissements et les erreurs ?

| Message | Ce qui s'est passé | Que faire |
|---|---|---|
| La recherche IA couvre 12 000 messages sur 50 000 pour l'instant | La boîte est encore en préparation. | Attendez la fin de la préparation. Les correspondances par mots-clés sont complètes. |
| La recherche IA a besoin de mots à comparer | La requête ne contient que des opérateurs. | Ajoutez quelques mots qui décrivent le sujet. |
| Le modèle de recherche IA n'est pas installé | Un agent ou la ligne de commande a demandé une recherche IA. | Installez le modèle dans les Paramètres, ou cherchez par mots-clés. |
| Le téléchargement du modèle de recherche IA a échoué | Le réseau ou le serveur a interrompu le téléchargement. | Vérifiez la connexion et cliquez de nouveau sur **Installer**. Le téléchargement reprend. |
| Le fichier téléchargé … n'est pas celui attendu, donc rien n'a été installé | Un fichier ne correspond pas à sa somme de contrôle. | Cliquez de nouveau sur **Installer**. Si l'erreur revient, signalez-la. |
| Il n'y a pas assez d'espace disque pour installer le modèle de recherche IA | Le disque du dossier de données a moins d'espace libre que le téléchargement n'en demande. | Libérez de l'espace et cliquez de nouveau sur **Installer**. |
| Le modèle de recherche IA est illisible | Un fichier du modèle manque ou est abîmé. | Cliquez sur **Télécharger de nouveau** dans les Paramètres. |
