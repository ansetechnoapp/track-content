# Plan Directeur — Storyboard Natif Agent-First & Expérience 3 Distances (Lots 0 → 4)

- **Date :** 2026-12-28
- **Base :** `main @ 4093263e` (`backend/desktop/` + `frontend/desktop-ui/`)
- **Synthèse d'architecture :** fusion complète de l'avis local (`docs/architecture-review/STORYBOARD-WORKFLOW-LOCAL-OPINION.md`), de l'architecture planches-contacts agent-first, et des 3 décisions produit verrouillées par l'utilisateur.
- **Statut :** **CLÔTURÉ · VALIDÉ (6/6 Gate PASS)**

---

## 1. Décisions Produit Verrouillées (Non Négociables)

1. **Non bloquant par défaut + Interrupteur permanent `[ ⚡ Auto continu | ✋ Pause après storyboard ]` :**
   - Par défaut (`pauseAfterStoryboard: false`), le storyboard ne bloque jamais l'agent : il produit le storyboard, passe ses contrôles automatiques et son auto-audit visuel sur planches-contacts PNG, marque les actes « non relu », puis poursuit jusqu'au rendu final.
   - Un interrupteur toujours visible dans l'en-tête de l'écran **Visuels / Storyboard** permet à tout moment de basculer sur **`✋ Pause après storyboard`** (`pauseAfterStoryboard: true`), synchronisé dans `ReviewPolicy` (`active-planner review-policy`) : l'agent s'arrête alors proprement à la porte Storyboard (étape 09), poste une carte dans la Boîte de Décisions et reprend dès validation humaine ou retour en Auto continu.
2. **1 à N vignettes par plan (sans plafond artificiel à 12) + Aperçu composite des A-roll / B-roll vidéo :**
   - Un plan simple (photo 2.5D, KPI, B-roll court) porte **1 image clé** (état final lisible), sans remplissage forcé.
   - Un plan riche, évolutif ou image-vers-vidéo peut porter **2 à N vignettes** (6, 12, 18, 24… sans limite à 12), présentées par une vignette maîtresse sur le mur du film et une bande complète à l'ouverture du plan.
   - Pour tout **A-roll ou B-roll vidéo**, le storyboard n'embarque jamais des centaines de lecteurs `<video>` dans la grille : il génère des **images fixes représentatives** extraites du rush vidéo avec **l'exemple des modifications visuelles prévues compositées par-dessus** (recadrage / zoom punch-in, textes / titres / sous-titres clés, badges / graphiques LiveScene, ambiance World, masque sujet).
   - Tant qu'un plan n'a pas encore de média sourcé, **le logiciel dessine lui-même la carte d'intention** (texte, foyer, matière, modifications prévues). Tout média provisoire porte `isWorkingCard: true` et est **bloqué** au transfert timeline / export.
3. **Granularité Acte par Acte (+ raccourci « Tout valider ») & Validation Humaine Calculée par Empreinte :**
   - Long format (> 90 s) : validation **acte par acte** avec bouton franc (`Valider l'acte 2 (26 plans, dont 18 jamais ouverts)`) + bouton global **`Tout valider`**. Court format (≤ 90 s) : bloc unifié.
   - La validation humaine est **calculée par empreinte SHA-256 du plan** : retoucher 3 plans ne fait retomber que ces 3 plans dans la vue *Avant / Après*, sans jamais invalider les autres.
   - **Un agent ne peut jamais s'auto-valider** : son auto-audit est journalisé comme `agent_audited`, jamais comme `human_approved`.
4. **Une seule vérité (`ScriptVisualDocument`) + 1 seule page à 3 distances :**
   - Zéro 6ᵉ format parallèle et zéro 11ᵉ vue dans la Sidebar.
   - L'onglet **`Script & Passages`** dans **Visuels** devient **`Storyboard`** (3 distances : **Film · Acte · Plan**), et le libellé *Storyboard* de *Motion Templates* est renommé en **`Images du modèle`**.

---

## 2. Feuille de Route Consolidée (Lots 0 → 4)

| Lot | Périmètre | Spec dédiée |
| :--- | :--- | :--- |
| **Lot 0** | Réparation critique de la boucle de revue **Frame & Design** (`design.rs`, `studio_frame_review.rs`, `frameReviewStore.svelte.ts`, `FrameReviewAnchorOverlay.svelte`, `FrameReviewCommentsSection.svelte`, `StudioFrameReviewView.svelte`) : débloquer `accept_correction` / `request_rework` hors tests, ajouter `reopen_comment` / `dismiss_comment`, afficher toutes les erreurs (0 bouton muet), corriger coordonnées de repères sur image réelle + zoom et ratio des vignettes. | `LOT-0-SPEC.md` |
| **Lot 1** | Vue **Storyboard** 3 distances (Film · Acte · Plan) dans **Visuels** sur le SSOT `ScriptVisualDocument`, renommage *Images du modèle* dans *Motion Templates*, et interrupteur `[ ⚡ Auto continu | ✋ Pause après storyboard ]` branché sur `ReviewPolicy`. | `LOT-1-SPEC.md` |
| **Lot 2** | Boucle de revue complète à portée contextuelle (`film | act | selection | plan | region | words`), validation humaine par empreinte (impossible à usurper par un agent), marqueur `j'hésite`, et porte conditionnelle étape 09 (`apply_review_policy_to_steps`). | `LOT-2-SPEC.md` |
| **Lot 3** | Plans enrichis (regroupement de beats, 1..N images sans plafond 12), aperçu statique composite A-roll / B-roll avec modifications visuelles, verrou anti-`carte de travail`, et planches-contacts PNG paginées 4×3 (`editing-studio storyboard render-sheet`) pour auto-audit multimodal agent. | `LOT-3-SPEC.md` |
| **Lot 4** | **Animatique** (lecture voix synchronisée sur les images composites du storyboard sans toucher à la timeline, pause + remarque clavier), vue **Avant / Après** (*Depuis votre dernière visite*), et détection non destructive d'écart **Montage ↔ Storyboard**. | `LOT-4-SPEC.md` |

---

## 3. Garde-fous Techniques Invariants

- **Fichiers protégés intacts :** `backend/desktop/Cargo.toml`, `Cargo.lock`, `frontend/desktop-ui/package.json`, `pnpm-lock.yaml`, `backend/desktop/src/storage/mod.rs` (0 octet ajouté — toutes les tables storyboard sont auto-initialisées dans `src/editing_studio/storyboard/store.rs`), `scripts/bridge-watch.ps1`.
- **Modularité stricte :** `0` fichier Rust `> 204 800 o`, `0` fichier UI v2 `> 46 080 o` (notamment `StudioFrameReviewView.svelte` maintenu `< 44 000 o` grâce aux sous-composants extraits), `0 #[allow(dead_code)]`, `0 std::process::Command::new` (`tests/no_unprotected_commands.rs` à 100 % PASS).
- **Design System UI v2 :** `100 %` variables `tokens.css` (Clair & Sombre), `0` couleur hexadécimale ajoutée, `0` erreur et `0` warning `svelte-check` dans tous les fichiers touchés/créés.
- **Parité Agent-First :** 100 % des routes `editing-studio storyboard *` ↔ RPC `studio.storyboard.*` ↔ 4 schémas JSON Draft 2020-12 ↔ `agent_registry` SSOT (`catalog_cli_storyboard.rs`) ↔ `parity_contract_tests.rs`.
- **Rapport de clôture attendu de l'agent local :** `backend/desktop/docs/storyboard-evolution/STORYBOARD-LOTS-0-TO-4-REPORT.md`.
