# LOT-FS3-SPEC — Moteur Cloud 0 € (`cloud.rs` : API Gemini Free Tier Vision + Garde-fou `BILLING_REQUIRED_BLOCKED` sur API Image Payante) & 6 Composants Éditoriaux Synchronisés sur `ChannelDna` (Vague Code-Only 3)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-19 (Révision v3 — **0 € · Zéro IA Locale · API Gemini Free Vision + Google Flow CEF**)  
**Plan parent :** `native/track-content-desktop/docs/frame-design-evolution/MASTER-PLAN.md`  
**Règle d'exécution (Vague Code-Only) :** Ne lancer **aucune** commande `cargo` ni `pnpm` à la fin de FS3. Enchaîner directement sur `LOT-FS4-SPEC.md`.

---

## 0. Inventaire Exact des Fichiers (Vague 3 — FS3)

### Nouveaux fichiers à créer (2)
1. `native/track-content-desktop/src/editing_studio/frame_studio/cloud.rs` *(< 18 Ko — moteur cloud 0 € via `reqwest` déjà dans `Cargo.toml` : **Voie A GRATUITE** `gemini_vision_free` sur `generativelanguage.googleapis.com/v1beta` avec `gemini-3.8-flash` / `gemini-3.5-flash-lite` pour analyser la frame, détecter les boîtes englobantes, suggérer `z_depth` & zones sûres et générer des prompts Nano Banana 3 sur mesure pour **Google Flow CEF** ; **Voie B OPTIONNELLE PAYANTE** `gemini_image_paid` / `layered_rest` protégée par `allow_paid_image_api` + garde-fou `BILLING_REQUIRED_BLOCKED`)*
2. `native/track-content-desktop/src/editing_studio/frame_studio/components.rs` *(< 18 Ko — catalogue de 6 Composants Éditoriaux Paramétriques en SVG déterministe synchronisés sur `ChannelDna` / `niche_style_profiles` + rendu `resvg` pour `inspect` et `materialize`)*

