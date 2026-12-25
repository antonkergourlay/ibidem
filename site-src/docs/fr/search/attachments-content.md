---
title: Chercher dans les pièces jointes
description: Mbox Viewer {{version}} indexe le texte des pièces jointes PDF, Office, OpenDocument, RTF, texte et HTML, et l'opérateur attachment cherche dans ce texte.
section: search
order: 6
updated: 2026-12-02
published: 2026-12-02
related:
  - search/operators
  - search/dates-sizes-attachments
  - reading/attachments
  - about/limits
  - mcp/tools
screenshots:
  - file: attachment-match.png
    alt: >-
      La recherche attachment:percentile trouve un message, dont la ligne porte le badge In
      attachment (interface en anglais). Le volet de lecture indique que la recherche correspond au
      texte d'une pièce jointe et liste le fichier Q3_report_draft.pdf.
    caption: >-
      Le badge et la ligne au-dessus des pièces jointes montrent que le mot percentile ne figure que
      dans le PDF.
faq:
  - q: Mbox Viewer cherche-t-il dans le contenu des pièces jointes ?
    a: >-
      Oui. Depuis la version 0.6.0, l'application extrait le texte des pièces jointes PDF, Word,
      PowerPoint, Excel, OpenDocument, RTF, texte brut, CSV, Markdown, HTML et `.eml` pendant
      l'indexation, et un mot de recherche ordinaire trouve aussi ce texte.
  - q: Comment chercher seulement dans les pièces jointes ?
    a: >-
      Utilisez l'opérateur `attachment:`. `attachment:facture` trouve le mot dans le texte d'une
      pièce jointe, et `attachment:"bon de commande"` trouve l'expression exacte. L'objet et le
      corps du message sont alors laissés de côté.
  - q: Pourquoi mes boîtes mail ont-elles été réindexées après la mise à jour 0.6.0 ?
    a: >-
      La version 0.6.0 a changé le format de l'index pour y ranger le texte des pièces jointes.
      Chaque boîte mail affiche une fois **Index à reconstruire** et se réindexe à partir de son
      fichier la première fois que vous l'ouvrez. Vos tags et vos dossiers virtuels restent en place.
  - q: Mbox Viewer lit-il les PDF scannés ou les images ?
    a: >-
      Non. L'application lit la couche de texte d'un fichier et ne fait aucune reconnaissance de
      caractères. Un PDF scanné sans couche de texte, une photo ou une capture d'écran n'ajoute
      aucun texte cherchable.
  - q: Que signifie le badge « Dans une pièce jointe » de la liste des messages ?
    a: >-
      Il signale un message qui correspond à votre recherche seulement par le texte d'une de ses
      pièces jointes. L'objet, les adresses et le corps de ce message ne contiennent pas les mots
      tapés.
  - q: Y a-t-il une limite de taille pour les pièces jointes ?
    a: >-
      Oui. L'application lit une pièce jointe de 20 Mio au plus et indexe les 2 premiers Mio du texte
      extrait. Un fichier PDF, Office ou OpenDocument plus grand reste trouvable par son nom avec
      `filename:`, mais son contenu n'est pas indexé. Un fichier texte, CSV, Markdown, HTML ou RTF
      plus grand est lu sur ses 20 premiers Mio.
  - q: L'extraction du texte envoie-t-elle mes fichiers quelque part ?
    a: >-
      Non. L'application fait l'extraction elle-même sur votre ordinateur. Elle n'utilise ni modèle,
      ni programme externe, ni connexion réseau. Le texte rejoint l'index local à côté des autres
      champs.
  - q: Une pièce jointe abîmée peut-elle faire planter l'application ?
    a: >-
      Non. Quand un fichier est corrompu, chiffré ou dans un format inconnu, l'application ignore
      son contenu et passe à la pièce jointe suivante. Le message reste cherchable par ses autres
      champs.
  - q: Un agent IA peut-il lire le texte d'une pièce jointe ?
    a: >-
      Oui. L'outil MCP `get_attachment_text` renvoie le texte extrait d'une pièce jointe. Il en
      renvoie 200 000 caractères au plus. Il fonctionne sur les boîtes mail partagées et ne demande aucune
      autorisation supplémentaire.
---

Depuis la version 0.6.0, Mbox Viewer cherche aussi dans le texte des pièces jointes. Pendant
l'indexation d'une boîte mail, l'application ouvre chaque pièce jointe PDF, Office, OpenDocument,
RTF, texte ou HTML, en extrait le texte et le range dans l'index. Un mot ordinaire retrouve alors un
contrat cité seulement dans un PDF, et l'opérateur `attachment:` limite la recherche à ce texte.
Tout se passe sur votre ordinateur.

## Quels formats de pièces jointes sont lus ?

| Format | Extensions | Ce qui est indexé |
|---|---|---|
| PDF | `.pdf` | La couche de texte de chaque page |
| Word | `.docx` | Le texte du document, tableaux compris |
| PowerPoint | `.pptx` | Le texte des diapositives |
| Excel | `.xlsx` | Le texte et les nombres des cellules |
| OpenDocument | `.odt`, `.ods`, `.odp` | Le texte du document, du tableur ou de la présentation |
| Texte enrichi | `.rtf` | Le texte du document, sans sa mise en forme |
| Texte brut | `.txt`, `.csv`, `.md` | Le texte lui-même |
| HTML | `.html`, `.htm` | Le texte visible, converti comme un corps HTML |
| E-mail | `.eml` | Le texte du message joint |

