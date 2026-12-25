<img src="assets/icon-1024.png" alt="Logo d'Ibidem : deux guillemets blancs sur fond noir" width="120">

# Ibidem

Ibidem ouvre une sauvegarde de votre boîte mail (Gmail ou autre) pour la relire, y faire des recherches et lui poser des questions en français. L'IA qui répond tourne sur votre ordinateur : vos mails ne sont envoyés nulle part.

![La fenêtre d'Ibidem : la liste des mails, une facture ouverte et la réponse à une question](docs/screenshots/ibidem-discussion.png)

*Tous les mails des images de cette page sont inventés.*

L'appli est gratuite. Elle lit les mails sans jamais les modifier, en envoyer ou en supprimer, et elle ne se connecte pas à votre compte Gmail.

## Le tuto

1. [Vérifier son ordinateur](#1-vérifier-son-ordinateur)
2. [Demander ses mails à Google](#2-demander-ses-mails-à-google)
3. Installer Ollama et Ibidem : [sur Windows](#3-installer-sur-windows) ou [sur Mac](#3-installer-sur-mac)
4. [Ouvrir ses mails dans Ibidem](#4-ouvrir-ses-mails-dans-ibidem)
5. [Choisir le modèle et poser une question](#5-choisir-le-modèle-et-poser-une-question)

Plus bas : [mettre à jour](#mettre-à-jour), [désinstaller](#désinstaller), [problèmes fréquents](#problèmes-fréquents).

## 1. Vérifier son ordinateur

| | Windows | Mac |
|---|---|---|
| Version | Windows 10 (22H2) ou Windows 11, 64 bits | macOS 14 Sonoma ou plus récent |
| Mémoire | 8 Go, 16 Go conseillés | 8 Go, 16 Go conseillés |
| Espace libre | 15 Go, plus trois fois la taille de vos mails | 15 Go, plus trois fois la taille de vos mails |

Où trouver ces informations :

- Windows : **Paramètres**, puis **Système**, puis tout en bas **Informations système** (ou **À propos de**).
- Mac : menu Pomme en haut à gauche, puis **À propos de ce Mac**.

Avec moins de 8 Go de mémoire, la lecture et la recherche marchent, mais les réponses de l'IA sont lentes et moins fiables.

Il faut Internet pour les téléchargements. Ensuite, Ibidem marche sans connexion.

## 2. Demander ses mails à Google

Commencez par là : Google met de quelques minutes à plusieurs jours à préparer le fichier. Les étapes sont les mêmes sur Windows et sur Mac.

1. Ouvrez [takeout.google.com](https://takeout.google.com) et connectez-vous au compte Gmail voulu.
2. Cliquez sur **Tout désélectionner**.
3. Descendez jusqu'à **Messagerie** (ou **Gmail**) et cochez la case.
4. Juste en dessous, cliquez sur le bouton qui commence par **Toutes les données**. Vérifiez que la case pour **inclure tous les messages** est cochée, puis validez. C'est ce qui garde tous vos mails avec tous leurs libellés. Si vous choisissez les libellés un par un, tous les autres mails manqueront.
5. Tout en bas, cliquez sur **Étape suivante**.
6. Choisissez l'envoi du lien de téléchargement par e-mail, une seule exportation, le type de fichier **.zip** et la taille **50 Go** (pour éviter que Google coupe le fichier en morceaux).
7. Cliquez sur **Créer une exportation**.
8. Quand le mail de Google arrive, téléchargez tous les fichiers proposés. Le lien marche environ une semaine et cinq fois au maximum.

Gardez les fichiers zip tels quels, sans les ouvrir. Si votre Mac les ouvre tout seul après le téléchargement, ce n'est pas grave : Ibidem lit aussi les fichiers `.mbox` qui se trouvent dans le dossier.

Google change parfois le nom de ses boutons. En cas de doute, suivez [son aide](https://support.google.com/accounts/answer/3024190?hl=fr).

Vous n'avez pas Gmail ? Ibidem ouvre aussi les fichiers `.mbox` et `.eml`, que beaucoup d'autres messageries savent exporter.

## 3. Installer sur Windows

### Ollama

Ollama est l'appli gratuite qui fait tourner l'IA sur votre ordinateur. Ibidem en a besoin pour répondre aux questions.

1. Allez sur [ollama.com/download](https://ollama.com/download) et téléchargez la version Windows.
2. Ouvrez le fichier `OllamaSetup.exe` et suivez l'installation.
3. Ollama démarre tout seul et reste ouvert en arrière-plan. Vous n'avez rien à régler dedans.

### Ibidem

1. Téléchargez **[Ibidem pour Windows](https://github.com/antonkergourlay/ibidem/releases/latest/download/Ibidem-Windows.exe)**.
2. Ouvrez le fichier `Ibidem-Windows.exe`, dans votre dossier Téléchargements.
3. Si Windows affiche « Windows a protégé votre ordinateur », cliquez sur **Informations complémentaires** (ou **Plus d'infos**), puis sur **Exécuter quand même**.
4. Suivez l'installation. Elle ne demande pas de mot de passe administrateur.
5. Ouvrez **Ibidem** depuis le menu Démarrer.

Pourquoi cet avertissement ? Windows l'affiche pour les applis dont l'auteur n'a pas acheté de signature. C'est le cas d'Ibidem, qui est gratuit. Téléchargez-le seulement avec le lien ci-dessus.

Passez ensuite à [l'étape 4](#4-ouvrir-ses-mails-dans-ibidem).

## 3. Installer sur Mac

### Ollama

Ollama est l'appli gratuite qui fait tourner l'IA sur votre ordinateur. Ibidem en a besoin pour répondre aux questions.

1. Allez sur [ollama.com/download](https://ollama.com/download) et téléchargez la version macOS.
2. Ouvrez le fichier `Ollama.dmg` et glissez Ollama dans **Applications**.
3. Ouvrez Ollama une fois depuis le dossier Applications. Vous n'avez rien à régler dedans.

### Ibidem

1. Téléchargez **[Ibidem pour Mac](https://github.com/antonkergourlay/ibidem/releases/latest/download/Ibidem-Mac.dmg)**. Le même fichier convient à tous les Mac, avec une puce Apple ou Intel.
2. Ouvrez `Ibidem-Mac.dmg` et glissez Ibidem dans **Applications**.
3. Ouvrez Ibidem depuis le dossier Applications. La première fois, macOS refuse et dit qu'il n'a pas pu vérifier l'appli. Fermez ce message, sans mettre l'appli à la corbeille.
4. Ouvrez le menu Pomme, puis **Réglages Système**, puis **Confidentialité et sécurité**. Descendez jusqu'à **Sécurité** et cliquez sur **Ouvrir quand même**.
5. Confirmez, puis tapez le mot de passe de votre Mac. Les fois suivantes, Ibidem s'ouvre normalement.

Pourquoi cet avertissement ? macOS l'affiche pour les applis dont l'auteur ne paie pas l'abonnement d'Apple pour les développeurs. C'est le cas d'Ibidem, qui est gratuit. Téléchargez-le seulement avec le lien ci-dessus.

## 4. Ouvrir ses mails dans Ibidem

![L'écran d'accueil d'Ibidem, avec le bouton pour ouvrir des fichiers](docs/screenshots/ibidem-accueil.png)

1. Cliquez sur **Ouvrir des fichiers mbox, eml, zip ou gz**.
2. Choisissez le fichier zip de Google. S'il y en a plusieurs, sélectionnez-les tous d'un coup : maintenez Ctrl (Windows) ou Cmd (Mac) en cliquant sur chacun.
3. Attendez que la boîte soit prête. Une grosse boîte peut prendre plusieurs minutes, une seule fois.
4. Une fenêtre propose d'activer la « recherche IA ». C'est facultatif : elle aide à retrouver un mail par son sujet, même sans le mot exact. Cliquez sur **Installer** (149 Mo à télécharger) ou sur **Plus tard**.

Vos mails s'affichent au centre, vos libellés à gauche. La recherche est en haut.

### Réunir plusieurs boîtes

Si l'export contient plusieurs fichiers, Ibidem peut afficher plusieurs boîtes à gauche. Une question ne porte que sur la boîte sélectionnée, donc mieux vaut les réunir :

1. Cliquez sur **Réunir les boîtes**, sous la liste. Le bouton indique leur nombre.
2. Cliquez sur **Réunir** et attendez la fin.

Un mail présent dans plusieurs boîtes n'est gardé qu'une fois. Vos fichiers de départ ne changent pas.

![Quatre boîtes ouvertes et le bouton Réunir les 4 boîtes](docs/screenshots/ibidem-reunir.png)

## 5. Choisir le modèle et poser une question

Le modèle est le « cerveau » de l'IA. Il se télécharge une seule fois.

1. Cliquez sur **Discuter**, en haut de la fenêtre.
2. Ibidem regarde la mémoire de l'ordinateur et marque un modèle **Conseillé**. Cliquez sur **Télécharger** à côté.
3. À la fin du téléchargement, écrivez votre question en bas du panneau et appuyez sur Entrée.

![La liste des modèles, avec celui conseillé en premier](docs/screenshots/ibidem-modele.png)

| Mémoire de l'ordinateur | Modèle conseillé | Téléchargement |
|---|---|---|
| 16 Go et plus | Qwen 3.5 9B | 6,6 Go |
| 8 à 15 Go | Qwen 3.5 4B | 3,4 Go |
| moins de 8 Go | Qwen 3.5 2B | 2,7 Go |

Trois questions pour commencer :

- « Retrouve ma dernière facture d'internet »
- « Qui m'a le plus écrit cette année ? »
- « Quand est mon rendez-vous chez le dentiste ? »

Une question précise marche mieux qu'une question large : « Quels rendez-vous dans mes derniers mails ? » peut en oublier.

Sans carte graphique, une réponse peut prendre plusieurs minutes. Avec une carte graphique ou un Mac récent, c'est plus rapide.

La réponse indique les mails dont elle vient. Cliquez dessus pour vérifier : l'IA se trompe parfois, surtout sur les montants et les dates.

Les conversations ne sont pas enregistrées. Elles disparaissent quand vous fermez l'appli.

## Mettre à jour

Fermez Ibidem, téléchargez la nouvelle version avec le même lien et installez-la comme la première fois.

- Windows : si l'installeur trouve l'ancienne version, choisissez **Ne pas désinstaller** ou **Ajouter/Réinstaller un composant**.
- Mac : quand macOS demande quoi faire de l'ancienne appli, cliquez sur **Remplacer**.

Vos boîtes déjà ouvertes sont conservées.

## Désinstaller

Windows : **Paramètres**, puis **Applications**, puis **Applications installées** (ou **Applications et fonctionnalités**). Trouvez Ibidem et cliquez sur **Désinstaller**. Cochez « Supprimer les données de l'application » pour effacer aussi la copie des mails faite par Ibidem.

Mac : mettez Ibidem à la corbeille depuis le dossier Applications. Pour effacer aussi la copie des mails, ouvrez le Finder, menu **Aller**, puis **Aller au dossier**, collez `~/Library/Application Support/com.mboxchat.app` et mettez ce dossier à la corbeille.

Ollama se désinstalle à part, de la même façon. Ses modèles prennent plusieurs gigaoctets et se trouvent dans le dossier `.ollama` de votre dossier personnel.

Les fichiers téléchargés chez Google restent où vous les avez mis. Ils contiennent tous vos mails : gardez-les en lieu sûr ou supprimez-les.

## Problèmes fréquents

**Windows bloque l'appli et ne propose pas « Exécuter quand même ».** Sur certains PC avec Windows 11, le « Contrôle intelligent des applications » bloque les applis sans signature et n'accepte pas d'exception. La seule solution est de le désactiver dans l'appli **Sécurité Windows**, rubrique **Contrôle des applications et du navigateur**. Il protège tout l'ordinateur, donc réfléchissez-y avant.

**« Ouvrir quand même » n'apparaît pas sur le Mac.** Essayez d'abord d'ouvrir Ibidem, puis retournez dans les réglages : le bouton reste affiché environ une heure.

**Le panneau dit « Installez Ollama pour discuter » alors qu'il est installé.** Ollama est fermé. Ouvrez-le depuis le menu Démarrer (Windows) ou le dossier Applications (Mac). Ibidem le retrouve tout seul après quelques secondes.

**Le texte d'un mail est trop petit.** Utilisez les loupes − et + au-dessus du mail. Pour élargir une colonne, faites glisser la ligne qui la sépare de la suivante.

**Les réponses sont très lentes.** Fermez les autres applis, ou prenez un modèle plus petit : dans la liste en haut du panneau, choisissez **Autres modèles…**.

**La réponse est fausse ou incomplète.** Précisez la question avec un nom, un mois ou un sujet, et vérifiez dans les mails cités.

**Il manque des mails ou des libellés.** L'export n'était sans doute pas complet. Refaites l'étape 2 en vérifiant que tous les messages sont inclus.

**« Il n'y a pas assez d'espace disque ».** Ibidem fait une copie des mails contenus dans le zip. Libérez de la place, puis ouvrez le fichier à nouveau.

**« L'archive ne contient aucun fichier mbox ».** Ce zip ne contient pas de mails. Vérifiez que **Messagerie** était cochée et essayez les autres fichiers envoyés par Google.

## Crédits et licence

Ibidem est une version modifiée de [Mbox Viewer](https://github.com/baptgb/mbox-viewer), créé par Baptiste Gouby. La lecture et la recherche des mails viennent de son travail. Ibidem ajoute la discussion avec une IA locale, la réunion des boîtes, le zoom sur les mails et les colonnes réglables.

Les deux projets sont sous [licence MIT](LICENSE) : vous pouvez utiliser, modifier et partager le code en gardant cette licence.

*Ibidem* veut dire « au même endroit » en latin, comme le « ibid. » des notes de bas de page. Les mails restent au même endroit, et chaque réponse renvoie aux siens.

---

## Partie technique

Cette partie est pour les personnes qui veulent modifier l'appli ou la construire elles-mêmes.

Ibidem est écrit avec Tauri 2 : le moteur en Rust dans `src-tauri/`, l'interface en React et TypeScript dans `src/`. La discussion est dans `src-tauri/src/chat/` et `src/components/ChatPanel.tsx`.

### Construire sur un Mac

```sh
bash installer-mac.sh
```

Le script télécharge Node et Rust dans le dossier `.outils`, construit l'appli et la met dans Applications. Il faut environ 8 Go libres et les outils de développement d'Apple, qu'il propose d'installer s'ils manquent.

### Développer

Il faut Node 22 et Rust 1.94 ou plus récents, avec les [outils demandés par Tauri](https://tauri.app/start/prerequisites/) pour votre système.

```sh
npm ci
npm run tauri dev        # l'appli en développement
npm run tauri build      # l'appli et son installeur
npx tsc --noEmit && npx vitest run
cd src-tauri && cargo test
```

Pour essayer la discussion sans modèle, lancez `python3 scripts/fake-ollama.py 11999`, puis l'appli avec la variable `IBIDEM_OLLAMA_PORT=11999`.

### Vie privée, côté code

- La discussion ne passe que par `127.0.0.1` (Ollama). L'adresse n'est pas réglable et les modèles `:cloud` sont refusés.
- Le modèle a quatre outils, tous en lecture : chercher, lire, compter, trouver un contact.

La documentation d'origine est dans [README-mbox-viewer.md](README-mbox-viewer.md). Les choix et les pièges connus sont dans [CONTEXTE.md](CONTEXTE.md), les règles de code dans [CLAUDE.md](CLAUDE.md).
