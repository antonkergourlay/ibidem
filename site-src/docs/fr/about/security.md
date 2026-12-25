---
title: Vérification de sécurité
description: Les dépendances de Mbox Viewer et son image Docker sont vérifiées chaque jour. Voyez ce qui est contrôlé et ce que devient un problème trouvé.
section: about
order: 3
updated: 2026-12-08
related:
  - about/privacy
  - about/build-from-source
  - command-line/docker
faq:
  - q: La vérification modifie-t-elle l'application que j'ai installée ?
    a: >-
      Non. Elle vérifie le code source sur GitHub et l'image Docker publiée. Les mises à jour
      courantes des dépendances sont fusionnées automatiquement une fois les tests réussis ; comme
      toute autre correction, elles vous parviennent avec la version suivante.
  - q: Pourquoi un problème reste-t-il ouvert ?
    a: >-
      Un problème reste ouvert tant que la correction n'est pas fusionnée. Soit aucune version
      corrigée n'existe encore (la colonne « Fixed in » indique alors qu'aucune n'est connue), soit
      la mise à jour est encore en relecture. Un problème accepté est listé à part, avec sa raison
      et sa date d'expiration.
  - q: Puis-je lancer les mêmes vérifications ?
    a: >-
      Oui. La section
      [Comment lancer les mêmes vérifications ?](#comment-lancer-les-memes-verifications) donne les
      commandes pour un terminal. Les quatre outils sont gratuits et ne demandent aucun compte.
  - q: À quelle fréquence la vérification tourne-t-elle ?
    a: >-
      Elle tourne une fois par jour à 05:17 UTC. Le mainteneur peut aussi la lancer à la main.
  - q: Un problème signalé veut-il dire que l'application est vulnérable ?
    a: >-
      Pas toujours. Il signifie qu'une version utilisée par l'application correspond à un avis de
      sécurité publié. Reste à savoir si l'application utilise le code concerné, et c'est ce
      qu'explique la raison d'un problème accepté.
  - q: Pourquoi l'image Docker est-elle analysée à part ?
    a: >-
      Ses paquets système viennent de l'image de base Debian, que les listes de dépendances de
      l'application ne couvrent pas. Ces paquets sont rafraîchis chaque semaine, alors que
      l'application contenue dans l'image ne change qu'à chaque version publiée.
  - q: Que se passe-t-il quand un outil d'analyse échoue ?
    a: >-
      Le rapport le dit, et les problèmes de cet outil sont repris du rapport précédent au lieu
      d'être comptés comme corrigés.
  - q: Comment signaler une vulnérabilité ?
    a: >-
      Suivez le fichier `SECURITY.md` à la racine du dépôt. Ne décrivez pas le problème dans une
      issue publique : demandez d'abord un canal privé.
---

Chaque jour, les dépendances de Mbox Viewer et son image Docker sont confrontées aux bases
publiques de vulnérabilités connues. Le rapport daté se trouve dans le dossier
[docs/security](https://github.com/baptgb/mbox-viewer/tree/main/docs/security) du dépôt.

## Qu'analyse la vérification de sécurité ?

| Outil | Ce qu'il lit | Ce qu'il signale |
|---|---|---|
| cargo-deny | Les dépendances Rust | Les avis RustSec, les crates retirées (yanked) ou plus maintenues, les licences hors de la liste autorisée et les crates d'une source inconnue |
| OSV-Scanner | Les dépendances Rust et JavaScript | Les vulnérabilités connues de la base OSV, qui inclut la GitHub Advisory Database |
| npm audit | Les dépendances JavaScript de l'interface | Les avis npm |
| Trivy | L'image Docker publiée, `ghcr.io/baptgb/mbox-viewer:latest` | Les vulnérabilités connues des paquets système de l'image. Le rapport liste celles de gravité moyenne ou plus et compte les autres. |
| Dependabot | Les pull requests et les alertes que Dependabot ouvre sur le dépôt | Ses pull requests ouvertes et fusionnées, et ses alertes ouvertes |

Trivy couvre ce que les listes de dépendances ne montrent pas, c'est-à-dire les paquets système de
l'image.

## Quand tourne-t-elle ?

Elle tourne une fois par jour à 05:17 UTC. Le mainteneur peut aussi la lancer à la main à tout moment.

## Où se trouve le rapport ?

| Fichier | Ce qu'il contient |
|---|---|
| [docs/security/README.md](https://github.com/baptgb/mbox-viewer/blob/main/docs/security/README.md) | L'état actuel : chaque outil avec son statut et sa version, les problèmes ouverts, les pull requests de Dependabot, ce qui a été corrigé depuis le rapport précédent et les problèmes acceptés. |
| [docs/security/journal](https://github.com/baptgb/mbox-viewer/tree/main/docs/security/journal) | Un fichier par mois, avec une ligne par jour qui donne le nombre de problèmes ouverts, nouveaux et corrigés et une courte note. Le journal garde les douze derniers mois. |
| [docs/security/accepted.json](https://github.com/baptgb/mbox-viewer/blob/main/docs/security/accepted.json) | Les problèmes que le mainteneur accepte, chacun avec une raison et une date d'expiration. |

Le rapport et le journal sont rédigés en anglais.

## Que devient un problème trouvé ?

1. Quand une version corrigée existe, Dependabot ouvre une pull request qui met la dépendance à
   jour, et les tests tournent dessus.
2. Quand Dependabot n'y arrive pas, le mainteneur met la dépendance à jour à la main, et les mêmes
   tests tournent.
3. Quand aucune correction n'existe, ou que l'application n'utilise pas le code concerné, le
   mainteneur peut accepter le problème avec une raison et une date d'expiration. Passé cette
   date, le problème est de nouveau ouvert.

Le rapport suivant range le problème sous « Fixed since the previous report ». La correction arrive
sur votre ordinateur avec la version suivante de Mbox Viewer, et la page
[Journal des modifications et versions](/docs/about/changelog) liste toutes les versions.

Les mises à jour courantes, c'est-à-dire les nouvelles versions mineures et correctives d'une
dépendance, sont fusionnées automatiquement dès que les tests réussissent. L'image Docker reçoit
chaque semaine les correctifs Debian du moment, même quand aucune version ne sort. Le reste, comme
une mise à jour majeure ou un problème sans correction, attend le mainteneur.

## Comment lancer les mêmes vérifications ?

Lancez les commandes ci-dessous depuis un clone du dépôt, comme l'explique
[Compiler depuis les sources](/docs/about/build-from-source).

```sh
cargo deny --manifest-path src-tauri/Cargo.toml --config src-tauri/deny.toml check
osv-scanner scan source --lockfile src-tauri/Cargo.lock --lockfile package-lock.json
npm audit
trivy image --scanners vuln ghcr.io/baptgb/mbox-viewer:latest
```

La dernière commande analyse l'image que décrit
[Utiliser Mbox Viewer dans Docker](/docs/command-line/docker). Les connexions que l'application
elle-même peut ouvrir sont listées dans [Confidentialité](/docs/about/privacy).
