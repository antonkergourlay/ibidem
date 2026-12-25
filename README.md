# Mbox Chat

Lire, chercher et interroger un export de boîte mail, sans que rien ne quitte l'ordinateur.

C'est une version modifiée de [Mbox Viewer](https://github.com/baptgb/mbox-viewer) de Baptiste Gouby (licence MIT). Ce qui est ajouté : un panneau pour discuter avec ses mails, avec un modèle d'IA qui tourne sur l'ordinateur grâce à [Ollama](https://ollama.com).

## Installer sur Mac

1. Installer Ollama depuis https://ollama.com/download et l'ouvrir une fois.
2. Ouvrir le Terminal, taper `bash ` (avec l'espace), glisser le fichier `installer-mac.sh` dans la fenêtre, puis Entrée.
3. L'appli s'ouvre toute seule à la fin. La première construction prend plusieurs minutes et environ 8 Go d'espace.

Si le script signale qu'il manque les outils d'Apple, accepter leur installation puis relancer la même commande.

Pour mettre à jour : dézipper la nouvelle version à côté de l'ancienne et relancer la même commande depuis le nouveau dossier. Les boîtes déjà ouvertes sont conservées.

Une fois l'appli installée, le dossier du projet peut être supprimé si on ne compte pas modifier le code.

## Utiliser

1. Exporter ses mails sur https://takeout.google.com (cocher seulement « Messagerie »).
2. Glisser le fichier zip dans la fenêtre. Les autres boîtes marchent aussi si elles exportent en `.mbox` ou `.eml`.
3. Si l'export est en plusieurs zips et que chacun donne une boîte, cliquer sur « Réunir les archives » sous la liste des boîtes. Les doublons sont écartés.
4. Cliquer sur « Discuter ». L'appli regarde la mémoire de l'ordinateur et propose un modèle :

| Mémoire | Modèle conseillé | Téléchargement |
|---|---|---|
| 16 Go et plus | Qwen 3.5 9B | 6,6 Go |
| 8 à 15 Go | Qwen 3.5 4B | 3,4 Go |
| moins de 8 Go | Qwen 3.5 2B | 2,7 Go |

Le modèle se change à tout moment en haut du panneau.

La recherche « par le sens » (bouton Recherche IA) est à part : un petit modèle de 149 Mo. Une fois installé, la discussion s'en sert aussi.

## Vie privée

- Pour la discussion, l'appli ne parle qu'à Ollama sur cet ordinateur (`127.0.0.1`). L'adresse n'est pas réglable.
- Les modèles qu'Ollama ferait tourner sur ses serveurs (`:cloud`) sont refusés.
- Le modèle peut chercher et lire. Il ne peut rien envoyer, modifier ni supprimer.
- Les conversations ne sont pas enregistrées : elles disparaissent à la fermeture.

## Limites connues

- Un petit modèle se trompe parfois. Chaque réponse liste les mails cités : un clic pour vérifier.
- Pas encore de version Windows ou Linux préparée.
- Dans certains écrans, le nom « Mbox Viewer » du projet d'origine apparaît encore.

## Code

Le moteur du chat est dans `src-tauri/src/chat/`, le panneau dans `src/components/ChatPanel.tsx` et `src/chatStore.ts`. `CLAUDE.md` décrit le projet pour Claude Code.
