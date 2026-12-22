# LOT-QG3-SPEC — Verrous Anti-Diaporama, Ordre Z des Légendes, Skills 30 fps & Références 100 % Faceless BenchLab

- **Date :** 2026-12-22
- **Base Git :** `6fd6b673` (`main`)
- **Mode d'exécution :** Code-Only sur toutes les étapes 1 à 3, puis **1 seule passe finale** de validation (`Invoke-MaintenanceGate.ps1` + build debug + sync skills + import BenchLab + audit EP01).

---

## 0. Fichiers protégés (NE JAMAIS MODIFIER)

- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage/mod.rs`
- `native/track-content-desktop/browser-runtime/**`
- `scripts/bridge-watch.ps1`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `project/00000020/**` et `native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-*.md` (ne pas modifier ni commiter dans ce lot).
- **Interdictions strictes :** 0 `#[allow(dead_code)]`, 0 `std::process::Command::new` brut, 0 fichier Rust > 200 Ko.

---

## 1. Fix Ordre Z des Sous-titres (`src/editing_studio/auto_captions.rs`)

### Cause racine vérifiée
Dans `StudioPreviewStage.svelte:263` :
```ts
function trackZIndex(trackId: string): number {
  const idx = trackIndexMap.get(trackId) ?? 0;
  return Math.max(1, trackCount - idx + 2);
}
```
L'index **`0`** de `comp.tracks` possède le **Z-index le plus élevé** (premier plan, au-dessus de tous les visuels). Or `auto_captions.rs::ensure_captions_track` utilisait `comp.tracks.push(...)`, plaçant `"Légendes Auto"` en fin de liste (sous les pistes visuelles opaques).

### Modification exacte dans `native/track-content-desktop/src/editing_studio/auto_captions.rs`
Remplacer `ensure_captions_track(comp: &mut Composition) -> String` (lignes ~197-209) pour :
1. Si une piste nommée `"Légendes Auto"` existe déjà à l'index `idx`:
   - si `idx > 0`, la déplacer en tête : `let track = comp.tracks.remove(idx); comp.tracks.insert(0, track);`
   - retourner `comp.tracks[0].track_id.clone()`.
2. Sinon, créer la piste `"Légendes Auto"` (`visible: true`, `locked: false`, `muted: false`) et l'insérer à l'index `0` : `comp.tracks.insert(0, ...)`.

---

## 2. Trois Verrous Déterministes dans `src/editing_studio/retention_audit.rs`

Dans `native/track-content-desktop/src/editing_studio/retention_audit.rs`, ajouter 3 vérifications pures dans `audit_composition_retention_with_config` (sans casser les 4 tests existants) :

### 2.1 `SLIDESHOW_HOOK_NO_MOTION` (`warning`, pénalité `-25` sur `hook_score`)
- Constantes : `SLIDESHOW_HOOK_MIN_IMAGES: usize = 2`, `SLIDESHOW_HOOK_PENALTY: u8 = 25`.
- Dans la fenêtre `0..hook_window_us` (sur pistes visibles et clips non désactivés) :
  - `hook_image_count`: nombre de `comp.image_clips` avec `start_us < hook_window_us`.
  - `hook_video_count`: nombre de `comp.video_clips` avec `start_us < hook_window_us`.
  - `hook_animated_graphic_count`: nombre de `comp.graphic_clips` avec `start_us < hook_window_us` ET (`g.vector_rig.is_some()` || `g.code_motion.is_some()` || existence d'un keyframe dans `comp.keyframes` ciblant `g.clip_id`).
  - `hook_action_count`: déjà calculé (`comp.stage_actions` ciblant un clip du Hook).
- Condition : si `hook_image_count >= SLIDESHOW_HOOK_MIN_IMAGES && hook_video_count == 0 && hook_animated_graphic_count == 0 && hook_action_count == 0` :
  - Ajouter un `RetentionHotspot` :
    - `code`: `"SLIDESHOW_HOOK_NO_MOTION"`
    - `severity`: `"warning"`
    - `start_us`: `0`, `duration_us`: `hook_window_us`
    - `message`: `"Hook 0-30 s composé uniquement d'images fixes (diaporama) sans vidéo ni animation 30 fps."`
    - `suggested_command`: `"editing-studio timeline insert-media <clip_30fps.mp4>"`
  - Appliquer `hook_score = hook_score.saturating_sub(SLIDESHOW_HOOK_PENALTY)`.

### 2.2 `CAPTIONS_OCCLUDED_BY_VISUAL` (`warning`, pénalité `-20` sur `captions_score`)
- Construire `track_index: HashMap<&str, (usize, &str)>` depuis `comp.tracks.iter().enumerate()` (où `idx == 0` est au premier plan, conforme à `StudioPreviewStage.svelte`).
- Pour chaque `TextClip` actif (`visible_tracks.contains` et `!disabled`) dont le nom de piste n'est pas `"Script"` (insensible à la casse), vérifier s'il existe un `ImageClip` ou `VideoClip` actif tel que :
  - `visual_idx < text_idx` (la piste visuelle est au-dessus de la piste texte/légendes), ET
  - chevauchement temporel strict : `v_start < t_end && t_start < v_end`.
- Dès qu'au moins une occlusion est détectée, émettre **1** `RetentionHotspot` (regroupé sur le premier chevauchement trouvé pour éviter le bruit) :
  - `code`: `"CAPTIONS_OCCLUDED_BY_VISUAL"`
  - `severity`: `"warning"`
  - `start_us` / `duration_us` : intervalle du premier chevauchement
  - `message`: `"Des visuels opaques recouvrent la piste de légendes/texte (placez la piste Légendes en index 0 de comp.tracks)."`
  - `suggested_command`: `"editing-studio captions style-batch --style doc_clean"`
- Appliquer `captions_score = captions_score.saturating_sub(20)`.

### 2.3 `VISUAL_GAP_DETECTED` (`warning`, pénalité `-15` sur `pacing_score`)
- Constante : `MIN_VISUAL_GAP_US: i64 = 500_000` (0,5 s).
- Calculer `max_audio_end_us`: fin maximale (`start_us + duration_us`) des `comp.audio_clips` visibles et non désactivés.
- Uniquement si `has_audio_hook && has_visual_hook && max_audio_end_us > 0` :
  - `probe_end_us = hook_window_us.min(max_audio_end_us)`.
  - Collecter tous les intervalles `(start.max(0), end.min(probe_end_us))` avec `start < probe_end_us && end > 0` issus de `video_clips`, `image_clips` et `graphic_clips` (visibles et non désactivés), les trier par début et fusionner les intervalles contigus/chevauchants.
  - Chercher le plus grand trou `(gap_start, gap_end)` dans `[0, probe_end_us]` (entre `0` et le premier intervalle, entre deux intervalles fusionnés, ou entre le dernier intervalle et `probe_end_us`).
  - Si `gap_end - gap_start >= MIN_VISUAL_GAP_US` :
    - Ajouter 1 `RetentionHotspot` :
      - `code`: `"VISUAL_GAP_DETECTED"`
      - `severity`: `"warning"`
      - `start_us`: `gap_start`, `duration_us`: `gap_end - gap_start`
      - `message`: format!(`"Trou visuel de {:.1} s détecté pendant la narration dans le Hook ({:.1}s–{:.1}s)."`, ...)
      - `suggested_command`: `"editing-studio timeline insert-media <request.json>"`
    - Appliquer `pacing_score = pacing_score.saturating_sub(15).max(20)`.

### 2.4 Trois tests unitaires obligatoires (`retention_audit.rs` / `auto_captions.rs`)
1. `retention_audit_flags_slideshow_hook_without_video_or_animated_graphics` : 3 `ImageClip` sur 0–30 s => `SLIDESHOW_HOOK_NO_MOTION` présent et `hook_score` pénalisé ; ajout d'un `VideoClip` dans le Hook => `SLIDESHOW_HOOK_NO_MOTION` absent.
2. `retention_audit_flags_captions_occluded_by_visual_track_above` : piste `Video` en index 0 + `Légendes Auto` en index 1 avec chevauchement => `CAPTIONS_OCCLUDED_BY_VISUAL` présent ; après appel à `insert_caption_segments_into_composition` (qui remonte `"Légendes Auto"` en index 0) => `CAPTIONS_OCCLUDED_BY_VISUAL` absent.
3. `retention_audit_flags_visual_gap_during_audio_hook` : voix 0–30 s + visuel 0–27 s => `VISUAL_GAP_DETECTED` présent (`start_us == 27_000_000`, `duration_us == 3_000_000`) ; prolongé jusqu'à 30 s => `VISUAL_GAP_DETECTED` absent.

---

## 3. Mise à Jour des 2 Skills Globaux (Source de Vérité Rust)

### 3.1 `native/track-content-desktop/resources/editing-studio/visual-skills/visual_production_director.md`
Conserver les 6 étapes existantes et ajouter une section dédiée `## Les 5 lois impératives de production faceless (anti-diaporama)` couvrant explicitement :
1. **Loi Anti-Diaporama (30 fps obligatoire) :** interdiction stricte d'aplatir des graphiques, compteurs, cartes Bento ou schémas de workflow en suite de PNG fixes (`ImageClip`). Chaque scène data, comparaison ou schéma doit être rendue en **vrai clip vidéo MP4 animé à 30 fps** (HTML/SVG + `gsap-3.14.2` local ou rendu `code_motion` / `vector_rig`) avec mouvement interne continu (barres qui grandissent, compteurs qui roulent, flèches Trim Path tracées nœud par nœud, éléments révélés au mot exact — zéro frame gelée > 1,5 s).
2. **Loi des 3 Références 100 % Faceless :** pour toute chaîne faceless, le Lookbook préalable (3 vidéos récentes) doit inclure des références **100 % faceless animées** (ex. ByteByteGo, Fireship, CodeHead en Tech/SaaS), jamais uniquement des créateurs face-caméra.
3. **Loi Capture UI Réelle :** ne jamais fabriquer de fausse carte de remplacement si un site bloque le mode headless (Cloudflare) ; utiliser le navigateur intégré CEF du Studio (`browser` / `sites`) pour capturer la vraie page officielle et l'animer avec zoom/surlignage.
4. **Loi Ordre Z & Couverture Continue :** la piste `Légendes Auto` doit toujours rester à l'index `0` de `comp.tracks` (au-dessus de tous les visuels), et la couverture visuelle doit être continue à 100 % sur toute la plage audio (0 trou >= 0,5 s).
5. **Loi Mixage SFX Audible :** les SFX tactiles (`sfx:pop_badge`, `sfx:click_ui`, `sfx:whoosh_soft`, `sfx:hit_editorial`, `sfx:camera_shutter`, `sfx:chime_insight`) doivent rester audibles sous la voix (`gain` ~0,45 à 0,65 selon la source, jamais étouffés sans lit sonore) + léger tapis ambiant ou lit musical libre CC0 ducké sous la voix.

Mettre à jour `visual_production_director.json` (`prompt_template_fr`) pour rappeler la loi anti-diaporama 30 fps et les références faceless.

### 3.2 `native/track-content-desktop/resources/editing-studio/workflow-skills/ypp_retention_anti_slop_audit.md`
Mettre à jour la procédure et les critères pour inclure :
- Capture ciblée du Hook via `editing-studio preview capture --project-id <id> --composition-id <id> --contact-sheet 12 --start-sec 0 --end-sec 30`.
- Contrôle explicite des 3 hotspots anti-diaporama de `editing-studio retention audit` : **`SLIDESHOW_HOOK_NO_MOTION`** (0 diaporama PNG pur sur le Hook), **`CAPTIONS_OCCLUDED_BY_VISUAL`** (piste `Légendes Auto` en index 0) et **`VISUAL_GAP_DETECTED`** (0 trou visuel >= 0,5 s).
- Mettre à jour `ypp_retention_anti_slop_audit.json` (`prompt_template_fr`) en cohérence.

---

## 4. Références 100 % Faceless dans BenchLab (`ch_c79df4bc63454c628e44a7ad84c3f297`)

Après recompilation du binaire debug et synchronisation des skills (`editing-studio skills sync-agent-standard`) :
1. Vérifier `workspace status` : confirmer que la chaîne active est bien `ch_c79df4bc63454c628e44a7ad84c3f297` (BenchLab). Si une autre chaîne est active, ne basculer qu'après contrôle qu'aucune autre session ne travaille dessus.
2. Importer les 3 créateurs 100 % faceless de référence dans `creators_radar` de BenchLab :
   - Pôle `us_vanguard` (`marketLang: "en"`) :
     - `https://www.youtube.com/@ByteByteGo`
     - `https://www.youtube.com/@Fireship`
   - Pôle `rising_challengers` (`marketLang: "en"`) :
     - `https://www.youtube.com/@CodeHead1`
   - Si un `@handle` échoue à la résolution YouTube, utiliser l'URL directe de la vidéo étalon correspondante :
     - ByteByteGo : `https://www.youtube.com/watch?v=-7M4JuxdWwc`
     - Fireship : `https://www.youtube.com/watch?v=bS9R6aCVEzw`
     - CodeHead : `https://www.youtube.com/watch?v=_Wf0NikMyAA`
3. Vérifier `creators references top3 --channel-id ch_c79df4bc63454c628e44a7ad84c3f297 --count 3 --window-days 90` (ou 180) et noter les vidéos retournées.

---

## 5. Validation Finale, Contrôle sur EP01 & Commit Propre

1. Vérifier que `track-content-desktop.exe` est **fermé** avant toute compilation.
2. Exécuter `powershell -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` : **6/6 PASS** (`FAIL: 0`, `WARN: 0`, 0 warning Clippy, 0 erreur svelte-check, tous les tests Rust verts dont les 3 nouveaux tests `QG3`).
3. Compiler le binaire debug : `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`.
4. Synchroniser les Skills globaux : `track-content-desktop.exe --compact editing-studio skills sync-agent-standard`.
5. **Preuve terrain lecture seule sur EP01 BenchLab** (`projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38`, `a5d280a4-78e3-45c3-a91d-f90dfc0c6af9`) : lancer `editing-studio retention audit` et vérifier que le diaporama actuel est bien sanctionné (`SLIDESHOW_HOOK_NO_MOTION` et/ou `CAPTIONS_OCCLUDED_BY_VISUAL` / `VISUAL_GAP_DETECTED`).
6. Rédiger le rapport concis `native/track-content-desktop/docs/quality-guard-evolution/LOT-QG3-REPORT.md` (résultats Gate 6/6, preuve audit EP01, créateurs faceless ajoutés, `git status --short`).
7. Faire un commit git propre incluant uniquement les fichiers code/skills/docs de `QG3` (`auto_captions.rs`, `retention_audit.rs`, `visual_production_director.{md,json}`, `ypp_retention_anti_slop_audit.{md,json}`, `docs/quality-guard-evolution/{MASTER-PLAN,LOT-QG3-SPEC,LOT-QG3-REPORT}.md`), **sans** `project/00000020/`, **sans** `EP01-BENCHLAB-*.md`, **sans** `.agents/skills/tc-*` et **sans** `maintenance-gate-report.md`.
