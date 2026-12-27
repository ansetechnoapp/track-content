# LOT-H1-AUDIT — Audit Architecte Cloud & Correctifs Directs (v1.55.1)

Date : 2026-12-09  
Périmètre audité : **10 fichiers** (`LOT-H1-REPORT.md`, `host_cef_slot.rs`, `cef_compositor.rs`, `ui_v2/mod.rs`, `parity_contract_tests.rs`, `audioEngine.ts`, `studioPlayback.ts`, `StudioPreviewStage.svelte`, `studio-layout.css`, `NavigatorWorkspace.svelte`)  
Verdict : **7/7 PORTES AU VERT (1 284 tests PASS, 0 warning Clippy, `StudioPreviewStage.svelte` = 43 673 o ≤ 45 Ko) — 3 DÉFAUTS DÉTECTÉS À L'AUDIT ET CORRIGÉS DIRECTEMENT DANS `tc_v1.55.1_h1_audit_fixes.zip`**

---

## Correctifs appliqués directement dans `tc_v1.55.1`

1. **`src/ui_v2/cef_compositor.rs` (CRITIQUE — `SetWindowPos` court-circuité lors du `ShowWindowAsync(SW_HIDE)` + champ mort `last_async_show`) :**
   - Dans `demote_other_cef_siblings`, `last_async_hide.insert(raw, now)` était exécuté dans le bloc `if hide_child` puis relu 5 lignes plus bas avant `SetWindowPos`, ce qui faisait toujours passer `throttled = true` et empêchait `SetWindowPos(child, webview_hwnd, ..., SWP_ASYNCWINDOWPOS)` de s'exécuter sur la 1re frame de masquage. Unifié en une seule vérification de throttle par enfant, suppression du champ inutilisé `last_async_show`, et passage du chemin `HostSlot` par `compute_cutout_in_webview_client` (clamp + mappage exact).
2. **`src/ui_v2/mod.rs` & `src/ui_v2/host_cef_slot.rs` (HAUT — garde `hf_identity.is_some()` + `parent_is_exposed` + fuite `HRGN`) :**
   - Empêcher d'afficher `HostCefSlot` et de creuser un trou GDI vide tant que `hf_identity` est `None` ou que la fenêtre hôte est réduite (`parent_is_exposed(window)`).
   - Libérer explicitement `HRGN` via `DeleteObject(rgn)` si `SetWindowRgn` échoue dans `show_clipped_sync`, et ne réappeler `ShowWindow`/`SetWindowPos` que sur transition caché → visible.
3. **`resources/ui-v2/src/lib/audioEngine.ts` (HAUT — Seek fiable avant `loadedmetadata` + arrêt à `clip.endUs` en mode streaming `HTMLAudioElement`) :**
   - Attendre `loadedmetadata` (`{ once: true }`) lorsque `offsetSec > 0 && el.readyState < 1` avant d'appliquer `el.currentTime = offsetSec` et `el.play()`.
   - Planifier un timer d'arrêt dans `this.streamTimers` à `remainingTimelineSec / safeRate` pour qu'un clip audio rogné ne déborde jamais au-delà de `clip.endUs`.
