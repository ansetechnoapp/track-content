---
name: tc-punch-in-zoom
description: "Recadre dynamiquement le plan (+15% à +25%) avec recentrage sur le sujet pour souligner une emphase sans changer de caméra. Utiliser quand : Accroche forte, mot décisif, révélation de résultat, rupture de ton ou conclusion."
metadata:
source: track-content-desktop
section: video_montage
skill_id: punch_in_zoom
entry_command: "editing-studio timeline"
---

# Zoom punch-in cinématique

## Intention

Simuler une seconde caméra plus serrée (plan rapproché) sur un moment d'inflexion, une confidence ou une punchline.

## Quand l'utiliser

Accroche forte, mot décisif, révélation de résultat, rupture de ton ou conclusion.

## Quand ne pas l'utiliser

Ne pas utiliser pour un recadrage vertical 9:16 suivi par IA (utiliser subject_mask_behind_reframe).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio timeline
track-content-desktop --compact editing-studio skills show video_montage punch_in_zoom
```

## Consigne agent

Applique le skill de montage 'Zoom punch-in cinématique' sur le clip ciblé. Choisis le sujet et l'échelle après inspection de la source et de sa résolution, puis crée un recadrage éditable sans couper les détails importants. Une autre option n'est utile que si elle est demandée.

## Procédure détaillée

# Skill Montage Vidéo : Zoom punch-in cinématique

## Intention artistique
Le punch-in (zoom numérique sélectif) crée instantanément de la proximité et de l'intimité avec l'intervenant ou le sujet. Il brise la monotonie du plan d'ensemble en créant un rythme visuel similaire à un tournage multi-caméras.

## Méthode de cadrage et de trajectoire
1. **Facteur d'échelle mesuré :** Choisir l'agrandissement après inspection de la résolution et du cadrage source; préserver la netteté et les détails importants.
2. **Recentrage anatomique :** Réaligner l'axe de recadrage sur les yeux du sujet (règle des tiers supérieure) ou sur le centre d'intérêt actif, sans couper le menton ni décentrer bizarrement la tête.
3. **Deux modes de déclenchement :**
   - **Cut instantané (1 frame) :** Le zoom se produit exactement sur la consonne d'attaque du mot clé. Idéal pour les punchlines franches.
   - **Push fluide (6 à 12 frames) :** Mouvement court avec accélération et décélération en courbe de Bézier (ease-in-out). Idéal pour une transition dramatique ou un propos sérieux.

## Règles de mise en œuvre pour l'agent
- **Conservation de la résolution :** Vérifier que la source dispose d'assez de pixels utiles pour supporter l'échelle demandée.
- Créer un recadrage principal avec les contrôles pris en charge. Ne préparer une autre option que si elle est demandée ou utile à une comparaison.
- **Rétablissement :** Revenir impérativement au plan normal (100%) dès le changement de phrase ou sur la coupe suivante.
