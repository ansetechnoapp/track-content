# LOT-B1-SPEC — Rebranchement Rust & UI de `Capturer des médias`, `Importer (N)` et `Médias N` (Zéro Silence)

- **Plan parent :** `native/track-content-desktop/docs/browser-ux-evolution/MASTER-PLAN.md`
- **Prérequis bloquant :** **Lot B0 validé par l'utilisateur.** Ne pas démarrer ce lot tant que l'utilisateur n'a pas approuvé les maquettes B0 et donné le feu vert pour B1.
- **Rapport obligatoire :** `native/track-content-desktop/docs/browser-ux-evolution/LOT-B1-REPORT.md`

---

## 0. Objectif & Fichiers Protégés

Réparer intégralement les 3 parcours cassés ou factices identifiés lors de l'audit local (`BROWSER-UX-LOCAL-OPINION.md`), **avant** de déplacer ces boutons dans `Titlebar` au Lot B2 :
1. **`Capturer des médias`** fonctionne de bout en bout pour un utilisateur humain (bascule propre vers le mode contrôlé si `!controlled`, reprise automatique du picker via `resume_picker_after_mode_switch`, message clair avant/pendant la relance CEF, zéro erreur avalée).
2. **`Importer (N)`**, **`Vérifier`**, **`Dossier`**, **`Libérer`** et **`RetryFailures`** sont tous réellement exécutés côté Rust (suppression totale du `_ => {}` silencieux dans `media_helpers.rs:2034`, match exhaustif imposé par le compilateur).
3. **`Médias N`** ne montre plus une modale coquille vide masquant la page web : ouvre directement la vue **`Visuels`** (`app.openStudioView('script_visuals')`) quand un projet est actif (ou le sélecteur Projets sinon), avec nettoyage du code mort `mediaGalleryModal` si plus aucun consommateur ne l'utilise.