L'application reconnaît un format à partir du type de contenu de la pièce jointe et de son
extension. Les autres fichiers (images, sons, vidéos, archives et anciens formats `.doc`, `.xls`
et `.ppt`) restent trouvables par leur nom avec `filename:`. Leur contenu n'est pas indexé.

## Comment chercher dans les pièces jointes ?

Un mot ordinaire cherche dans tous les champs, y compris dans le texte des pièces jointes. Quand
vous triez par pertinence, chaque message qui correspond par son objet, ses adresses ou son corps
passe avant les messages trouvés seulement par le texte d'une pièce jointe. Une longue lettre
d'information qui cite votre mot une fois reste donc au-dessus d'un PDF qui le répète.

| Requête | Trouve |
|---|---|
| `budget` | « budget » dans l'objet, les adresses, le corps, les noms ou le texte des pièces jointes |
| `attachment:budget` | « budget » dans le texte d'une pièce jointe seulement |
| `attachment:"bon de commande"` | l'expression exacte dans le texte d'une pièce jointe |
| `-attachment:brouillon` | les messages dont les pièces jointes ne contiennent pas « brouillon » |
| `from:olivia attachment:contrat` | les messages d'Olivia avec « contrat » dans une pièce jointe |

`attachment:` cherche dans le contenu d'un fichier, alors que `filename:` cherche dans son nom.
Combinez-les pour viser un type de fichier. La requête `filename:pdf attachment:signature`
trouve « signature » dans les fichiers PDF.

## Comment voir où une pièce jointe correspond ?

Quand un message correspond seulement par une pièce jointe, sa ligne dans la liste des messages
porte le badge **Dans une pièce jointe**. L'extrait sous l'objet vient alors du texte de la pièce
jointe et non du corps. Les mots trouvés y sont surlignés. Quand le corps correspond aussi,
l'extrait vient du corps et la ligne ne porte pas de badge.

Ouvrez le message pour voir la pièce jointe dans le volet de lecture. Une ligne au-dessus des
pièces jointes indique « Votre recherche correspond au texte d'une pièce jointe de ce message. »
Les boutons **Ouvrir** et **Enregistrer…** donnent accès au fichier lui-même, comme l'explique
la page [Pièces jointes](/docs/reading/attachments).

<!-- screenshot: attachment-match.png -->

## Pourquoi ma boîte mail se réindexe-t-elle après la mise à jour ?

Le texte des pièces jointes occupe un nouveau champ de l'index, et la version 0.6.0 utilise donc
un nouveau format d'index. La première fois que vous ouvrez une boîte mail après la mise à jour,
l'application affiche **Index à reconstruire** et indexe de nouveau le fichier. Une boîte de
quelques gigaoctets prend à peu près le temps de sa première indexation. Les pièces jointes PDF
et Office ajoutent un peu de temps, car l'application les lit une à une.

> Remarque : La reconstruction lit votre fichier `.mbox` et ne le modifie jamais. Les tags et les
> dossiers virtuels sont liés au Message-ID de chaque message et restent en place.

## Quelles limites s'appliquent ?

L'application borne le travail sur chaque pièce jointe pour garder une indexation rapide et un
index léger.

| Élément | Limite | Au-delà |
|---|---|---|
| Taille d'une pièce jointe lue | 20 Mio | Un fichier PDF, Office ou OpenDocument est ignoré et son nom reste cherchable. Un fichier texte, CSV, Markdown, HTML ou RTF est lu sur ses 20 premiers Mio. |
| Texte indexé par pièce jointe | 2 Mio | La suite du texte est ignorée. |
| Pièces jointes lues par message | 64 | Les pièces jointes suivantes gardent un nom cherchable. |
| Texte de pièces jointes indexé par message | 8 Mio | Le texte des pièces jointes suivantes est ignoré. |
| Texte de pièces jointes gardé pour les extraits, par message | 64 Kio pour toutes les pièces jointes ensemble | Une correspondance plus loin trouve le message, et la ligne montre le début du corps au lieu d'un extrait. |
| Travail sur un PDF | 64 Mio de contenu décompressé et 10 secondes | Le texte lu jusque-là est indexé. |
| Pages scannées et images | Aucun texte | L'application ne fait pas de reconnaissance de caractères. |
| Fichiers chiffrés ou protégés par mot de passe | Aucun texte | Le contenu est ignoré. |
| Texte masqué | Exclu | Le texte Word marqué masqué et le texte OpenDocument en `display: none` ne sont pas indexés. |

Un fichier corrompu ou inhabituel n'arrête jamais l'indexation. L'application abandonne cette
pièce jointe, garde le reste du message et continue.

## Un agent IA ou un script peut-il lire ce texte ?

Oui. L'outil MCP `get_attachment_text` renvoie le texte extrait d'une pièce jointe à partir de
l'identifiant du message et de l'`attachment_index` que liste `get_message`. Il renvoie 20 000
caractères par défaut et 200 000 au plus. La ligne de commande donne le même texte avec
`mbox-viewer --attachment-text <mailbox> <id> <index>`. La
[Référence des outils](/docs/mcp/tools) et la page [Ligne de commande](/docs/about/command-line)
donnent les détails.
