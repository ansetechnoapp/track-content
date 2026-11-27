# Échelle créative à 4 niveaux pour agents (équivalent AE / Illustrator)

Consigne canonique de routage pour tout agent réalisant un montage, un habillage, une infographie ou une scène motion dans Track Content. Aucune 11e vue du Studio n’est nécessaire : tout passe par `Composition` (SSOT), `Code & Artefacts`, `editing-studio motion` et `editing-studio timeline`.

## Règle de choix immédiat (prendre le niveau minimal suffisant)

| Demande utilisateur | Niveau | Voie exacte dans Track Content |
|---|---|---|
| Coupes, B-roll, rythme, sous-titres, zooms/pans, transitions, étalonnage léger, ombres/lueurs, vignette, révélation par masque, mode de fusion | **Niveau 1 · Natif** | `editing-studio timeline edit` (`VideoClip`, `ImageClip`, `TextClip`, `GraphicClip`, keyframes Bézier, `clip_effects`, `set_clip_blend_mode`, `set_clip_mask`, `create_transform_group`) |
| Flèches/tracés qui se dessinent, soulignements, jauges, grilles, viseurs, pictogrammes vectoriels propres | **Niveau 2 · Vectoriel natif** | `GraphicClip.box_style.vector_rig` (`VectorRig v1` avec `Path` + `Trim`) ou `.svg` nettoyé (`svgo`) / vectorisé (`VTracer`) |
| Infographie SVG multicouche animée, fausse UI animée, logo animé, stagger, *Trim Paths*, data-viz, scène 3D produit | **Niveau 3 · CodeMotion / HyperFrames** | `GraphicClip.box_style.code_motion` (`gsap_local`, `html_css_animated`, `motion_local`, `three_local`) suivi dans **Code & Artefacts** |
| Illustration réaliste/stylisée à créer, retouche photo, personnage 2D articulé | **Niveau 4 · Pipeline externe** | Google Flow → GIMP (`video.gimp-image-treatment-*`) → VTracer (`vectorize_pipeline.py`) ou OpenToonz (VP9 alpha) |

## Moteurs `CodeMotionSpec` embarqués (Niveau 3)

Les champs `runtimeVersion` et `runtimeSha256` sont auto-résolus par le CLI (`editing-studio timeline edit`, `editing-studio motion validate`, `editing-studio motion preview-frames`) s’ils sont omis :

- **`gsap_local`** (*GSAP 3.14.2* — **par défaut pour le motion design vectoriel multicouche**) :
  - Contrat : `globalThis.init = (stage, width, height, params, seed) => { ... }` avec `gsap.timeline()` / `gsap.to(...)`, et/ou `globalThis.renderAt(timeUs, durationUs, width, height, params, seed)`.
  - Idéal pour : SVG multicouche (`<g id="...">`), `strokeDashoffset` (*Trim Paths*), stagger, courbes `power*` / `back` / `elastic`, `clipPath`.
- **`html_css_animated`** : HTML/CSS pur sans `<script>` (animations CSS/WAAPI synchronisées automatiquement sur `timeUs`).
- **`motion_local`** : runtime léger `TrackContentTimeline` (`renderAt(...)`).
- **`three_local`** : *Three.js 0.180.0* (`import * as THREE from 'three'` + `renderAt(...)`) pour vraies scènes 3D produit.

## Boucle de travail agent obligatoire (4 étapes)

1. **Découvrir** : `editing-studio motion capabilities` (liste exacte des runtimes, effets, primitives et exemples).
2. **Valider** : `editing-studio motion validate <spec.json>` (vérifie déterminisme, zéro réseau/horloge implicite et contrat).
3. **Inspecter visuellement avant insertion** : `editing-studio motion preview-frames <request.json>` génère 3 à 5 PNG clés dans `.staging/` pour inspection réelle.
4. **Poser sur la timeline** : `editing-studio timeline edit` avec `add_graphic_clip` ou `add_text_clip`, puis vérifier le rendu final dans **Lecteur vidéo** / **Frame sélectionnée** / **Comparaison**.
