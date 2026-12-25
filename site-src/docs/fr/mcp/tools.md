---
title: Référence des outils
description: Le serveur MCP de Mbox Viewer propose 19 outils, 3 prompts et des ressources. Cette page donne leurs paramètres, leurs limites et leurs codes d'erreur.
section: mcp
order: 6
updated: 2026-12-09
related:
  - mcp/overview
  - mcp/permissions
  - mcp/audit-log
  - search/ai-search
faq:
  - q: Quel outil un agent doit-il appeler en premier ?
    a: >-
      L'agent doit commencer par `list_mailboxes`. Tous les autres outils demandent l'identifiant
      d'une boîte mail, long de 16 caractères hexadécimaux, et seul cet outil renvoie les
      identifiants des boîtes partagées.
  - q: Quelle syntaxe de requête search_messages accepte-t-il ?
    a: >-
      Il accepte le même langage de requête que la barre de recherche de l'application. Les
      opérateurs `from:`, `subject:`, `has:attachment`, `label:`, `after:`, `newer_than:`,
      `larger:`, `tag:` et `folder:` fonctionnent, tout comme `-terme`, `OR` et les expressions
      entre guillemets.
  - q: Combien de résultats une recherche renvoie-t-elle ?
    a: >-
      Une recherche renvoie 20 résultats par défaut et 50 au maximum. L'agent lit la page suivante
      en passant la valeur de `next_offset` dans `offset`. Le décalage peut aller jusqu'à 10 000.
  - q: get_message renvoie-t-il le HTML d'un e-mail ?
    a: >-
      Non. L'outil convertit le HTML en texte brut et renvoie au plus 20 000 caractères. Il ne
      répond jamais avec du HTML, des en-têtes bruts, des images ou le contenu binaire des pièces
      jointes.
  - q: Quels outils modifient quelque chose ?
    a: >-
      Sept outils modifient quelque chose. `create_tag`, `set_message_tags`, `create_folder`,
      `add_to_folder` et `remove_from_folder` modifient les tags et les dossiers. `save_attachment`
      et `export_messages` écrivent un fichier dans le dossier d'export.
  - q: Pourquoi un outil d'écriture répond-il writes_not_allowed ?
    a: >-
      La case **Autoriser les modifications des tags et des dossiers** est décochée dans les
      Paramètres. Cochez-la dans la section **Serveur MCP (agents IA)**, et l'appel suivant
      fonctionne sans redémarrer le client.
  - q: L'agent peut-il supprimer un tag ou un dossier ?
    a: >-
      Non. Le serveur ne propose aucun outil pour renommer ou supprimer un tag ou un dossier, ni
      aucun outil qui supprime un message. Ces opérations se font dans l'application.
  - q: Que sont les ressources mbox:// ?
    a: >-
      Chaque boîte mail partagée est une ressource nommée `mbox://<mailbox id>`. Ses tags et ses
      dossiers se trouvent à `mbox://<mailbox id>/tags` et `mbox://<mailbox id>/folders`, et chaque
      message se lit en texte brut à l'adresse `mbox://<mailbox id>/messages/<id>`. Les ressources
      appliquent les mêmes contrôles d'autorisation que les outils.
  - q: Combien d'appels peuvent tourner en même temps ?
    a: >-
      Deux appels tournent en même temps dans un processus serveur. Chaque client démarre son
      propre processus.
  - q: L'agent peut-il exporter un dossier virtuel entier ?
    a: >-
      Oui. `export_messages` accepte un `folder_id` à la place de `ids` ou de `query`, et écrit tous
      les messages de ce dossier. Pour un dossier dynamique, il exporte les messages de la dernière
      actualisation.
  - q: L'agent distingue-t-il un dossier dynamique d'un dossier statique ?
    a: >-
      Oui. Chaque dossier de la réponse de `list_tags_and_folders` porte un `kind`, `static` ou
      `dynamic`, ainsi que la `query` d'un dossier dynamique. L'agent ne peut ni créer un dossier
      dynamique ni changer ses messages.
  - q: L'agent peut-il chercher dans toutes mes boîtes mail en un appel ?
    a: >-
      Oui. `search_all_mailboxes` lance une requête sur toutes les boîtes mail partagées et fusionne
      les résultats. Chaque résultat porte l'identifiant de sa boîte mail, et les boîtes non
      partagées ne sont jamais parcourues.
  - q: L'agent peut-il lire le texte d'une pièce jointe PDF ?
    a: >-
      Oui. `get_attachment_text` extrait le texte d'une pièce jointe PDF, Office, OpenDocument, RTF,
      texte ou HTML au moment où l'agent l'appelle. Il ne renvoie jamais les octets du fichier.
  - q: L'agent peut-il chercher par le sens plutôt que par mots-clés ?
    a: >-
      Oui, si vous avez installé le modèle de recherche IA dans l'application. L'agent
      passe `mode` à `hybrid` ou `semantic` dans `search_messages` ou `search_all_mailboxes`. Sans
      le modèle, ces modes répondent `model_not_installed`, et le serveur ne télécharge jamais le
      modèle lui-même.
  - q: Quels prompts le serveur propose-t-il ?
    a: >-
      Il propose `summarize_thread`, `find_messages_about` et `who_writes_about`. Un client qui gère
      les prompts MCP les liste dans son menu, et Claude Code les propose comme commandes slash.
