<!-- source: track-content-desktop · section: visual_research · skill_id: visual_production_director -->

# Directeur Visuel Universel, Storyboard & LiveScene v1

Pilote le Storyboard en 2 portes (Porte A intention avant sourcing, Porte B illustré + planche PNG + Triple Auto-Audit), puis route proprement Natif transparent (Ctrl+G) vs LiveScene plein cadre HTML/SVG/GSAP/Three.js.

## Intention

Faire du Storyboard le contrat visuel unique avant tout rendu lourd tout en combinant clips natifs transparents groupés et LiveScenes 30 fps manipulables à 60 fps.

## Quand utiliser

Obligatoire aux étapes 09 (Porte A Storyboard d'intention) et 11 (Porte B Storyboard illustré, planches-contacts PNG, animatique et audit-mark) : pilote les 2 portes et le contrôle drift avant tout montage.

## Quand ne pas utiliser

Pour retoucher un élément isolé sur le lecteur (cliquer directement sur le canevas ou double-cliquer le clip pour ouvrir sa sous-timeline sur place).

## Commande CLI

```text
track-content-desktop --compact editing-studio storyboard check
track-content-desktop --compact editing-studio skills show visual_research visual_production_director
```

## Consigne agent

Agis comme Directeur Visuel & Réalisateur Storyboard pour le projet {{project_id}} (domaine : {{domain_archetype}}, ratio : {{aspect_ratio}}, déclinaison : {{style_variation_id}}). 1) PORTE A (étape 09, 0 €) : lis niche-forge style get (DesignTokens) et editing-studio visual-formats list, découpe 100 % de la voix en plans storyboardés via editing-studio storyboard upsert-plans (intent, focus, targetMedium, formatId, onScreenText, motionNote, 0 répétition >= 3) et valide editing-studio storyboard check <id> --gate-a. Renseigne avant tout sourcing le contrat voix-image de chaque phrase (ce qui est dit est ce qui est montré) et valide editing-studio voice-image check <id>. 2) PORTE B (étape 11, avant montage 30 fps) : remplace 100 % des cartes de travail (isWorkingCard: false, licences déclarées), génère les planches-contacts PNG multi-ratios via editing-studio storyboard render-sheet <id> --per-page 12 --width 1920, exécute le Triple Auto-Audit (Test Muet + Rythme + Lookbook DesignTokens/3 références), pose editing-studio storyboard audit-mark <id> --note "Muet:OK Rythme:OK Lookbook:OK", puis appelle present et require-approved. 3) MONTAGE NATIF vs LIVESCENE : pose les habillages transparents sur B-roll en clips natifs (TextClip/GraphicClip + Ctrl+G) et les scènes motion plein cadre en LiveScene (~8-20/vidéo) annotées data-tc-id (et si Three.js opt-in useThree:true : window.__tcOnSeek + surcouche HTML/SVG [data-tc-id]), puis vérifie editing-studio storyboard drift <id> et editing-studio motion fast-preview.

## Procédure détaillée

# Directeur Visuel Universel, Storyboard & LiveScene v1

Ce skill global est **obligatoire aux étapes `09 · visual_shot_list` (Porte A)** et **`11 · visual_coverage_check` (Porte B)** de tout projet vidéo dans Track Content Desktop.

**Principe non négociable :** aucune vidéo ne passe au montage 30 fps sans un **Storyboard vérifié** (`ScriptVisualDocument` + `storyboard_plans`), une **planche-contact PNG fraîche** (`render-sheet`) et un **Triple Auto-Audit Visuel** (`audit-mark`).

---

## Phase 1 — Porte A : Storyboard d'Intention (Étape 09 · 0 € de quota)

1. Lire le style, les `DesignTokens`, le Lookbook de la niche et le catalogue :
   ```text
   track-content-desktop --compact niche-forge style get
   track-content-desktop --compact editing-studio visual-formats list --domain <domainArchetype>
   track-content-desktop --compact editing-studio motion craft-catalog
   ```
2. Découper **100 % de la narration** en plans courts (2 à 8 s en 16:9 ; 1,5 à 3 s en 9:16), sans jamais répéter 3 fois de suite le même format (exception `contemplative_ambient_quote`), puis persister le Storyboard via :
   ```text
   track-content-desktop --compact editing-studio storyboard upsert-plans <plans.json>
   track-content-desktop --compact editing-studio storyboard check <project-id> --gate-a
   ```
   Chaque plan renseigne `intent`, `focus`, `targetMedium`, `formatId`, `onScreenText`, `motionNote`, `transitionOut`, `soundCue` et (pour les A-roll/B-roll vidéo) `videoOverlay`.
