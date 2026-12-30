<!-- source: track-content-desktop · section: text_motion · skill_id: motion_craft_grammar -->

# Grammaire Motion Design 30 fps (LiveScene & GSAP)

Règles cinétiques universelles 30 fps (courbes GSAP, déterminisme __tcSeek, APCA, zones sûres, continuité N->N+1 et synchro SFX) pour scènes LiveScene et custom_html.

## Intention

Garantir une qualité éditoriale niveau Vox/Apple/ByteByteGo sur chaque scène LiveScene 30 fps sans effet PowerPoint ni AI slop, tout en préservant l'éditabilité souris.

## Quand utiliser

Rédiger ou affiner une scène LiveScene (composants mc.*, presets mcp.*, custom_html GSAP 3.14 ou Three.js 0.180) : choix des easings, timings 30 fps, contraste APCA, Living Hold et synchro SFX.

## Quand ne pas utiliser

Ne pas utiliser pour planifier les portes Storyboard A/B ou le drift (utiliser visual_production_director), ni pour un titre transparent simple sur B-roll (utiliser TextClip natif + Ctrl+G), ni pour monter des coupes B-roll (utiliser broll_insert).

## Commande CLI

```text
track-content-desktop --compact editing-studio motion
track-content-desktop --compact editing-studio skills show text_motion motion_craft_grammar
```

## Consigne agent

Applique la Grammaire Motion Design 30 fps sur la scène LiveScene du projet {{project_id}} : 1) Un seul ADN de chaîne, point focal unique, 35-45 % d'espace négatif, 1 accent actif (2 en duel), maxNestedBoxes=1, allowNeonGlow=false. 2) Courbes GSAP 3.14 quantifiées sur 33,3 ms (power2/3/4.out, expo.out, back.out(1.2) max, power2/3.inOut, power2.in), zéro linear sur entrées/sorties, zéro elastic. 3) Déterminisme strict __tcSeek(t) : unique gsap.timeline({ paused: true }) dans window.__timelines, immediateRender:false sur fromTo/sorties tardives, zéro rAF/Date.now/setTimeout/Math.random nu/repeat:-1, Living Hold continu (+3-6 % scale). 4) Lisibilité mobile/TV : APCA calibré, polices custom_html lisibles, tabular-nums, marges 5 % + zone basse 110 px, 12-14 CPS max. 5) Synchro AV (clic -15..0 ms, whoosh onset -100..-167 ms / peak 0 ms) et éditabilité granulaire [data-tc-id] hors wrapper caméra.

## Procédure détaillée

# Grammaire Universelle Motion Design 30 fps (LiveScene, GSAP & Three.js)

Ce skill maître définit les **lois cinétiques, optiques et sonores** de toute scène `LiveScene` 30 fps (`mc.*`, presets `mcp.*`, `custom_html` GSAP 3.14.2 / Three.js 0.180.0). Pour la planification Storyboard Portes A/B et le contrôle `drift`, suivre `visual_production_director`.

## 1. Architecture & ADN de Chaîne
- **LiveScene plein cadre** pour data-viz, schémas, UI zoom, coupures de presse, cartes, chronologies, 3D Three.js et `custom_html`. **Clips natifs (`TextClip` / `GraphicClip` + `Ctrl+G`)** pour tout habillage transparent sur B-roll.
- **1 seul ADN graphique par chaîne** (`DesignTokens` via `niche-forge style get`) : la variété vient de l'alternance des formats (`<= 2` plans identiques consécutifs), jamais d'un mélange de styles.

## 2. Courbes GSAP 3.14.2 & Grille 30 fps (pas = 33,3 ms)
Quantifier chaque durée en multiples de `33,3 ms`. **Interdire** `ease: "none"`/`"linear"` sur les entrées/sorties (réservé au *Living Hold* et curseurs) ainsi que `elastic` et `back.out(>1.4)`.