---

Le serveur MCP de Mbox Viewer propose 19 outils. Douze lisent les données des boîtes mail
partagées. Cinq modifient les tags et les dossiers virtuels et demandent
**Autoriser les modifications des tags et des dossiers**. Les deux derniers, `save_attachment` et
`export_messages`, écrivent un fichier et demandent un dossier d'export. Tous les outils sauf
`list_mailboxes` et `search_all_mailboxes` prennent un paramètre `mailbox`, qui est l'identifiant
de 16 caractères hexadécimaux que renvoie `list_mailboxes`. Le serveur propose aussi 3 prompts et
plusieurs ressources, décrits à la fin de cette page.

## Quels sont les outils ?

| Outil | Rôle | Accès | Depuis |
|---|---|---|---|
| `list_mailboxes` | Donne la liste des boîtes mail partagées avec leur identifiant, leur nom, leur chemin, leur état, leur nombre de messages, leur plage de dates et leurs libellés. | Lecture | 0.4.0 |
| `search_messages` | Cherche dans une boîte mail avec le langage de requête de l'application et renvoie une page de résumés. | Lecture | 0.4.0 |
| `get_message` | Donne les en-têtes, le texte brut et la liste des pièces jointes d'un message. | Lecture | 0.4.0 |
| `get_thread` | Donne les messages d'une conversation dans l'ordre chronologique et raccourcit leur texte. | Lecture | 0.4.0 |
| `list_labels` | Liste les libellés Gmail d'une boîte mail avec leur nombre de messages. | Lecture | 0.4.0 |
| `list_tags_and_folders` | Liste les tags et les dossiers virtuels d'une boîte mail avec leurs effectifs. Il donne aussi le type et la requête de chaque dossier. | Lecture | 0.4.0 |
| `suggest_senders` | Propose jusqu'à 10 adresses d'expéditeurs qui commencent par un préfixe et place les plus fréquentes en tête. | Lecture | 0.4.0 |
| `get_attachment_text` | Donne le texte extrait d'une pièce jointe d'un message. | Lecture | 0.6.0 |
| `get_statistics` | Donne le nombre de messages d'une requête par expéditeur, domaine, mois, libellé ou jour de la semaine. | Lecture | 0.6.0 |
| `list_people` | Donne la liste des personnes d'une boîte mail avec le nombre de messages échangés avec chacune, leurs dates, le nombre de conversations et de pièces jointes. | Lecture | 0.13.0 |
| `search_similar` | Trouve les messages les plus proches d'un message, d'après les mots de son objet, de son corps, des noms de ses pièces jointes et de leur texte. Si le modèle de recherche IA est installé, il tient aussi compte du sujet du message. | Lecture | 0.6.0 |
| `search_all_mailboxes` | Cherche dans toutes les boîtes mail partagées avec une seule requête et fusionne les résultats. | Lecture | 0.6.0 |
| `create_tag` | Crée un tag, ou renvoie le tag existant avec `created: false`. | Écriture | 0.4.0 |
| `set_message_tags` | Ajoute des tags à des messages ou les leur retire. | Écriture | 0.4.0 |
| `create_folder` | Crée un dossier virtuel statique, ou renvoie le dossier existant avec `created: false`. | Écriture | 0.4.0 |
| `add_to_folder` | Ajoute des messages à un dossier virtuel statique. | Écriture | 0.4.0 |
| `remove_from_folder` | Retire des messages d'un dossier virtuel statique. | Écriture | 0.4.0 |
| `save_attachment` | Enregistre une pièce jointe dans le dossier d'export et renvoie le chemin écrit. | Export | 0.4.0 |
| `export_messages` | Écrit un ensemble de messages dans le dossier d'export, en un seul fichier `.mbox` ou en un zip de fichiers `.eml`. | Export | 0.6.0 |

