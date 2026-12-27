# Guide de Revue, Raccordement & Correction Locale — Lots B0 → B4

- **Livré par Cloud :** bundle `tc_v1.198.0_browser_ux_lots_b0_to_b4.zip`
- **Rôle de l'Agent Local :**
  1. Revoir intégralement le code écrit par le Cloud sur les Lots **B0 → B4**.
  2. Corriger tout défaut, angle mort ou écart détecté.
  3. Effectuer les raccordements dans les gros fichiers Rust existants (`flow_browser.rs`, `controller.rs`, `media_helpers.rs`, `browser-runtime/src/host.rs`, `protocol.rs`, `embed.rs`, `ui_bridge/browser.rs`, `browser_dispatch.rs`, `ui_v2/mod.rs`, `host_cef_slot.rs`, `cef_compositor.rs`, `parity_contract_tests.rs`).
  4. Produire les captures réelles + maquettes PNG B0, exécuter les validations complètes (`pnpm check`, `pnpm build`, `cargo clippy --bins --tests -- -D warnings`, `cargo test`, `Invoke-MaintenanceGate.ps1`) et rédiger le rapport consolidé :
     **`native/track-content-desktop/docs/browser-ux-evolution/ALL-B-LOTS-LOCAL-REPORT.md`**
     afin que l'Architecte Cloud réalise son **audit final et vérification complète**.

---

## Inventaire exact du code livré par le Cloud dans `tc_v1.198.0`

| Lot | Fichiers livrés directement sur disque | État à la livraison Cloud | Travail local attendu |
| :--- | :--- | :--- | :--- |
| **B0** | `docs/browser-ux-evolution/mockups/browser-ux-mockups.html` | Maquette HTML/CSS déterministe 5 vues (Clair/Sombre, 1360×860 & 980×680) | Commit d'hygiène `Tabstrip` si non fait + captures baseline WebView2 + rendu PNG dans `design/native-desktop-mockups/browser-ux-2026-12-26/` + `README.md` |
| **B1** | `src/sites/flow_browser/capture_actions.rs` + nettoyage UI `Médias -> Visuels` & retrait `mediaGalleryModal` | Module Rust prêt + UI déjà basculée | Déclarer `mod capture_actions;` dans `flow_browser.rs`, exposer `switch_controlled_mode_for_user` + `reverify_pending_import` / `retry_failed_items` / `release_pending_import` dans `controller.rs` (réf. `6280e730^`), supprimer `_ => {}` et `let _ =` dans `media_helpers.rs:1985-2040`, tester en réel |
| **B2** | `navigatorActions.svelte.ts`, `NavigatorActions.svelte`, `NavigatorSessionsDrawer.svelte`, `NavigatorRail.svelte`, `NavigatorWorkspace.svelte`, `Titlebar.svelte`, `App.svelte`, `browser.svelte.ts`, `navigator-workspace.css`, `shell-overhaul.css` | **100 % codé & compilable** | Relire, corriger tout détail CSS/TS/a11y, ajouter la persistance SQLite de `railCollapsed`, enregistrer dans `parity_contract_tests.rs`, vérifier en live Clair & Sombre à `1360×860` et `980×680` |
| **B3** | `browser-runtime/src/favicons.rs` + client UI `ensureFavicon` + `Ctrl+T`/`Ctrl+W` focus WebView2 | Module Rust + UI prêts | Monter `PROTOCOL_VERSION = 10 -> 11`, brancher `favicons.rs` dans `host.rs`/`embed.rs`/`media_helpers.rs`/`browser_dispatch.rs`, unifier `+` & `Ctrl+T`, câbler `IDC_CLOSE_TAB` & verrou capture, recompiler `browser-runtime` |
| **B4** | `src/ui_v2/browser_occlusion.rs` + collecte `occlusionRects` dans `NavigatorWorkspace.svelte` | Module Rust + UI prêts | Déclarer `mod browser_occlusion;` dans `ui_v2/mod.rs`, ajouter `occlusion_rects` dans `ui_bridge/browser.rs` & `browser_dispatch.rs`, soustraire les rects dans `host_cef_slot.rs` / `cef_compositor.rs`, valider le prototype en live |

---

## Règles de Validation avant retour à l'Architecte Cloud
- Fermer `track-content-desktop.exe` avant `cargo test` / `Invoke-MaintenanceGate.ps1` (évite `os error 5`).
- Ne pas toucher aux fichiers protégés (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `scripts/bridge-watch.ps1`).
- 0 `#[allow(dead_code)]`, 0 `Command::new` brut, 0 fichier Rust > 200 Ko, 0 fichier UI v2 > 45 Ko, 100 % `tokens.css`.
- Consigner dans `native/track-content-desktop/docs/browser-ux-evolution/ALL-B-LOTS-LOCAL-REPORT.md` :
  - Chaque bug/ajustement trouvé dans le code Cloud et la correction apportée.
  - Les tailles exactes en octets de tous les fichiers créés/modifiés.
  - Les résultats exacts de `pnpm check`, `pnpm build`, `cargo clippy --bins --tests -- -D warnings`, `cargo test`, `browser-runtime` tests/build, et `Invoke-MaintenanceGate.ps1`.
  - Les observations de revue visuelle réelle (1360×860 et 980×680, Clair & Sombre).
