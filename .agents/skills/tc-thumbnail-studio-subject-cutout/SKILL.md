---
name: tc-thumbnail-studio-subject-cutout
description: "Compose des miniatures YouTube 1280×720 natives haute lisibilité avec détourage sujet ONNX optionnel et variantes A/B/C. Utiliser quand : En phase de packaging ou livraison pour générer et comparer les miniatures officielles de l'épisode."
metadata:
source: track-content-desktop
section: workflow_delivery
skill_id: thumbnail_studio_subject_cutout
entry_command: "editing-studio frame-review thumbnail-export"
---

# Studio Miniatures YouTube 1280×720

## Intention

Produire des miniatures à fort CTR respectant la règle des 3–4 mots max et un contraste immédiat sur mobile.

## Quand l'utiliser

En phase de packaging ou livraison pour générer et comparer les miniatures officielles de l'épisode.

## Quand ne pas l'utiliser

Ne pas utiliser pour insérer des titres animés dans la timeline vidéo (utiliser kinetic_word_2d ou split_screen_title).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio frame-review thumbnail-export
track-content-desktop --compact editing-studio skills show workflow_delivery thumbnail_studio_subject_cutout
```

## Consigne agent

Composer 2 à 3 variantes de miniatures 1280×720 avec sujet contrasté, maximum 3–4 mots lisibles et contrôle visuel.

## Procédure détaillée

# Studio Miniatures YouTube 1280×720 (`thumbnail_studio_subject_cutout`)

## Objectif & périmètre

Ce skill encadre la création de miniatures YouTube 1280×720 natives à fort taux de clic (CTR) via `frame-review thumbnail-export`, avec détourage sujet ONNX optionnel, contraste élevé et génération de variantes A/B/C.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio frame-review thumbnail-export --project <id> --composition <id> --out <chemin_png>
track-content-desktop --compact editing-studio subject-mask probe --project <id> --composition <id> --clip <clip_id>
track-content-desktop --compact editing-studio preview capture --project <id> --composition <id>
track-content-desktop --compact editing-studio packaging audit --project <id> --title "<titre>" --thumbnail-headline "<texte>" [--badge "<badge>"] [--max-words <n>]
```

## Procédure étape par étape

1. **Sélectionner le visuel principal** : identifier l'image ou la frame la plus expressive de la vidéo (visage lisible, émotion claire ou objet central fort).
2. **Détourer le sujet si nécessaire** : vérifier la qualité du détourage avec `editing-studio subject-mask probe` pour détacher le sujet d'un fond chargé.
3. **Composer la miniature 1280×720** : limiter le texte à **3 ou 4 mots maximum** en très gros corps, contraste fort (blanc/jaune sur fond sombre ou contour net), sans répéter le titre de la vidéo.
4. **Exporter et comparer A/B/C** : générer 2 à 3 variantes via `editing-studio frame-review thumbnail-export`, puis les inspecter en taille réduite (simulation mobile) pour valider la lisibilité immédiate.
5. **Simuler le feed YouTube** : dans le Studio miniature, le bouton **Aperçu Feed** insère la miniature en cours et le titre de l'épisode au milieu des vignettes réelles de la niche (`creators.videos.list`, repli hors-ligne sur 5 cartes neutres). Comparer les trois mises en page (Mobile 360 px, Accueil Desktop, Suggestions) en thème clair puis sombre.
6. **Passer le Squint Test** : activer **Squint Test (flou 4 px)** dans l'aperçu feed. La miniature doit garder une silhouette et un contraste lisibles en une seconde ; si le sujet disparaît, renforcer le contraste ou agrandir le sujet.
7. **Auditer le packaging** : le bouton **Audit Packaging** (ou `editing-studio packaging audit`) contrôle le titre (100 car. max, 65 car. mobile), le nombre de mots de la miniature contre `maxWords` de la niche, la redondance titre ↔ miniature (≥ 75 % de mots communs) et la répétition face aux derniers titres et concepts de la chaîne. Viser un score ≥ 75 sans blocage avant publication.

## Pièges à éviter & critères de vérification

- **Ne jamais surcharger de texte** : au-delà de 4 mots, la miniature devient illisible sur smartphone.
- **Éviter le coin inférieur droit** pour les éléments clés : YouTube y affiche le badge de durée de la vidéo.
- **Ne jamais répéter le titre dans la miniature** : la miniature doit ajouter une tension ou une conséquence absente du titre (l'audit signale un chevauchement ≥ 75 %).
- **Critère de validation** : export 1280×720 net, message compris en moins d'une seconde, contraste validé sur mobile, squint test passé, audit packaging sans blocage.