3. **Contrat voix-image, phrase par phrase, AVANT de chercher un média :** ce qui est dit est ce qui est montré. On dit « camion », on voit un camion. On dit « courir », on voit quelqu'un courir. On cite Google, on voit au moins son logo.
   Renseigner `contract` sur chaque phrase avec `editing-studio script-visuals edit <request.json>` (op `set_passage_visual_spec`, 64 par requête) :
   - `mode` : `literal_subject`, `action`, `brand_or_ui`, `data_diagram` ; plus rares et justifiés dans `rationale` : `metaphor`, `typography`, `continuation` ;
   - `shown` : l'image décrite concrètement, jamais la phrase recopiée ;
   - `must_show` : ce qu'un spectateur sans le son doit reconnaître, synonymes séparés par `|` (`camion|poids lourd`, `logo Google`, `15 %`) ;
   - `trigger_word` : le mot de la phrase sur lequel l'image arrive.
   Ce qui est promis reste visible environ 2 s ou plus : le regard aveugle voit au plus quatre instants par phrase, et un spectateur n'en voit guère plus. Un élément refusé se corrige dans l'image, pas en changeant la description.
   Chaque marque et chaque chiffre dit figure dans `must_show`, ou `rationale` explique pourquoi non. Toute la voix est découpée : un trou de plus de 4 s ou une phrase de plus de 20 s est refusé. Contrôle : `editing-studio voice-image check <project-id>`.
   Ne jamais choisir une image selon la place de la phrase ou l'ordre des fichiers.
4. **Verrou Anti-Diaporama sur TOUTE la vidéo (Hook `0–30 s` ET Corps `00:30+`) :**
   - Ne jamais réserver les animations 30 fps au seul Hook `0–30 s` puis remplir le reste de l'épisode avec des PNG fixes.
   - Le corps après `00:30` doit maintenir **au moins 25 % de vraies scènes animées 30 fps** (`motion_graphic` / `LiveScene` / `video_clip` / screencast), **0 boucle ping-pong** d'images fixes (`A ↔ B ↔ A ↔ B`) et **0 carte de travail/debug** (`AUDIT #`, `PLAN #`, `WORKING_CARD`, `[PLACEHOLDER]`) — le simple zoom Ken Burns sur PNG ne suffit jamais.

---

## Phase 2 — Porte B : Storyboard Illustré, Logos Officiels & Triple Auto-Audit (Étape 11)

Après le sourcing (étape 10 — pyramide économe 0 € : sources réelles / captures ciblées → LiveScene v1 8 composants + `custom_html` HTML/SVG/GSAP/Three.js annoté `data-tc-id` → présence humaine → IA générative `<= 25 %`) :

1. **Logos officiels & identité de marque obligatoires :**
   - Toute marque, logiciel, plateforme ou institution citée à l'écran (ex. Zapier, Make, n8n, OpenAI, Stripe, Notion…) doit afficher son **vrai logo officiel haute définition** (SVG/PNG sourcé proprement en citation éditoriale ou fourni par l'utilisateur).
   - Interdiction absolue des pastilles texte génériques, monogrammes improvisés ou logos approximatifs dessinés à la volée à la place d'un vrai logo.
2. **Contrôle structurel strict (0 carte de travail, 0 libellé debug, 0 corps 100 % PNG, 0 licence manquante, Hook 0–30 s propre) :**
   ```text
   track-content-desktop --compact editing-studio storyboard check <project-id> --gate-b --for-transfer
   ```
3. **Génération des planches-contacts PNG paginées (multi-ratios `16:9` / `9:16` / `1:1`, bandeau 64 px) :**
   ```text
   track-content-desktop --compact editing-studio storyboard render-sheet <project-id> --per-page 12 --width 1920
   ```
4. **Triple Auto-Audit Visuel sur les PNG (exhaustif sur le Hook `0–30 s`, puis ≥ 1 plan / 4 sur tout le corps) :**
   - **Test Muet :** sans écouter la voix, la séquence d'images et de textes à l'écran rend-elle l'argument et les chiffres clés immédiatement compréhensibles ? (0 carte de travail, 0 libellé `AUDIT #`/`PLAN #`, 0 écran noir, 0 texte tronqué, vrais logos officiels lisibles, 1 seul point focal principal à l'écran).
   - **Courbe de Rythme & Variété :** alternance réelle entre plans preuves (archives/UI), mécanismes animés 30 fps (`LiveScene` / 2.5D / vidéo) et respirations ; 0 série de ≥ 3 formats identiques et 0 ping-pong d'images fixes.
   - **Calibrage Lookbook Niche :** cohérence avec `DesignTokens` (`prefer_faceless_references`, `whitespace_min_pct`, `allow_neon_glow`, `canvas_bg_hex`) et les patterns des 3 vidéos de référence de la niche.
