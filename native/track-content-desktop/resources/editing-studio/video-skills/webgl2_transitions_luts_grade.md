# Transitions WebGL 2, LUTs & Étalonnage (`webgl2_transitions_luts_grade`)

## Objectif & périmètre

Ce skill gère les transitions vidéo WebGL 2, l'étalonnage colorimétrique (LUTs et réglages), les calques d'ajustement (`adjustment-layer`) et la validation du graphe Visual FX IR. Il garantit un rendu déterministe et homogène sur toute la timeline.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio transitions apply --project <id> --composition <id> --clip <clip_id> --transition <preset>
track-content-desktop --compact editing-studio grade apply --project <id> --composition <id> --clip <clip_id> --lut <lut_id>
track-content-desktop --compact editing-studio adjustment-layer upsert --project <id> --composition <id> --layer <layer_json>
track-content-desktop --compact editing-studio visual-fx validate --project <id> --composition <id>
```

## Procédure étape par étape

1. **Poser les transitions WebGL 2** : appliquer des raccords dynamiques aux changements de séquence majeurs via `editing-studio transitions apply` (éviter d'en mettre sur chaque cut).
2. **Étalonner les plans** : appliquer une LUT ou un profil colorimétrique cohérent sur les clips concernés avec `editing-studio grade apply`.
3. **Unifier par calque d'ajustement** : pour appliquer un look global à toute une scène sans modifier chaque clip, créer ou mettre à jour un calque avec `editing-studio adjustment-layer upsert`.
4. **Valider l'IR Visual FX** : exécuter obligatoirement `editing-studio visual-fx validate` pour vérifier l'absence de cycle, de paramètre hors bornes ou de shader invalide.

## Pièges à éviter & critères de vérification

- **Ne pas abuser des transitions voyantes** : réserver les transitions WebGL 2 aux changements de chapitre ou d'énergie ; garder des cuts francs entre phrases.
- **Éviter la double correction** : ne pas empiler une LUT agressive sur un clip déjà saturé par un calque d'ajustement.
- **Critère de validation** : `visual-fx validate` retourne zéro erreur et l'aperçu `preview capture` montre une colorimétrie homogène.