### Fichiers existants à modifier (7 — modifications chirurgicales)
1. `native/track-content-desktop/src/editing_studio/frame_studio/mod.rs` *(déclarer `pub mod cloud; pub mod components;`)*
2. `native/track-content-desktop/src/editing_studio/frame_studio/decompose.rs` *(brancher `strategy = "gemini_vision_free"` et `strategy = "gemini_image_paid"` vers `cloud.rs`, avec repli automatique propre vers `google_flow_cef` + `native_rust`)*
3. `native/track-content-desktop/src/editing_studio/frame_studio/inspect.rs` *(rendre les calques `CalloutComponent` via `components::render_component_svg(...)` + `resvg`)*
4. `native/track-content-desktop/src/editing_studio/frame_studio/materialize.rs` *(matérialiser les calques `CalloutComponent` en assets SVG/PNG nets sur la piste `FD · Titres/Callouts`)*
5. `native/track-content-desktop/src/agent_cli/editing_studio/frame_studio.rs` & `native/track-content-desktop/src/ui_bridge/studio_frame_studio.rs` & `native/track-content-desktop/src/agent_registry/catalog_cli_frame_studio.rs` *(ajouter la 10ᵉ commande `editing-studio frame-studio components` ↔ `studio.frame_studio.components`)*
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-design/FrameDesignInspectorPanel.svelte` *(activer le bouton **`Analyser la scène (Gemini API Gratuite)`** affichant le diagnostic spatial + boutons 1-clic vers les 6 Composants de Niche + mention claire `Tier payant requis` sur l'option `gemini_image_paid`)*
7. `native/track-content-desktop/src/editing_studio/frame_studio/tests.rs` *(ajouter 5 tests hors-ligne : résolution des 6 composants avec jetons `ChannelDna`, rendu SVG valide par `resvg`, parseur JSON strict de réponse `gemini_vision_free` → mise à jour `subject_bbox_norm` + `flow-handoff-prompt.json`, blocage `BILLING_REQUIRED_BLOCKED` quand `gemini_image_paid` est demandé sans `allow_paid_image_api = true`, et repli propre sans appel réseau quand aucune clé API n'est présente).*

---

## 1. Moteur Cloud 0 € (`cloud.rs`) : API Gemini Gratuite + Garde-fou Zéro Facturation

### 1.1 Voie A — `gemini_vision_free` (100 % GRATUIT · Free Tier AI Studio)
- Utilise la clé Gemini déjà stockée dans Windows Keyring (`TrackContentDesktop`, même accès que `voice_studio/keyring_store.rs`) ou `GEMINI_API_KEY`.
- Endpoint : `https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent` avec modèle par défaut **`gemini-3.8-flash`** (repli configurable `FRAME_STUDIO_VISION_MODEL`, ex. `gemini-3.5-flash-lite` — tous deux sur le Free Tier vérifié déc. 2026).
- Envoie la frame réduite (`<= 1024 px` JPEG/PNG base64) avec `responseMimeType: "application/json"` et demande :
  - `subject_bbox_norm: [x, y, w, h]` + `subject_label`,
  - `recommended_z_depths: { background, midground, subject }`,
  - `safe_title_placement: "behind_subject" | "top_left_safe" | "top_right_safe" | "bottom_left_safe"`,
  - `flow_clean_plate_prompt`: prompt anglais ultra-précis pour **Nano Banana 3 dans Google Flow CEF** afin de reconstruire le fond exact derrière le sujet détecté,
  - `flow_subject_prompt`: prompt anglais ultra-précis pour isoler le sujet en RGBA propre dans Google Flow CEF.
- **Effet immédiat dans le document :**
  1. Applique `subject_bbox_norm` pour produire immédiatement un premier découpage `native_rust` cadré sur le vrai sujet (plus précis qu'une boîte centrée générique),
  2. Écrit `flow-handoff-prompt.json` enrichi des prompts sur mesure de la scène, prêt pour un passage 1-clic dans **Google Flow CEF** (gratuit) puis `import-layers`.

### 1.2 Voie B — `gemini_image_paid` / `layered_rest` (Verrouillée 0 € par défaut)
- **`gemini_image_paid` (`gemini-nano-banana-3` ou `FRAME_STUDIO_IMAGE_MODEL`) :**
  - **Refusée immédiatement avec code `BILLING_REQUIRED_BLOCKED`** si `allow_paid_image_api != true` (évite toute facture surprise ou erreur 429 sur clé Free Tier).
  - Même si `allow_paid_image_api == true`, toute réponse HTTP `402` / `403` / `429` mentionnant billing/free tier est traduite en `BILLING_REQUIRED_BLOCKED` avec bascule propre vers `google_flow_cef` + `native_rust`.
- **`layered_rest` :** actif uniquement si `FRAME_STUDIO_LAYERED_API_URL` est configuré par l'utilisateur.
- **Zéro appel réseau pendant `cargo test`**, **0 nouvelle crate dans `Cargo.toml`**.

---

## 2. Catalogue de 6 Composants Éditoriaux Synchronisés sur `ChannelDna` (`components.rs`)

Chaque composant lit automatiquement la palette et la typographie de la niche active (`workspace_channels.channel_dna` / `niche_style_profiles`, palette sombre haute lisibilité par défaut `#0f172a` / `#f8fafc` / `#38bdf8` / `#facc15`) :
1. **`kpi_stat_card`** (*Carte Chiffre Clé*) : `value`, `label`, `source`, `trend` (`"up" | "down" | "neutral"`).
2. **`source_citation_pill`** (*Cartel Source / Preuve*) : `source_name`, `date_label`, `excerpt`.
3. **`magnifier_callout`** (*Loupe de Zoom*) : cercle de mise en évidence + tige + étiquette (`label`, `accent_hex`).
4. **`curved_arrow_note`** (*Flèche d'Annotation*) : flèche vectorielle courbée + libellé (`label`, `direction`: `"left" | "right" | "up" | "down"`).
5. **`chapter_tag_badge`** (*Badge Chapitre / Acte*) : `index`, `title`, `subtitle`.
6. **`compare_split_pill`** (*Comparateur Avant / Après*) : `left_label`, `left_value`, `right_label`, `right_value`.

Rendu SVG pur échappé XML (`render_component_svg`) identique entre l'UI v2, `inspect --parallax-test-grid` et `materialize`.