Chaque outil déclare explicitement les quatre annotations MCP avec une valeur booléenne. Un client
peut ainsi vous avertir avant un appel qui modifie quelque chose.

| Outils | `readOnlyHint` | `destructiveHint` | `idempotentHint` | `openWorldHint` |
|---|---|---|---|---|
| Lecture (12 outils) | `true` | `false` | `true` | `false` |
| Écriture (5 outils) | `false` | `false` | `true` | `false` |
| Export (`save_attachment` et `export_messages`) | `false` | `true` | `false` | `false` |

Répéter un appel d'écriture ne change rien de plus. Un export peut remplacer un fichier quand l'agent
passe `overwrite`. Aucun outil n'accède à autre chose que vos boîtes mail partagées et le dossier
d'export.

## Quels paramètres prend chaque outil ?

Les entiers acceptent aussi une chaîne de chiffres comme `"20"`. Une valeur bornée qui sort de sa
plage y est ramenée, et la réponse indique la valeur utilisée. Toute autre valeur hors plage
répond `invalid_argument`.

| Outil | Obligatoires | Facultatifs |
|---|---|---|
| `list_mailboxes` | Aucun | Aucun |
| `search_messages` | `mailbox` | `query` (2 000 caractères au plus, vide pour tous les messages), `limit` (de 1 à 50, 20 par défaut, borné), `offset` (de 0 à 10 000), `sort` (`date_desc` par défaut, `date_asc` ou `relevance`), `mode` (`keyword` par défaut, `semantic` ou `hybrid`) |
| `get_message` | `mailbox`, `id` | `max_chars` (de 1 000 à 20 000, 20 000 par défaut, borné) |
| `get_thread` | `mailbox`, `id` | `limit` (de 1 à 50, 10 par défaut, borné) |
| `list_labels` | `mailbox` | Aucun |
| `list_tags_and_folders` | `mailbox` | Aucun |
| `suggest_senders` | `mailbox` | `prefix` (200 caractères au plus, vide pour les expéditeurs les plus fréquents) |
| `get_attachment_text` | `mailbox`, `id`, `attachment_index` (fourni par `get_message`) | `max_chars` (de 1 000 à 200 000, 20 000 par défaut, borné) |
| `get_statistics` | `mailbox`, `group_by` (`sender`, `domain`, `month`, `label` ou `weekday`) | `query` (vide pour tous les messages), `limit` (de 1 à 100, 20 par défaut, borné) |
| `list_people` | `mailbox` | `query` (200 caractères au plus, vide pour tout le monde), `sort` (`messages` par défaut, `from`, `to`, `first`, `last`, `threads`, `attachments`, `name` ou `address`), `order` (`asc` ou `desc`), `offset` (de 0 à 100 000), `limit` (de 1 à 1 000, 50 par défaut, borné) |
| `search_similar` | `mailbox`, `id` | `limit` (de 1 à 50, 10 par défaut, borné) |
| `search_all_mailboxes` | Aucun | `query` (2 000 caractères au plus, vide pour tous les messages), `limit` (de 1 à 50, 20 par défaut, borné), `offset` (de 0 à 10 000), `sort` (`date_desc` par défaut, `date_asc` ou `relevance`), `mode` (`keyword` par défaut, `semantic` ou `hybrid`) |
| `create_tag` | `mailbox`, `name` (60 caractères au plus, sans guillemets) | `color` (de 0 à 15 ou un nom de couleur, 0 par défaut) |
| `set_message_tags` | `mailbox`, `ids` (de 1 à 200 identifiants de messages) | `add` et `remove` (20 noms ou identifiants de tags au plus pour chacun, au moins l'un des deux) |
| `create_folder` | `mailbox`, `name` (60 caractères au plus, sans guillemets) | `query` (la recherche d'origine du dossier) |
| `add_to_folder` | `mailbox`, `folder` (nom ou identifiant), `ids` (de 1 à 200) | Aucun |
| `remove_from_folder` | `mailbox`, `folder` (nom ou identifiant), `ids` (de 1 à 200) | Aucun |
| `save_attachment` | `mailbox`, `id`, `attachment_index` (fourni par `get_message`) | `file_name` (un nom simple de 255 caractères au plus), `overwrite` (`false` par défaut) |
| `export_messages` | `mailbox`, et un seul des trois paramètres `ids` (10 000 au plus), `query` ou `folder_id` (l'identifiant ou le nom d'un dossier virtuel, sans tenir compte de la casse) | `format` (`mbox` par défaut, ou `eml_zip`), `file_name` (un nom simple de 255 caractères au plus, `<nom de la boîte> export.mbox` ou `.zip` par défaut), `overwrite` (`false` par défaut) |

Les 16 noms de couleur de `create_tag` sont red, orange, amber, yellow, lime, green, emerald, teal,
cyan, sky, blue, indigo, violet, purple, pink et rose. Ils suivent l'ordre de la palette de 0 à 15.

Une référence de tag ou de dossier cherche d'abord un identifiant exact. Sinon, elle cherche un
nom sans tenir compte de la casse. Un tag ou un dossier inconnu répond `not_found` et rien n'est
modifié. Créez d'abord le tag avec `create_tag`.
`add_to_folder` et `remove_from_folder` répondent `invalid_argument` pour un dossier dynamique et
ne modifient rien, car c'est la requête de ce dossier qui décide de ses messages.

## Que renvoie chaque outil ?

Chaque réponse est un seul bloc de JSON compact. Les champs vides n'y figurent pas. Les adresses ont la forme
`Nom <adresse>` et les dates suivent la RFC 3339 avec le décalage horaire local.

| Outil | Principaux champs de la réponse |
|---|---|
| `list_mailboxes` | `mailboxes` avec `id`, `name`, `path`, `status`, `message_count`, `date_min`, `date_max` et `labels`, plus un `hint` quand aucune boîte mail n'est partagée |
| `search_messages` | `total`, `offset`, `limit`, `next_offset` (null à la fin) et `items` avec `id`, `date`, `from`, `to`, `subject`, `snippet`, `has_attachment`, `labels`, `tags`, `folders` et `flags`, plus `attachment_match: true` quand seul le texte d'une pièce jointe correspond et `semantic_match: true` quand seul le sens du message correspond |
| `get_message` | Les en-têtes, `message_id`, `attachments` (index, nom de fichier, type et taille), `text`, `text_source` (`plain` ou `html`), `truncated`, `max_chars` et `flags` |
| `get_thread` | `thread_id`, `total`, `limit`, `omitted` et `messages`, chacun avec son résumé et son texte |
| `list_labels` | `labels` avec `name` et `count` |
| `list_tags_and_folders` | La réponse contient `tags` avec `id`, `name`, `color` et `count`, puis `folders` avec `id`, `name`, `kind` (`static` ou `dynamic`), `count` et `query`. Un dossier dynamique porte aussi `refreshed_at`, `stale: true` quand son contenu n'est peut-être plus à jour et `refresh_error` (un code) après un échec d'actualisation |
| `suggest_senders` | `senders` avec `address` et `count` |
| `create_tag`, `create_folder` | Le tag ou le dossier, et `created` |
| `set_message_tags`, `add_to_folder`, `remove_from_folder` | `updated` (le nombre de messages trouvés) et `unknown_ids` |
| `save_attachment` | `path`, `file_name` et `size` |
| `get_attachment_text` | `id`, `attachment_index`, `filename`, `mime`, `size`, `format`, `status` (`text`, `no_text` ou `unsupported`), `text`, `truncated`, `max_chars`, un `hint` quand il n'y a pas de texte, et `flags` |
| `get_statistics` | `group_by`, `total`, `limit`, `distinct` (le nombre de groupes avant la limite), `missing` (les messages sans valeur pour le regroupement) et `buckets`, chacun avec `key` et `count` |
| `list_people` | `total` (les personnes qui correspondent à `query`), `offset`, `limit` et `people`, chacune avec `address`, `name`, `names` (jusqu'à 5 noms vus avec l'adresse), `domain`, `messages`, `from`, `to`, `first_date`, `last_date`, `threads` et `attachments`, ainsi que `next_offset` quand il reste des personnes. Une longue page peut renvoyer moins de personnes que `limit`, avec `truncated: true`, et `next_offset` commence alors juste après la dernière personne renvoyée |
| `search_similar` | `id`, `limit` et `items`, avec les mêmes champs que les éléments de `search_messages` |
| `search_all_mailboxes` | Les mêmes champs que `search_messages`, et chaque élément porte en plus l'identifiant `mailbox` de sa boîte. `mailboxes` liste les boîtes parcourues avec `id` et `name`, et `skipped` liste les boîtes partagées qui ne sont pas prêtes avec `id`, `name` et `status` |
| `export_messages` | `path`, `file_name`, `format`, `messages` (le nombre écrit), `size`, et `unknown_ids` quand certains identifiants n'existent pas |

Une boîte mail a l'un des cinq états suivants.

| État | Signification |
|---|---|
| `ready` | Les outils peuvent utiliser la boîte mail. |
| `indexing` | L'application construit son index. |
| `stale` | Le fichier a changé depuis l'indexation. |
| `missing` | Le fichier a disparu. |
| `error` | Ce code couvre les autres cas. |

## Quelles limites s'appliquent aux réponses ?

Le serveur borne chaque réponse pour garder le contexte de l'agent léger.

| Élément | Limite |
|---|---|
| Résultats de recherche par page | 20 par défaut, 50 au maximum |
| Personnes par page | 50 par défaut, 1 000 au maximum |
| Extrait de recherche | 200 caractères, sans balisage |
| Texte d'un message | 20 000 caractères, avec `truncated: true` au-delà |
| Messages d'une conversation | 10 par défaut, 50 au maximum |
| Texte par message d'une conversation | 2 000 caractères, et 40 000 pour toute la conversation |
| Pièces jointes listées par message | 100, images intégrées non comprises |
| Champ d'en-tête | 1 000 caractères |
| Adresses par liste | 50, avec un compteur `from_more` ou `to_more` au-delà |
| Libellés par message | 100, avec un compteur `labels_more` au-delà |
| Messages par appel d'écriture | 200 |
| Texte d'une pièce jointe | 20 000 caractères par défaut et 200 000 au maximum, avec `truncated: true` au-delà |
| Groupes de statistiques | 20 par défaut, 100 au maximum |
| Messages similaires | 10 par défaut, 50 au maximum |
| Messages par export | 10 000, et 2 Gio de messages au total |
| Fichiers écrits par une session | 4 Gio au total pour `save_attachment` et `export_messages`, et jamais plus de la moitié de l'espace libre du disque |
| Réponse entière | 120 000 caractères, avec `truncated: true` au-delà, sauf `get_attachment_text`, qui peut renvoyer jusqu'à 200 000 caractères de texte |
| Appels simultanés | 2 par processus serveur |

## Que signifient les indicateurs ?

| Indicateur | Signification |
|---|---|
| `invisible_chars_removed` | Le serveur a retiré des caractères invisibles ou bidirectionnels du message. |
| `hidden_html_suspected` | Le HTML contient du texte caché, par exemple avec `display:none`, une police minuscule ou un texte de la couleur du fond. |
| `hidden_text_suspected` | Renvoyé par `get_attachment_text` : le document contient du texte que son lecteur ne voit pas. Le texte Word marqué masqué et le texte OpenDocument en `display: none` sont exclus de `text`. Le texte blanc ou minuscule, et le texte PDF tracé invisible, restent dans `text`. Un PDF numérisé avec une couche de texte issue de la reconnaissance de caractères lève aussi ce drapeau. |
| `alternative_mismatch` | La version texte brut diffère du HTML que vous voyez dans l'application. Le champ `text` vient alors du HTML et `text_source` vaut `html`. |

## Que signifient les codes d'erreur ?

Une réponse d'erreur commence par un code stable, suivi d'une phrase et de l'étape suivante.

| Code | Cause | Solution |
|---|---|---|
| `mcp_disabled` | Le serveur est éteint dans les Paramètres. | Cochez **Activer le serveur MCP**. Le client n'a pas besoin de redémarrer. |
| `invalid_token` | Le client détient un jeton ancien ou erroné. | Copiez de nouveau le jeton ou la configuration, puis redémarrez le client. |
| `mailbox_not_allowed` | La boîte mail n'est pas cochée, ou l'identifiant n'existe pas. | Cochez la boîte mail sous **Boîtes mail visibles par l'agent**. |
| `mailbox_not_ready` | La boîte mail est en cours d'indexation, ou son fichier a changé ou a disparu. | Ouvrez la boîte mail dans Mbox Viewer et laissez l'indexation se terminer. |
| `writes_not_allowed` | Un outil d'écriture a été appelé alors que les modifications sont interdites. | Cochez **Autoriser les modifications des tags et des dossiers**. |
| `export_dir_not_set` | Aucun dossier d'export utilisable n'est défini. | Choisissez un **Dossier d'export des pièces jointes**. |
| `not_found` | Le message, la pièce jointe, le tag ou le dossier n'existe pas. | Vérifiez l'identifiant, ou créez d'abord le tag ou le dossier. |
| `invalid_argument` | Un paramètre manque, a le mauvais type ou sort de sa plage. | Le message nomme le paramètre et la plage autorisée. |
| `model_not_installed` | Une recherche a demandé le `mode` `semantic` ou `hybrid` alors que le modèle de recherche IA n'est pas installé. | Installez le modèle dans **Paramètres › Recherche IA**, ou cherchez avec le `mode` `keyword`. |
| `model_unreadable` | Une recherche a demandé le `mode` `semantic` ou `hybrid` alors que les fichiers du modèle installé échouent à leurs vérifications. | Cliquez sur **Télécharger de nouveau** dans **Paramètres › Recherche IA**, ou cherchez avec le `mode` `keyword`. |
| `internal` | Le serveur n'a pas pu terminer l'appel. | Réessayez une fois, puis consultez le journal du serveur. |

## Comment fonctionnent les outils en détail ?

Chaque outil travaille sur le même index que l'application et n'utilise aucune connexion réseau.
Les outils ci-dessous méritent plus de détails que le tableau n'en donne.

- `get_attachment_text` extrait le texte d'une pièce jointe PDF, Word, PowerPoint, Excel,
  OpenDocument, RTF, texte brut, CSV, Markdown, HTML ou `.eml` au moment où l'agent l'appelle. Il
  utilise le même lecteur que l'indexation. Prenez l'`attachment_index` dans la liste
  `attachments` de `get_message`. Le champ `status` est `unsupported` quand l'application ne lit
  pas ce format ou quand un fichier PDF, Office ou OpenDocument dépasse 20 Mio. Un fichier sans texte, comme
  une page scannée, donne `no_text`. L'outil lit les 20 premiers Mio d'un fichier texte plus gros
  et indique `truncated: true`. La page [Chercher dans les pièces jointes](/docs/search/attachments-content)
  liste les formats.
- `get_statistics` compte les messages qui correspondent à `query` et les regroupe selon
  `group_by`. Les groupes les plus gros arrivent en tête. Les mois suivent au contraire l'ordre du
  calendrier et couvrent les mois les plus récents qui ont des messages. Les mois s'écrivent
  `YYYY-MM`, les jours vont de `1` pour lundi à `7` pour dimanche, et les deux sont comptés dans le fuseau horaire de l'ordinateur, comme `after:` et `before:`.
  Le domaine est la partie de l'adresse de l'expéditeur après le @. La page
  [Statistiques et filtres](/docs/search/statistics-and-filters) montre les mêmes comptes dans
  l'application.
- `list_people` donne chaque adresse vue dans From, To ou Cc. `messages` compte les messages où
  l'adresse apparaît, `from` ceux qu'elle a envoyés, et `to` ceux qu'elle a reçus en To ou en Cc.
  Un message qu'une personne s'envoie à elle-même compte une fois dans `from`. `threads` compte
  les conversations et `attachments` les pièces jointes de ces messages. `name` est le nom vu le
  plus souvent avec l'adresse. Les personnes qui ont le plus de messages arrivent en tête. Par
  défaut, les nombres et les dates vont du plus grand ou du plus récent au plus petit, et les noms
  et les adresses suivent l'ordre alphabétique.
- `search_similar` choisit les mots marquants d'un message, dans son objet, son corps, les noms de
  ses pièces jointes et leur texte, et renvoie les messages qui en partagent le plus. Quand le
  modèle de recherche IA est installé et que le message est préparé, il fusionne ces
  messages avec ceux dont le sujet est le plus proche. Il écarte le message lui-même, les autres
  messages de sa conversation et chaque copie qui porte le même Message-ID.
- `search_all_mailboxes` lance une requête sur chaque boîte mail partagée et prête, et fusionne
  les résultats par date (du plus récent au plus ancien par défaut) ou par pertinence. Chaque
  élément porte l'identifiant `mailbox` à passer à `get_message`. La pagination s'arrête à 10 000
  résultats et `next_offset` vaut null au-delà.
- `export_messages` écrit un ensemble de messages dans le dossier d'export. Passez leurs `ids`,
  une `query` pour exporter tous les messages qui y correspondent, ou un `folder_id` pour exporter
  tous les messages d'un dossier virtuel. Donnez un seul des trois. Un dossier dynamique exporte
  les messages de sa dernière actualisation dans l'application, car le serveur ne lance jamais la
  requête d'un dossier. Quand ce dossier est périmé ou que sa dernière actualisation a échoué, la
  réponse porte un avertissement avec la date de l'actualisation. Un dossier inconnu ou vide répond
  `not_found`. Le format `mbox` écrit un seul
  fichier `.mbox` avec les octets d'origine de chaque message (mboxrd, avec une ligne `From `
  avant chaque message). Le format `eml_zip` écrit un seul fichier zip qui contient un fichier
  `.eml` par message. Chaque nom a la forme `<id>-<subject>.eml`, où l'objet est débarrassé des
  caractères dangereux, et chaque fichier porte la date de son message. Un appel exporte 10 000 messages et 2 Gio au plus. Le fichier n'apparaît
  qu'une fois complet, et un fichier existant n'est remplacé qu'avec `overwrite: true`. Le serveur
  n'écrit jamais par-dessus le fichier d'une boîte mail ouverte dans Mbox Viewer, partagée ou non,
  même avec `overwrite: true`, et il refuse tout export quand le dossier d'export se trouve dans un
  dossier de messages que l'application a ouvert. `save_attachment` suit la même règle.

## Comment fonctionne le paramètre mode ?

`search_messages` et `search_all_mailboxes` acceptent `mode`, qui choisit la façon de comparer la
requête aux messages. Les modes autres que `keyword` demandent le
[modèle de recherche IA](/docs/search/ai-search), que vous installez dans
l'application.

| Mode | Ce que renvoie l'outil |
|---|---|
| `keyword` | L'outil renvoie les messages qui contiennent les mots de la requête. C'est le mode par défaut, et il correspond à la barre de recherche de l'application. |
| `semantic` | L'outil renvoie les messages dont le sujet est le plus proche des mots libres de la requête. Le tri `relevance` les classe par proximité, et les tris par date les classent par date. |
| `hybrid` | L'outil fusionne les résultats par mots-clés et les résultats par le sens selon la fusion des rangs réciproques, comme le bouton **Recherche IA** de l'application. Les correspondances exactes restent en haut de la liste. |

Les opérateurs comme `from:`, `label:` et `after:`, ainsi que les mots précédés d'un signe moins,
filtrent les résultats dans tous les modes. Un élément trouvé uniquement par le sens porte
`semantic_match: true` et n'a pas d'extrait. La réponse porte l'avertissement
`semantic_index_incomplete` tant qu'une boîte est en préparation. Elle porte
`semantic_query_empty` quand la requête ne contient que des opérateurs, et l'outil cherche alors
par mots-clés.

Le serveur ne télécharge jamais le modèle et ne prépare jamais une boîte. Il charge le modèle que
l'application a installé, calcule le vecteur de la requête seulement et lit les données préparées
par l'application. Il décharge le modèle après 5 minutes d'inactivité. Sans le modèle, un mode
autre que `keyword` répond `model_not_installed`, et l'agent peut réessayer avec `keyword`. Le
journal d'audit note le mode de chaque recherche.

## Quelles ressources le serveur expose-t-il ?

Certains clients lisent les ressources MCP en plus des outils.

| Ressource | Contenu |
|---|---|
| `mbox://<mailbox id>` | Une boîte mail partagée, en JSON, avec les mêmes champs qu'un élément de `list_mailboxes` |
| `mbox://<mailbox id>/tags` | Les tags de la boîte mail avec leur identifiant, leur nom, leur couleur et leur nombre de messages, en JSON |
| `mbox://<mailbox id>/folders` | Les dossiers virtuels de la boîte mail avec leur identifiant, leur nom, leur type, leur nombre de messages et leur requête, en JSON |
| `mbox://<mailbox id>/messages/<id>` | Un message en texte brut, entre des marqueurs de contenu non fiable |

Les ressources appliquent les mêmes contrôles d'autorisation et le même nettoyage que les outils,
et le journal d'audit les consigne. Une boîte mail partagée plus tard n'apparaît dans la liste des
ressources qu'après un redémarrage du client, alors que les outils la voient tout de suite.

## Quels prompts le serveur propose-t-il ?

Un prompt est une demande toute prête que le client complète et envoie au modèle. Le modèle
appelle ensuite les outils ci-dessus pour y répondre. Les clients qui gèrent les prompts MCP les
listent dans un menu. Claude Code en fait des commandes slash, dont
`/mcp__mbox-viewer__summarize_thread` est un exemple.

| Prompt | Arguments | Ce qu'il demande au modèle |
|---|---|---|
| `summarize_thread` | `mailbox`, `id` | Lire la conversation de ce message avec `get_thread` et la résumer. |
| `find_messages_about` | `topic` | Chercher le sujet dans les boîtes mail partagées et lister les messages trouvés. |
| `who_writes_about` | `topic` | Trouver qui écrit sur le sujet en appelant `get_statistics` groupé par expéditeur. |

Un prompt ne fait que formuler la demande. Les outils qu'il déclenche appliquent les mêmes
autorisations que n'importe quel autre appel, et le journal d'audit consigne chacun d'eux.
