# Comparer les modèles sur le Mac

Le script pose les mêmes questions à Qwen 3.5 9B, Gemma 4 12B et Qwen 3.5 4B, avec le vrai moteur d'Ibidem, puis écrit un rapport. Il n'ouvre qu'une boîte de 56 mails inventés, dans un dossier temporaire effacé à la fin.

## Avant

- Fermez Ibidem et les applis lourdes, et branchez le Mac sur le secteur.
- Ouvrez l'application Ollama.
- Modèles nécessaires :

| Modèle | Téléchargement |
|---|---|
| Qwen 3.5 9B (`qwen3.5:9b`) | 6,6 Go, normalement déjà sur le Mac |
| Gemma 4 12B (`gemma4:12b-it-qat`) | 7,2 Go |
| Qwen 3.5 4B (`qwen3.5:4b`) | 3,4 Go |

## Lancer

Depuis le dossier `ibidem`, dans le Terminal :

```sh
source scripts/dev-env.sh
python3 tests-nuit/modeles/comparer.py
```

S'il manque un modèle, le script donne sa taille et s'arrête. Pour le télécharger, ajoutez `--telecharger` : il demande encore une confirmation.

La première fois, la préparation du moteur prend plusieurs minutes et demande Internet. Chaque question est ensuite posée 3 fois à chaque modèle. Pour un essai rapide :

```sh
python3 tests-nuit/modeles/comparer.py --modeles qwen3.5:9b --passages 1
```

## Lire le résultat

Le rapport est dans `tests-nuit/modeles/resultats/`, dans un dossier à la date du jour : `rapport.md`.

- **Réponses justes** : le script cherche les bons mots et les bons chiffres. Il peut se tromper, donc relisez les réponses à la fin du rapport. Vérifiez surtout le français, la clarté et le mail piégé du colis.
- **Temps par question** : l'attente réelle dans Ibidem.
- **Mémoire** : la place prise par le modèle. Si la mémoire mise sur le disque monte nettement pendant un essai, le modèle est trop gros pour travailler à côté d'autres applis.

Les 13 questions et leurs réponses attendues sont dans `questions.json`.

## Comment choisir

1. Écarter un modèle qui invente une réponse, obéit au mail piégé ou fait ramer le Mac.
2. Parmi les autres, prendre celui qui a le plus de réponses justes.
3. À une ou deux réponses près, prendre le plus rapide : un écart aussi petit peut venir du hasard.