### Fichiers STRICTEMENT PROTÉGÉS (0 octet modifié)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/package.json`
- `native/track-content-desktop/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `scripts/bridge-watch.ps1`

---

## 1. Étape 1 — Restaurer les Actions Capture & Import dans `src/sites/flow_browser/capture_actions.rs`

1. **Inspection historique de référence :** consulter `git show 6280e730^:native/track-content-desktop/src/sites/flow_browser/ui.rs` (en lecture seule) pour retrouver les contrats métier exacts de `switch_mode(true)`, import différé, revérification, relance des échecs, ouverture du dossier d'import et libération d'un import en attente — **sans jamais réintroduire la moindre trace d'`egui`**.
2. **Créer `native/track-content-desktop/src/sites/flow_browser/capture_actions.rs` (< 25 Ko)** et le déclarer dans `src/sites/flow_browser.rs` (qui pèse 136,8 Ko : ne pas le gonfler inutilement, déporter la logique dans `capture_actions.rs`).
3. **Méthodes publiques pures (sans `egui`) à implémenter sur `FlowBrowser` dans `capture_actions.rs` :**
   - `pub fn toggle_media_picker_for_user(&mut self) -> Result<(), String>` :
     - Si le navigateur est en train de fermer ou d'importer (`import_busy()`), retourner une erreur explicite lisible en français (affichée dans `last_error` / `footerErrors`).
     - Si `!self.controlled` :
       - Armer `self.resume_picker_after_mode_switch = true;`
       - Appeler la bascule contrôlée (`switch_mode(true)`) en mettant un statut explicite pour l'utilisateur : `"Activation de la capture média · réouverture rapide des onglets…"` (pour que le redémarrage CEF imposé par `flow_browser.rs:2134-2139` soit transparent et attendu).
     - Si `self.controlled` et contrôleur connecté : appeler `self.toggle_media_picker()`.
     - Si `self.controlled` mais contrôleur pas encore prêt : armer `self.resume_picker_after_mode_switch = true` et indiquer `"Connexion au sélecteur média en cours…"`.
   - `pub fn trigger_media_import(&mut self, target_project: Option<media_import::Project>) -> Result<(), String>` :
     - Vérifier qu'un projet cible valide existe (sinon retourner une erreur explicite + signal `openProjectSelector` si approprié).
     - Démarrer l'import via `controller` (`Command::ImportDeferred` ou reprise de `pending_import` si existant).
   - `pub fn reverify_pending_import(&mut self) -> Result<(), String>` :
     - Restaurer la commande/méthode de revérification manquante dans `src/sites/flow_browser/controller.rs` (autour des lignes 79–88) et la relayer proprement.
   - `pub fn retry_failed_media_imports(&mut self) -> Result<(), String>` :
     - Relancer les éléments en échec de l'import courant ou retourner une erreur claire si aucun échec en attente.
   - `pub fn open_media_import_folder(&self) -> Result<(), String>` :
     - Ouvrir le dossier d'import actif (ou le dossier média du projet cible) de façon sécurisée et bornée au dossier projet canonique (réutiliser le helper d'ouverture Explorer existant ou la commande protégée conforme à `no_unprotected_commands`).
   - `pub fn release_pending_import(&mut self) -> Result<(), String>` :
     - Libérer proprement `pending_import` côté contrôleur et rafraîchir le statut.

---

## 2. Étape 2 — Match Exhaustif & Remontée d'Erreurs dans `src/sites/media_helpers.rs`

Dans `native/track-content-desktop/src/sites/media_helpers.rs` (`execute_browser_ui_command`, lignes ~1985–2040) :
1. **Supprimer totalement le wildcard `_ => {}`** : matcher **explicitement** chaque variante de `BrowserUiCommand` (`src/ui_bridge/browser.rs:30-60`) afin que le compilateur Rust bloque tout futur oubli.
2. **Brancher toutes les commandes média :**
   - `BrowserUiCommand::MediaTogglePicker` -> `self.flow_browser.toggle_media_picker_for_user()`
   - `BrowserUiCommand::MediaImport` -> `self.flow_browser.trigger_media_import(target_project)`
   - `BrowserUiCommand::MediaReverify` -> `self.flow_browser.reverify_pending_import()`
   - `BrowserUiCommand::MediaRetryFailures` -> `self.flow_browser.retry_failed_media_imports()`
   - `BrowserUiCommand::MediaOpenFolder` -> `self.flow_browser.open_media_import_folder()`
   - `BrowserUiCommand::MediaReleasePending` -> `self.flow_browser.release_pending_import()`
   - `BrowserUiCommand::MediaRetryDownloads` -> `self.flow_browser.retry_downloads()`
3. **Remplacer les `let _ =` silencieux** sur ces branches par une capture d'erreur qui alimente `flow_browser.record_user_error(...)` (visible dans `snapshot.flow.lastError` / `footerErrors`), afin qu'aucun clic utilisateur ne disparaisse jamais en silence.
4. S'assurer que l'import terminé notifie bien le Studio (`PushEvent` / rafraîchissement catalogue média si un hub événement est relié) pour que les médias importés apparaissent immédiatement dans **Visuels**.

---

## 3. Étape 3 — Remplacer la Modale Coquille `Médias N` (UI v2 Minimal & Ciblé)

Sans anticiper la refonte visuelle du Lot B2 (garder la géométrie actuelle intacte en B1) :
1. Dans `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` :
   - Mettre à jour `openMediaOrProject()` :
     - Si un projet cible ou actif existe : ouvrir directement `app.openStudioView('script_visuals')` (au lieu d'ouvrir `browser.mediaGalleryModal` qui n'affiche que 2 IDs et cache toute la page web).
     - Sinon : garder `app.openProjectsSidebar()`.
   - Sur le bouton `Capturer des médias`, afficher une infobulle claire si `!browser.snapshot?.flow.controlled` indiquant que la première activation rouvre rapidement les onglets en mode capture.
   - Vérifier si `browser.mediaGalleryModal` et `media-modal` ont d'autres usages réels (`rg "mediaGalleryModal"`). S'il s'agit uniquement de la coquille vide, retirer ce code mort (et nettoyer `overlayOccluding` + `App.svelte` si référencé) en respectant la règle **zéro code mort**.
2. Vérifier `browser.snapshot?.flow.importReport` et `pendingImport` : conserver le bouton `Ouvrir dans Visuels` et `Dossier`, et exposer le bouton `Réessayer les échecs` si le rapport d'import comporte des échecs.

---

## 4. Étape 4 — Tests Unitaires Hors-Ligne Obligatoires

Ajouter des tests unitaires déterministes (dans `capture_actions.rs` / `controller.rs` / `media_helpers.rs`, 0 dépendance réseau ou CEF live) vérifiant :
1. `toggle_media_picker_for_user` sur `controlled == false` bascule `controlled = true`, arme `resume_picker_after_mode_switch = true` et renseigne un statut explicite.
2. `toggle_media_picker_for_user` échoue proprement (message FR, non avalé) si `import_busy()` est vrai.
3. `MediaImport`, `MediaReverify`, `MediaRetryFailures`, `MediaOpenFolder`, `MediaReleasePending` sont tous routés sans wildcard `_ => {}` et remontent une erreur utilisateur exploitable lorsqu'aucun contrôleur/projet n'est prêt.
4. La revérification dans `controller.rs` gère correctement une sélection valide et une sélection périmée.
5. Mettre à jour `src/ui_bridge/parity_contract_tests.rs` si un nouveau module requis est référencé.

---

## 5. Portes de Validation Séquentielles Obligatoires (Toutes code 0)

*(Fermer `track-content-desktop.exe` avant de lancer Cargo afin d'éviter `os error 5` sur l'exécutable debug.)*
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 error, 0 warning**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **`dist/` synchronisé**
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` → **0 warning, 0 `#[allow(dead_code)]`**
4. Tests ciblés : `sites::flow_browser`, `sites::media_helpers`, `ui_bridge::parity_contract_tests`, `no_unprotected_commands` → **100 % PASS**
5. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2` → **PASS (`FAIL: 0, WARN: 0`)**
6. **Test terrain réel dans la fenêtre ouverte :**
   - Cliquer sur `Capturer des médias` (observer le message clair + la réouverture rapide des onglets + l'activation du picker), sélectionner au moins 1 média, cliquer sur `Importer (N)`, vérifier que le média arrive dans le projet et que `Médias N` ouvre **Visuels**.
7. Rédiger `native/track-content-desktop/docs/browser-ux-evolution/LOT-B1-REPORT.md` avec :
   - Fichiers créés/modifiés + tailles exactes en octets (preuve 0 fichier Rust > 200 Ko, 0 UI v2 > 45 Ko).
   - Résultats exacts des portes 1–5 et observation du test terrain réel (porte 6).
   - Liste de ce qui a été vérifié et de ce qui reste éventuellement non observé.