| Rôle | Easing GSAP | Durée @ 30 fps | Notes |
| --- | --- | --- | --- |
| Micro-UI (clic, badge, surlignage) | `power2.out` | 133–200 ms | Net, zéro rebond. |
| Titre / masque `overflow` | `power3.out` | 333–500 ms | Amorti critique Vox/Apple. |
| Carte / panneau / presse | `power4.out` | 400–600 ms | Translation 24–40 px + opacité 167 ms. |
| KPI choc / barre data | `expo.out` | 500–800 ms | Autorité immédiate, long posé. |
| Pop tactile (pin, logo, alerte) | `back.out(1.2)` | 267–400 ms | Overshoot ≤ +5,3 % (plafond `1.4`). |
| Tracé SVG / route / flèche | `power2.inOut` | 600–1400 ms | `pathLength="1"`, calé sur la phrase. |
| Caméra interne / recadrage | `power3.inOut` | 533–900 ms | Verrouillage franc sur la cible. |
| Match-cut whip pan/zoom | `expo.inOut` | 333–467 ms | Cut exactement au pic (t = 50 %). |
| Sortie hors cadre | `power2.in` / `power3.in` | 200–300 ms | 30–40 % plus rapide que l'entrée. |

## 3. Chorégraphie & Déterminisme `window.__tcSeek(t)`
- Construire une **unique** `gsap.timeline({ paused: true })` synchrone dans `window.__timelines` avec horodatages absolus en secondes.
- **Zéro non-déterminisme** : interdire `requestAnimationFrame`, `setInterval`, `setTimeout`, `Date.now()`, `performance.now()`, `Math.random()` non seedé et `repeat: -1`.
- Imposer `immediateRender: false` sur tout `.fromTo()` ou tween de sortie démarrant après `t = 0`.
- **Staggers** : 33–67 ms (mots), 67–100 ms (lignes/barres/nœuds), 100–167 ms (cartes) ; cumul total **≤ 600 ms**.
- **Living Hold obligatoire (0 image figée)** : zoom caméra continu `+3 % à +6 %` (`ease: "none"`) ou parallaxe douce sur toute la durée. En mode *stepped* Vox, quantifier exactement à **15 fps** (`Math.floor(t * 15) / 15`).

## 4. Hiérarchie, APCA & Lisibilité Multi-Écrans
- **Point focal unique** : 35–45 % d'espace négatif (plancher `25 %` sur `custom_html`), ≤ 3 tailles typo, **1 accent actif** (2 en duel A/B), `maxNestedBoxes: 1`, `allowNeonGlow: false`, zéro emoji système.
- **Contraste perceptuel APCA** : sur `#111318`, privilégier `#F1F5F9` / `#E2E8F0` (principal) et `#CBD5E1` (secondaire) ; éviter `#FFFFFF` pur sur `#000000` (halation `|Lc| > 105`).
- **Mobile 390 pt & TV (1920×1080)** : viser ≥ 48 px corps / ≥ 56 px callout / ≥ 36 px micro-source sur `custom_html`, `font-variant-numeric: tabular-nums` sur tout chiffre, marges 5 % (`96 px` H / `54 px` haut) + bande basse `110 px` (`bottomSafeZonePx`), **12–14 CPS max**, zéro bandeau sous-titre brûlé en 16:9.

## 5. Continuité Scène N → N+1 & Synchro Audio (SFX)
- **70–80 % cuts francs** intra-acte ; réserver match-cut directionnel et conservation d'ancre aux changements d'argument ou d'acte. **Zéro sortie vers un écran vide** hors clôture d'acte.
- **Synchro `sfxCues`** : percussions/clics entre **−15 et 0 ms** de l'impact ; *whooshes* en BPT amorcés **−100 à −167 ms** pour culminer à `0 ms` ; mix **−18 à −12 dB** (voix à −14 LUFS / −1,5 dBTP), variation de pitch ±3–6 % en cascade, **≤ 2 hits/s**.

## 6. Éditabilité Humaine Non Destructive
- Annoter chaque bloc visible (HTML et SVG) avec `data-tc-id` (stable), `data-tc-label`, `data-tc-kind`, `data-tc-start`, `data-tc-duration`.
- Appliquer le *Living Hold* sur un **wrapper caméra sans `data-tc-id`** ; en Three.js (`useThree: true`), lier `window.__tcOnSeek = (t) => { ... }` et poser tous les textes en surcouche DOM `[data-tc-id]`.
