# Mémoire opérationnelle du projet

> Point d’entrée unique pour les erreurs, leurs causes confirmées, les solutions et les contrôles de prévention.

## Règle de lecture

Avant toute modification concernant la production vidéo, CapCut ou l’interface d’automatisation :

1. Lire ce fichier.
2. Ouvrir le compte rendu du ou des jours concernés.
3. Vérifier que la solution reste compatible avec l’état actuel de la machine et de CapCut.
4. Après résolution d’un nouvel incident, compléter le compte rendu du jour et ajouter une ligne dans cet index.

Le dossier `memory/` ne contient aucun autre fichier directement à sa racine. Les dossiers datés utilisent le format `YYYY-MM-DD` et regroupent les comptes rendus de la journée.

## Référentiel des incidents résolus

| Date | Domaine | Incident / décision | Référence |
|---|---|---|---|
| 2026-09-03 | CapCut / comparatif A-B | Taille affichée `0.0B`, ouverture impossible, chemins longs, entrée d’index incomplète, doublon et miniature héritée du modèle ; nouveau rythme 61 s avec alternance toutes les 3 s, accroche protégée par une piste basse réellement vide, migration sûre et invalidation des anciens brouillons. | [Compte rendu CapCut du 3 septembre 2026](./2026-09-03/01-capcut-comparatif.md) |
| 2026-09-03 | Motion design / export local | Ajout du preset maison 5 s avec texte cinétique, trajectoires maison/personnage, timeline de battements, prompt copiable/téléchargeable et marge de capture calibrée ; contrôle FFprobe à 4,962 s sur 5 s visées. | [Compte rendu CapCut du 3 septembre 2026](./2026-09-03/01-capcut-comparatif.md) |
| 2026-09-04 | Motion design / vidéo réelle | Remplacement de la scène synthétique par la vidéo locale d’une femme comparant deux maisons, masquage des textes gravés, deux questions exactes animées et export WebM 720×1280 contrôlé à 4,981 s. | [Compte rendu vidéo réelle du 4 septembre 2026](./2026-09-04/01-video-reelle-femme-maisons.md) |
| 2026-09-04 | CapCut / intro motion réelle | Option réutilisable dans le comparateur : import local du WebM, intro de 0 à 5 s sur une troisième piste vidéo, accroche CapCut non dupliquée, puis création vérifiée d’un nouveau brouillon 61 s sans toucher aux anciens. | [Compte rendu vidéo réelle du 4 septembre 2026](./2026-09-04/01-video-reelle-femme-maisons.md) |

## Format obligatoire d’un compte rendu quotidien

Chaque compte rendu doit rester factuel et suivre cette structure :

- **Contexte** : projet, version, action tentée et date.
- **Symptôme observé** : ce que l’utilisateur ou le contrôle a réellement montré.
- **Cause confirmée** : preuve technique, sans supposition présentée comme un fait.
- **Résolution** : changement effectué et fichiers concernés.
- **Prévention** : règle que l’automatisation doit appliquer à l’avenir.
- **Validation** : test, ouverture dans CapCut ou contrôle de fichier qui confirme la résolution.
- **Limites / risques** : ce qui reste manuel, indicatif ou soumis aux droits d’utilisation.

## Règles de gouvernance

- `memory/index.md` est le seul index global et la seule entrée directe du dossier `memory/`.
- Une note quotidienne ne remplace pas `AGENTS.md` : `AGENTS.md` donne les règles permanentes, la mémoire conserve les incidents et les preuves opérationnelles.
- Ne pas effacer un incident résolu : corriger ou compléter son compte rendu pour conserver l’historique.
- Ne pas marquer une solution comme validée sans preuve reproductible.
- Les nouvelles notes doivent utiliser un nom descriptif en minuscules avec des tirets.
