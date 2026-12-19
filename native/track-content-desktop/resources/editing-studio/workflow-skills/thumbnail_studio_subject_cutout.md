# Studio Miniatures YouTube 1280×720 (`thumbnail_studio_subject_cutout`)

## Objectif & périmètre

Ce skill encadre la création de miniatures YouTube 1280×720 natives à fort taux de clic (CTR) via `frame-review thumbnail-export`, avec détourage sujet ONNX optionnel, contraste élevé et génération de variantes A/B/C.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio frame-review thumbnail-export --project <id> --composition <id> --out <chemin_png>
track-content-desktop --compact editing-studio subject-mask probe --project <id> --composition <id> --clip <clip_id>
track-content-desktop --compact editing-studio preview capture --project <id> --composition <id>
```

## Procédure étape par étape

1. **Sélectionner le visuel principal** : identifier l'image ou la frame la plus expressive de la vidéo (visage lisible, émotion claire ou objet central fort).
2. **Détourer le sujet si nécessaire** : vérifier la qualité du détourage avec `editing-studio subject-mask probe` pour détacher le sujet d'un fond chargé.
3. **Composer la miniature 1280×720** : limiter le texte à **3 ou 4 mots maximum** en très gros corps, contraste fort (blanc/jaune sur fond sombre ou contour net), sans répéter le titre de la vidéo.
4. **Exporter et comparer A/B/C** : générer 2 à 3 variantes via `editing-studio frame-review thumbnail-export`, puis les inspecter en taille réduite (simulation mobile) pour valider la lisibilité immédiate.

## Pièges à éviter & critères de vérification

- **Ne jamais surcharger de texte** : au-delà de 4 mots, la miniature devient illisible sur smartphone.
- **Éviter le coin inférieur droit** pour les éléments clés : YouTube y affiche le badge de durée de la vidéo.
- **Critère de validation** : export 1280×720 net, message compris en moins d'une seconde, contraste validé sur mobile.
