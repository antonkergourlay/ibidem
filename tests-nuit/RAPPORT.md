# Rapport de la nuit du 26 décembre 2026

## En bref

- **L'interface est refaite sur les cinq points demandés** : points de couleur, colonnes étroites, bulle de recherche, filtres, bouton clair / sombre.
- **Les tests n'ont trouvé aucun plantage.** Les trois bugs corrigés dans la nuit et les sept défauts restants, corrigés le lendemain matin, sont décrits plus bas.
- **La comparaison des trois modèles est prête à lancer** sur le Mac. Aucun modèle n'y a été téléchargé.
- **Les tests n'ont pas tourné sur Mac ni sur Windows.** Tout a été vu sous Linux, avec des mails inventés, et l'IA était imitée pendant les tests de l'appli.

Tout est sur la branche `tests-nuit`, un commit par changement. Rien n'est envoyé sur GitHub, aucun fichier personnel n'est supprimé. Le dossier ne contenait aucune modification non commitée au moment de créer la branche.

## 1. Interface

### Points de couleur

Chaque couleur garde le même sens partout : bleu pour les non lus, ambre pour les suivis, turquoise pour les pièces jointes, violet pour l'IA, indigo pour les dossiers. Un libellé ou une personne garde sa couleur d'une section à l'autre. Avant à gauche, après au milieu et à droite :

![Avant et après, écran complet](captures/avant-apres-ecran.png)

### Bulle de recherche

Elle devient une carte sur toute la largeur, avec un texte plus court et une icône lisible. Elle n'apparaît plus après un simple clic sur un libellé, où elle n'apprenait rien. Avant à gauche, puis la nouvelle carte, puis un clic sur un libellé :

![Bulle avant et après](captures/avant-apres-bulle.png)

### Filtres

- Le bouton « Filtrer » est écrit en toutes lettres et affiche le nombre de filtres actifs.
- Trois filtres rapides : Non lus, Avec pièce jointe, Suivis.
- Les dates se choisissent dans une liste, à la place du graphique.
- Chaque filtre actif est une pastille qu'on retire d'un clic, avec « Tout effacer ».
- Dans une colonne étroite, « Enregistrer » reste écrit à côté du tri.

![Filtres avant et après](captures/avant-apres-filtres.png)

### Mode clair et mode sombre

Il n'y avait pas de bouton : l'appli suivait seulement l'ordinateur. Une lune ou un soleil est maintenant en haut à droite. Les Paramètres proposent aussi « Comme l'ordinateur », « Claire » ou « Sombre ».

![Paramètres avant et après](captures/avant-apres-parametres.png)

![Quatre écrans en mode sombre](captures/theme-sombre.png)

### Largeurs

La liste des mails a été vérifiée de 240 à 600 pixels, en français et en anglais, et la fenêtre de 900 à 1680 pixels, avec et sans la discussion. Deux défauts corrigés :

- La vue Personnes coupait ses colonnes et pouvait cacher les noms. Elle en affiche maintenant moins quand la place manque.

![Personnes avant et après](captures/avant-apres-personnes.png)

- « J'écoute… » tient en entier pendant la dictée.

![Dictée avant et après](captures/avant-apres-dictee.png)

## 2. Tests

### Bugs corrigés

1. Des erreurs s'affichaient en anglais : fichier introuvable, accès refusé, boîte modifiée, pièce jointe bloquée.
2. Une recherche trop vague donnait aussi une phrase en anglais.
3. Une archive zip abîmée s'ouvrait vide ou incomplète sans rien dire. Un avis prévient maintenant que des mails peuvent manquer.

![Avis pour une archive abîmée](captures/archive-abimee.png)

### Ce qui a été essayé

| Sujet | Vérifié |
|---|---|
| Import | 20 exports, dont 100 000 mails, des zips, des fichiers vides, abîmés ou piégés |
| Lecture | Accents, anciens encodages, japonais, russe, arabe, emoji, HTML lourd, 25 pièces jointes, mail piégé |
| Recherche et filtres | Une quarantaine de recherches, chaque filtre, retrait un par un |
| Boutons | Tri, tags, dossiers, clic droit, sélection multiple, zoom, thème, réglages, Personnes, retirer et rouvrir une boîte |
| Clavier | j, k, flèches, Entrée, Échap, /, ?, t, Ctrl+A, Maj+Entrée |
| Chat | Ollama éteint, rallumé sans relancer l'appli, coupé en pleine conversation, réponses vides ou en erreur |

Tests automatiques sur la version réunie, sept corrections comprises : 638 tests d'interface et 63 parcours dans le navigateur réussis. Côté moteur, seuls 2 tests échouent, parce que la machine de test tourne en administrateur. Ils échouaient déjà avant cette nuit.

### Performances

Mesurées sur un serveur Linux à 4 cœurs et 16 Go de mémoire. Un portable donnera d'autres chiffres.

| Mesure | Résultat |
|---|---|
| Ouvrir une boîte de 100 000 mails (1 Go) la première fois | 12,8 s, 395 Mo de mémoire au plus |
| La rouvrir ensuite | 0,6 s |
| Chercher dans ces 100 000 mails | 4 à 24 ms en général, 57 ms au pire |
| Ouvrir un mail | 62 ms en général, 112 ms au pire |
| Faire défiler la liste | environ 58 images par seconde |

