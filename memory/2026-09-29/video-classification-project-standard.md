# Référentiel de classification vidéo dans `project/` — 29 septembre 2026

## Contexte

L'utilisateur a précisé que toute la logique de production vidéo doit commencer dans `project/`, avant une intégration ultérieure dans `/tools`. La priorité est que l'agent classe un contenu avant de choisir les ressources, la méthode de production et le montage.

## Faits observés

- `project/TYPOLOGIE_CONTENU_VIDEO.md` recensait déjà le type éditorial Studio, les formats, les niches, l'origine et les traitements des médias, les catégories de templates Motion et des compositions Remotion.
- Ces catégories décrivaient des dimensions différentes; aucune règle commune n'obligeait encore l'agent à les classifier ensemble au début d'une production.
- `project/AGENTS.md` confie déjà à `plan.md` le rôle de plan de production et maintient le champ `Type de contenu` d'`Info.md` comme copie du champ Studio.
- `project/espace-editorial/00_PILOTAGE/Workflow éditorial.md` décrivait le passage du script vers la production, sans étape distincte de classification préalable.

## Cause confirmée

Une étiquette éditoriale seule ne suffit pas à déterminer un workflow de montage. Les catégories d'intention, d'origine du contenu, de narration et de méthode visuelle étaient documentées à des endroits différents et pouvaient être confondues.

## Résolution

- Ajout de la section 7 dans `project/TYPOLOGIE_CONTENU_VIDEO.md` : axes séparés, règle de décision automatique, familles éditoriales de travail, profils de départ par famille et par approche de production, correspondance avec les valeurs Studio actuelles, fiche de classification et méthode de réutilisation des corrections validées.
- Mise à jour de `project/AGENTS.md` : la classification initiale devient la première action de fond sur une demande vidéo; elle est affinée après recherche et inscrite en tête du `plan.md` avant les médias et opérations CapCut.
- Mise à jour de `project/espace-editorial/00_PILOTAGE/Workflow éditorial.md` : classification initiale après l'idée, recherche/script ensuite, classification finale dans le dossier avant la production.
- Aucune modification de `/tools`, de l'application ou des projets CapCut dans cette étape.

## Prévention

- Classifier indépendamment le type éditorial, l'approche de production, la forme narrative, l'approche visuelle et les contraintes.
- Utiliser les corrections confirmées comme exemples durables dans `project/`; laisser les suppositions marquées comme telles.
- Ne pas modifier le type canonique Studio par une voie non prise en charge. Quand une famille éditoriale n'est pas enregistrable dans Studio, la garder dans la fiche du `plan.md` jusqu'à une intégration appropriée.

## Validation

- Les consignes, le référentiel et le workflow éditorial ont été relus après modification afin de vérifier leur cohérence documentaire.
- Aucun test de code n'a été exécuté, car cette étape ne modifie que les documents de référence.

## Limites / risques

- Ce référentiel définit le contrat de travail dans `project/`; la classification n'est pas encore intégrée automatiquement dans l'application.
- Les familles « Explication / décryptage / classement » et « Récit fictif / conceptuel » ne sont pas des valeurs fixes actuelles du champ Studio. Elles restent disponibles dans la classification détaillée du plan jusqu'à une intégration future.
