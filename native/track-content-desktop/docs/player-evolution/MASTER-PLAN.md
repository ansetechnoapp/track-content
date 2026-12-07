# Plan Directeur — Évolution des Lecteurs Vidéo (L1 → L3 + L2-FIX)

Document de pilotage d'architecture pour l'évolution progressive des **deux lecteurs** de Track Content Desktop (`--ui=v2`) :
1. **Lecteur central de montage** (`StudioPreviewStage.svelte` + `src/components/studio/preview/*` + `studio.svelte.ts` + `studioPlayback.ts` + `audioEngine.ts`)
2. **Lecteur vidéo de revue** (`VideoReviewStage.svelte` + `StudioVideoReviewView.svelte` + `videoReviewStore.svelte.ts`)

---

## Feuille de route des Lots

| Lot | Périmètre principal | Spécification & Audit | Rapport local | Statut |
| --- | --- | --- | --- | --- |
| **Lot L1** | **Fiabilité, Audio, Effets & Transport Pro (Lecteur central + AudioEngine + Aperçu agrandi)** | `LOT-L1-SPEC.md` · `LOT-L1-AUDIT.md` | `LOT-L1-REPORT.md` | **Validé (Audit + Build + Cargo OK)** |
| **Lot L2** | **Canevas interactif & Aides visuelles pro (Lecteur central + `setKeyframes` Rust)** | `LOT-L2-SPEC.md` · `LOT-L2-AUDIT.md` | `LOT-L2-REPORT.md` | **Validé initialement — stabilisé par L2-FIX** |
| **Lot L3** | **Évolution complète du Lecteur vidéo de revue (`VideoReviewStage.svelte`)** | `LOT-L3-SPEC.md` · `LOT-L3-AUDIT.md` | `LOT-L3-REPORT.md` | **Audit livré — validation `pnpm build` finale** |
| **Lot L2-FIX** | **Stabilisation complète du canevas interactif, contrat Keyframes `snake_case`, file de mutations sans conflit, physique de resize naturelle, hit-testing `z-index` & rendu `TextTreatment`** | `LOT-L2-FIX-SPEC.md` · `LOT-L2-FIX-AUDIT.md` | `LOT-L2-FIX-REPORT.md` | **Audit livré — 6 correctifs chirurgicaux en attente d'application locale** |
