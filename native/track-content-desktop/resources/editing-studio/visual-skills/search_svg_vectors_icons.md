# Recherche Icônes & Vecteurs SVG (`search_svg_vectors_icons`)

## Objectif & périmètre

Ce skill permet de rechercher des icônes, logos vectoriels et pictogrammes SVG gratuits via l'API Iconify (Material, Tabler, Lucide, Simple Icons, OpenMoji) et de les préparer proprement pour les animations graphiques (`CodeMotion` / `GraphicClip` / `VectorRig`).

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio svg-path parse --file <chemin_svg>
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
```

## Procédure étape par étape

1. **Rechercher sur Iconify** : interroger les collections libres (`lucide`, `tabler`, `mdi`, `simple-icons`) pour trouver des pictogrammes cohérents dans un même style (trait uniforme ou plein).
2. **Télécharger le SVG brut** dans `medias/<folderId>/01_sources/` et vérifier qu'il ne contient ni script ni référence externe.
3. **Valider les tracés vectoriels** : si le SVG doit être animé par tracé (`stroke-dashoffset`) ou morphing, l'inspecter via `editing-studio svg-path parse`.
4. **Importer dans la composition** : intégrer le SVG dans un `GraphicClip` ou un `CodeMotion` et vérifier le contraste sur le fond de la scène.

## Pièges à éviter & critères de vérification

- **Ne pas mélanger des styles d'icônes incompatibles** (ex. icône filaire fine à côté d'un emoji 3D) dans la même séquence.
- **Critère de validation** : SVG propre, licence libre (MIT/Apache/CC0), tracés lisibles à l'écran.