## 3. Les sept défauts, corrigés le matin

| Défaut | Maintenant |
|---|---|
| La recherche restait active quand on changeait de boîte, qui semblait vide | Elle se vide, et la nouvelle boîte s'affiche en entier |
| Une très grosse image dans un mail faisait disparaître son texte | Le texte reste, une note remplace l'image |
| Un mail énorme figeait l'appli environ 4 secondes | Son texte s'affiche tout de suite, avec un bouton « Afficher le mail complet (lent) » |
| Un fichier qui n'est pas une boîte mail s'ouvrait vide | Un message dit que ce n'est pas une boîte mail, et rien n'est ajouté |
| Quelques messages rares restaient en anglais | Ils sont traduits |
| Une barre de défilement restait visible par-dessus une fenêtre | Elle est cachée tant qu'une fenêtre est ouverte |
| Un mail très compliqué s'affichait vide | Son texte s'affiche |

Ce qui reste :

- Le bouton « Afficher le mail complet » fige encore l'appli quelques secondes.
- Un fichier de plus de 64 Mo, ou un `.gz`, qui n'est pas une boîte mail n'est pas toujours refusé.
- Les erreurs écrites par Ollama lui-même restent en anglais, entre parenthèses.
- La barre de défilement n'a été vue et corrigée que sous Linux.

## 4. Comparaison des modèles

Le modèle conseillé dépend maintenant de l'ordinateur, comme choisi hier soir : Gemma 4 12B sur un Mac à puce Apple avec 16 Go ou plus, Qwen 3.5 4B sur les autres ordinateurs dès 8 Go, Qwen 3.5 2B en dessous.

Pour comparer Qwen 3.5 9B, Gemma 4 12B et Qwen 3.5 4B, un script pose 13 questions sur 56 mails inventés et mesure les réponses justes, le temps et la mémoire. Mode d'emploi : [modeles/LISEZMOI.md](modeles/LISEZMOI.md).

- Il manquera sans doute deux modèles sur le Mac : Gemma 4 12B (7,2 Go) et Qwen 3.5 4B (3,4 Go). Le script annonce la taille et demande une confirmation avant tout téléchargement.
- Il a été essayé en entier sous Linux avec Qwen 3.5 4B seulement : 10 réponses justes sur 13.

## 5. Choix prudents

- Les boutons principaux et les fonds restent en noir, blanc et gris. La couleur reste en petits points.
- Un mail HTML garde son fond blanc en mode sombre, pour que son texte reste lisible.
- « Non lus » et « Suivis » n'apparaissent que si la boîte contient cette information.
- Les captures du README ne sont pas refaites, sauf celle du modèle conseillé : elles attendent la validation de l'interface.

## 6. Propositions

Rendre la recherche du chat moins stricte. Aujourd'hui, elle s'arrête au premier mail qui contient tous les mots et rate ceux qui y sont liés. Le changement est prêt, mais pas ajouté, car le gain n'est net qu'avec Qwen 3.5 4B :

| Modèle | Réponses justes, recherche actuelle | Réponses justes, moins stricte | Temps moyen par question |
|---|---|---|---|
| Qwen 3.5 4B (3 passages) | 28 sur 39 | 34 sur 39 | 22,8 s puis 23,5 s |
| Qwen 3.5 9B (1 passage) | 10 sur 13 | 10 sur 13 | 41,8 s puis 47,6 s |
| Gemma 4 12B (1 passage) | 11 sur 13 | 12 sur 13 | 79,4 s puis 68,4 s |

Ces essais viennent d'un serveur Linux sans carte graphique, avec 56 mails inventés. Un seul passage ne suffit pas à départager Qwen 9B et Gemma. Le mieux est de décider après la comparaison sur le Mac.

Un défaut reste dans tous les cas : à « Quels rendez-vous sont prévus dans mes derniers mails ? », les trois modèles donnent l'ancienne date d'un rendez-vous déplacé.

## 7. Pas testé

- **Windows** : l'installation, l'ouverture, les fenêtres de fichiers, les pièces jointes, le zoom, les couleurs des menus.
- **Mac** : la version de la nuit y est installée depuis le matin, mais son usage n'y est pas encore vérifié. À regarder en premier : la barre de titre qui suit le mode clair ou sombre, les menus déroulants, le zoom au pincement.
- **L'IA dans l'appli** : une vraie réponse, l'installation automatique d'Ollama, le téléchargement d'un modèle.
- **La recherche IA et la dictée** avec une vraie voix.
- L'ouverture d'une pièce jointe dans un autre logiciel, le glisser-déposer d'un fichier et la vérification des mises à jour.
- Un vrai export Gmail en français : le filtre « Suivis » reconnaît « Starred » et « Suivis », mais pas « Messages suivis ». Et au-delà de 16 libellés, des couleurs se répètent.

Pour refaire les faux exports : `python3 tests-nuit/outils/genere_exports.py DOSSIER`.