5. **Enregistrement de l'audit agent (refusé par Rust sans planche PNG fraîche) :**
   ```text
   track-content-desktop --compact editing-studio storyboard audit-mark <project-id> --note "Muet:OK Rythme:OK Lookbook:OK"
   track-content-desktop --compact editing-studio storyboard present <project-id>
   track-content-desktop --compact editing-studio storyboard require-approved <project-id>
   ```
   *Sécurité :* un agent ne peut **jamais** s'auto-approuver (`approved`) ni désactiver la pause (`storyboard policy`) sans `--user-authorization` explicite.

---

## Phase 3 — Natif vs LiveScene, Sous-titres 16:9 Sans Brûlage & Contrôle d'Écart (`drift`)

- **Séparation stricte en 2 familles (règle d'opacité) :**
  - **Habillage transparent par-dessus un B-roll** *(titre court, lower-third, badge, annotation)* → poser **directement en clips natifs** (`TextClip` / `GraphicClip` / `VectorRig`) et les structurer via **`linked_clip_groups` (`Grouper Ctrl+G`)**. Ne jamais emballer un titre simple sur B-roll dans une `LiveScene` (qui est cuite en H.264 opaque).
  - **Scène motion plein cadre** *(data-viz, barres, schémas, UI zoom, cartes, matrices, chapitres, `custom_html`, éventuellement avec `params.backdrop`)* → utiliser **`LiveScene` (`editing-studio motion craft-render`)**, avec un budget sain d'environ **8 à 20 `LiveScene`s réparties sur le Hook ET le corps** (ne jamais découper artificiellement une `LiveScene` 30 fps avec `split` : le vérificateur reconnaît son mouvement natif). Ne jamais tenter d'« éclater » une `LiveScene` : l'humain l'édite directement à la souris dans l'aperçu et ouvre sa sous-timeline sur place d'un double-clic.
- **Sous-titres propres en 16:9 long-form (`>= 90 s`) :**
  - Ne jamais brûler une piste `Légendes Auto` en bas d'écran sur un format long `16:9` (alerte `BURNED_CAPTIONS_ON_LANDSCAPE_16X9`) : réserver le texte incrusté aux titres/données éditoriales et livrer un fichier `.srt` natif YouTube corrigé avec le glossaire exact des noms propres, marques et devises.
- **Contrat `custom_html` & Three.js opt-in :**
  - Annoter chaque élément visible (HTML **et** `<svg>` / `<g>`) avec `data-tc-id`, `data-tc-label`, `data-tc-kind`, `data-tc-start` et `data-tc-duration` (zéro écrasement des `sceneOverrides` humains).
  - Pour une scène 3D WebGL : activer `params.useThree: true`, raccorder l'horloge déterministe via `window.__tcOnSeek = (t) => { ... }`, et **toujours** poser tous les textes, légendes et repères en surcouche HTML/SVG `[data-tc-id]` par-dessus le `<canvas>` WebGL pour qu'ils restent cliquables à la souris.
- **Preuve que l'écran suit la voix** (étapes 12, 15 et 19, vérifiée par Rust) :
  1. `editing-studio voice-image check <project-id>` : l'image prévue est à l'écran pendant sa phrase.
  2. `editing-studio voice-image look <project-id>` : un regard gratuit décrit les vraies images sans connaître le texte, puis Rust compare. Sans accord Gemini ou sans quota : `voice-image capture`, décrire honnêtement chaque vignette, `voice-image observe`.
  Un écart se corrige en changeant l'image, pas en adaptant le contrat à l'image. Si une personne a changé l'image dans le Studio, relier ce média à la phrase et garder sa retouche.
- Aux étapes `12` et `15`, utiliser exclusivement le rendu réel `NativeUnified` (`editing-studio timeline preview`) et le moteur `vision` (ne jamais utiliser `fast-preview`, qui ne rend ni textes ni graphismes) :
  ```text
  track-content-desktop --compact editing-studio storyboard drift <project-id>
  track-content-desktop --compact editing-studio timeline preview <request.json>
  track-content-desktop --compact vision ensure <request.json>
  ```
  Corriger toute dérive involontaire (`missing_on_timeline`, `timing_shifted > 0,5 s`), mais ne **jamais** écraser une retouche humaine volontaire.
