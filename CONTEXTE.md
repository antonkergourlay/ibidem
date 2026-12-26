# Contexte du projet

Pour reprendre le développement d'Ibidem. Les règles de code sont dans `CLAUDE.md`, le mode d'emploi dans `README.md`.

## But

Relire, chercher et interroger un export de boîte mail (zip Google Takeout, `.mbox`, `.eml`) avec une IA qui tourne sur l'ordinateur. L'outil vise les gens qui n'ont pas d'abonnement à une IA et ne veulent pas envoyer leurs mails sur un serveur. Il doit rester gratuit, en lecture seule et open source.

Windows compte autant que Mac. Une nouveauté n'est finie que si elle marche sur les deux, et une version sort toujours avec ses deux installeurs.

## Choix faits

- Nom : Ibidem, « au même endroit » en latin, et le « ibid. » des notes de bas de page. Les mails restent sur l'ordinateur et chaque réponse cite ses mails. L'appli s'appelait Mbox Chat jusqu'à la v3.
- Base : baptgb/mbox-viewer (Baptiste Gouby, MIT). Son nom et `LICENSE` restent dans le dépôt. Un autre projet proche, silvionit/mbox-viewer, a été écarté : il n'a pas de licence.
- IA : Ollama. Modèle conseillé : Gemma 4 12B sur un Mac à puce Apple dès 16 Go, Qwen 3.5 4B dès 8 Go ailleurs, 2B en dessous. Essais du 26 décembre 2026 sans carte graphique (dix questions, 56 mails inventés, une seule fois chacune) : Gemma 12B 9 justes en 81 s de moyenne, Qwen 4B 7 en 27 s, Qwen 9B 6 en 53 s. Une carte graphique sur PC n'est pas détectée : on y choisit un plus gros modèle à la main.
- Rien à installer à part : si Ollama manque, Ibidem télécharge la version officielle (MIT, numéro et empreinte fixés dans `src-tauri/src/chat/runtime.rs`) dans son dossier de données, puis le modèle conseillé, puis la voix de la dictée. Un Ollama déjà installé est utilisé tel quel : ni modifié, ni doublé. Sous Windows, seule la fin de l'archive est prise (38 Mo : processeur et Vulkan) ; les 1,8 Go de CUDA sont laissés.
- L'appli ne parle qu'à `127.0.0.1`. Les modèles `:cloud` sont refusés. Le modèle dispose de 4 outils de lecture : chercher, lire, compter, trouver un contact.
- Carnet : bouton « Garder » sur un passage sélectionné dans un mail, un résumé ou une réponse de l'IA. Tout va au même endroit, le dernier en premier, avec le mail d'où ça vient. Pas de dossiers ni de texte écrit par l'IA dans le carnet. Il reste quand on retire une boîte, et une source se retrouve même après une nouvelle indexation.
- Vue Personnes : une phrase par personne, écrite par le modèle de la discussion à partir des objets et des premiers mots de 24 mails au plus. Elle est gardée sur l'ordinateur avec le nom du modèle ; « Refaire » la remplace. Rien ne se lance pour tout le monde sans un clic. Au clic sur une personne, un résumé détaillé suit : le modèle lit le texte de tous les échanges, partie par partie (12 au plus), et le range par sujet. Il continue si l'on ferme la fiche, s'arrête d'un clic et reprend où il en était. Chaque phrase porte le numéro du mail d'où elle vient, contrôlé par l'appli : un clic ouvre le mail, et dans un texte copié le numéro devient un nom et une date, avec l'heure si deux mails se ressemblent, et la liste complète des sources suit (une source seule est écrite en entier à sa place).
- Installation : on télécharge `Ibidem-Windows.exe` ou `Ibidem-Mac.dmg` sur la page des versions, sans Terminal. GitHub les construit (`.github/workflows/installeurs.yml`). Leurs noms ne changent jamais, pour que les liens du README donnent toujours la dernière version.
- Pas de signature payante : Windows et macOS affichent un avertissement à la première ouverture. Le README explique quoi faire.
- `installer-mac.sh` reste disponible pour construire l'appli soi-même sur un Mac. Il ne supprime aucun fichier, et ça doit rester ainsi.
- Logo : deux guillemets blancs sur fond noir, le signe « idem » des listes (« la même chose qu'au-dessus »), donc le sens d'ibidem. Sources : `assets/icon.svg` (appli, Windows, Linux) et `assets/icon-mac.svg` (même dessin avec la marge de macOS). Les fichiers de `src-tauri/icons/` en sont tirés avec `npx tauri icon` ; `icon.icns` vient de la version Mac.
- Interface : fond, textes et boutons en noir, blanc et gris, comme le logo, avec des points de couleur pour se repérer. Une couleur veut dire la même chose partout : violet pour l'IA, bleu pour les non lus, ambre pour les suivis, turquoise pour les pièces jointes, indigo pour les dossiers ; chaque libellé et chaque personne garde la sienne (`src/lib/colors.ts`). Thème clair ou sombre : bouton en haut à droite et Paramètres (`src/theme.ts`). Une seule action pleine par écran (« Discuter »). Ce qui sert rarement est à un clic : « Plus de libellés » pour les libellés automatiques de Gmail, « Détails » pour les copies, les libellés et la source d'un mail. Colonne de gauche étroite : une seule ligne par boîte mail, le reste dans l'infobulle. Aucun texte ne doit être coupé quand une colonne est au plus étroit (largeurs minimales dans `src/columns.ts`).

## Versions

| Étiquette | Contenu |
|---|---|
| v1 | Panneau de discussion avec un modèle local |
| v2 | Réunion de plusieurs archives zip en une seule boîte, sans doublons |
| v3 | Zoom sur le mail, colonnes à glisser, réunion des `.mbox`, propriétaire de la boîte exclu des classements |
| v4 | Nouveau nom : Ibidem |
| v5 | Installeurs Windows et Mac construits par GitHub, README pour débutants, nouveau logo, zoom à la molette sur les mails larges, accents des mails HTML sans encodage annoncé, IA installée par Ibidem en un clic, correction d'une petite boîte bloquée à l'indexation, interface plus sobre et plus aérée (noir et blanc, comme le logo), question dictée au micro |

Le premier commit est le projet d'origine, version 0.13.1. Chaque nouvelle version : un commit sur `main`, une étiquette `vN`, une ligne dans ce tableau. Pousser l'étiquette suffit : GitHub construit les deux installeurs, les installe et les ouvre une fois, puis publie la version. L'installeur de `vN` porte le numéro `N.0.0` ; le `0.13.1` des fichiers du projet est celui du projet d'origine.

## Ce qui a été vérifié

- v3 : tests de l'interface et du moteur, plus des essais à la souris dans l'appli sous Linux (zoom Ctrl et Alt + molette, clavier, colonnes, double-clic, lien, sélection et copie, réunion de trois `.mbox`).
- Lancés en administrateur, deux tests Rust échouent : `a_failed_refresh_write_leaves_the_store_unchanged` et `failed_index_swap_keeps_the_previous_index_in_service`. Ils passent avec un compte normal.
- `cargo fmt --check` signale des fichiers du projet d'origine (`cli/render.rs`, `export.rs`, `index/mod.rs`, `mbox/extract/zipped.rs`, `mcp/bundle.rs`). Ne pas les reformater.

## Pas encore vérifié

- Cmd + molette avec une vraie souris dans l'appli Mac (essayé seulement avec une molette simulée).
- Sur Mac, avec le calque posé sur le mail : le pincement, un vrai clic sur un lien et la sélection en glissant.
- Windows : l'installeur a été installé, l'appli ouverte puis désinstallée sur une machine Windows de GitHub. Les gestes, la discussion et un vrai PC restent à essayer.
- La dictée sur un vrai PC Windows, et avec de vraies voix (essayée sous Linux avec des voix de synthèse).
- L'installation de l'IA sur un vrai PC Windows et sur un Mac sans Ollama. Essayée sous Linux avec le vrai Ollama, et sous Wine avec le vrai fichier Windows (installation, téléchargement et réponse d'un petit modèle). Le test `the_real_ollama_installs_answers_and_ends` la refait sur les machines de GitHub.
- Le classement « qui m'a le plus écrit » avec le vrai Qwen : il n'est couvert que par un test.

## Pièges connus

- L'identifiant interne reste `com.mboxchat.app`. Le changer ferait perdre les boîtes déjà importées : il faudrait d'abord déplacer le dossier de données. Le programme en ligne de commande garde aussi son nom d'origine, `mbox-viewer`.
- Sous WebKit (Mac), aucun écouteur ne tourne dans le cadre isolé qui affiche le mail. La page autour s'occupe donc des liens, de la sélection et du zoom : `src/lib/framePointer.ts`.
- Sous WebKit, un mail plus large que le volet défile sans que la page reçoive la molette : le calque `.html-body-cover` de `HtmlBody.tsx` sert à la récupérer.
- Dictée : la reconnaissance vocale tourne dans l'appli (sherpa-onnx et le modèle Parakeet de NVIDIA, 672 Mo, licence CC BY 4.0). Celles de macOS, de Windows et du navigateur intégré sont écartées : elles peuvent envoyer la voix à un serveur. La construction télécharge les bibliothèques de sherpa-onnx depuis GitHub.
- Dictée sur Mac : il faut à la fois la phrase du micro dans `Info.plist` et l'autorisation de `Entitlements.plist`, sinon macOS refuse le micro sans rien demander. L'appli n'a pas de certificat, donc macOS peut redemander l'autorisation après une mise à jour.
- Les fichiers de `.github` du projet d'origine sont retirés : ils publiaient ses installeurs, son image Docker et son site. Ceux d'aujourd'hui (`installeurs.yml`, `tests.yml`) sont propres à Ibidem.
- Changer la version d'Ollama : dans `runtime.rs`, mettre à jour le numéro, les tailles, les empreintes et, pour Windows, le premier octet pris (le début du premier fichier après `cuda_v13/` dans le zip). Vérifier aussi `part_size` : Ibidem répare les téléchargements coupés, qu'Ollama refuse sinon (« EOF »).
- La page « Mises à jour » est cachée, car elle proposerait les versions du projet d'origine.
- `site/`, `site-src/` et une partie de `docs/` décrivent encore le projet d'origine.

## Idées pour la suite

- Garder les conversations après la fermeture (aujourd'hui elles disparaissent).

## Travailler dessus

```sh
source scripts/dev-env.sh        # Node et Rust téléchargés par installer-mac.sh
npm ci
npm run tauri dev                # l'appli en développement
npx tsc --noEmit && npx vitest run
cd src-tauri && cargo test
```

`scripts/fake-ollama.py` imite Ollama pour essayer le chat sans modèle : `python3 scripts/fake-ollama.py 11999`, puis lancer l'appli avec `IBIDEM_OLLAMA_PORT=11999`.
