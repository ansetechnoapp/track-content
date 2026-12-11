# LOT-P4-SPEC — Hotfix Performance à Chaud (Spin-Loop CEF IPC 89,8 % CPU, Throttle Snapshots `main` & Plafond Automatique `desktop_agent_events`)

- **Date :** 2026-12-11
- **Plan directeur :** `native/track-content-desktop/docs/performance-evolution/MASTER-PLAN.md`
- **Origine (mesures réelles en direct sur PID `22768`, 2026-12-11 10:10–10:30) :**
  1. **Bug critique Winsock2 (`flow-cef-transport` à 89,8 % d'un cœur en continu) :** `src/sites/flow_browser/embed.rs:615` configure `listener.set_nonblocking(true)`, mais `communicate()` (l. 1338) ne remet jamais la socket acceptée en mode bloquant (`candidate.set_nonblocking(false)`). Sous Windows, la socket acceptée hérite du mode non-bloquant, rendant `set_read_timeout(Some(30ms))` inopérant : `socket.read()` retourne `Err(WouldBlock)` en ~1 µs et boucle à vide à ~90–100 % CPU tant qu'une surface CEF (Navigateur ou HyperFrames) est active.
  2. **Surcharge du thread `main` (31,1 % d'un cœur quand CEF est actif) :** `src/ui_v2/mod.rs:314-327` reconstruit `sites_workspace.browser_snapshot()` et `hyperframes_workspace.snapshot()` en `serde_json::Value` **60 fois par seconde** (et même hors écran Navigateur si `viewport_request.mode == "dock"` reste armé).
  3. **Prévention de la régression SQLite 1 Go (`src/agent_runtime/store.rs:348`) :** `desktop_agent_events` représentait **97,9 %** de la base de 1,07 Go (96 201 lignes) avant compactage (`7,97 Mo` aujourd'hui). Sans plafond automatique à l'insertion, `state.changed` fera regrossir la base de centaines de Mo.
  4. **Parsing locale FR dans `Capture-PerfBaseline.ps1` :** les champs `qualityGate.*` retournent `null` car `maintenance-gate-report.md` affiche les secondes avec une virgule (`495,6s`, `3,8s`) alors que le regex ne matchait que `[0-9.]+`.
- **Rapport obligatoire à produire :** `native/track-content-desktop/docs/performance-evolution/LOT-P4-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/build.rs`
- `native/track-content-desktop/src/storage.rs` et `src/storage/*`
- Tout dossier `native/track-content-desktop/resources/ui-v2/`
- `native/track-content-desktop/src/ui_v2/cef_compositor.rs`
- `scripts/bridge-watch.ps1`

### Fichiers à modifier (4 fichiers chirurgicaux uniquement)
1. `native/track-content-desktop/src/sites/flow_browser/embed.rs` *(fix Winsock2 `set_nonblocking(false)` + garde-fou `WouldBlock` + 1 test unitaire)*
2. `native/track-content-desktop/src/ui_v2/mod.rs` *(throttle 250 ms sur `browser_snapshot` et `hyperframes_workspace.snapshot` + rafraîchissement immédiat sur changement/commande + 1 test unitaire ; taille finale **< 26 500 octets**)*
3. `native/track-content-desktop/src/agent_runtime/store.rs` *(plafond automatique borné de `desktop_agent_events` toutes les 100 insertions + 1 test unitaire ; taille finale **< 27 000 octets**)*
4. `native/track-content-desktop/packaging/Capture-PerfBaseline.ps1` *(**ASCII pur 0 octet > 127** — support `[0-9.,]+` + conversion virgule → point pour `qualityGate`, et priorité au binaire `release` s'il est plus récent que `debug` pour `cliInspect`)*

### Garde-fous non négociables
- **Zéro `#[allow(dead_code)]`** ajouté.
- **Zéro régression** sur la pagination des événements agent (`agent_runtime::tests::event_cursor_is_lossless_across_pages_and_other_window_events`, `dialogue_survives_session_close_with_original_author_and_project`) ni sur le handshake CEF (`close_before_authenticated_hello_waits_for_handshake`).
- **0 fichier `.rs` > 204 800 octets (200 Ko)**.

---

## 1. Étape 1 — Éradication du Spin-Loop `flow-cef-transport` (`src/sites/flow_browser/embed.rs`)

### 1.1 Helper `configure_ipc_socket`
Extraire une fonction privée testable juste au-dessus de `communicate(...)` :
```rust
fn configure_ipc_socket(
    socket: &TcpStream,
    read_timeout: Duration,
    write_timeout: Duration,
) -> Result<(), String> {
    // Under Windows (Winsock2), sockets accepted from a non-blocking TcpListener
    // inherit non-blocking mode, causing set_read_timeout() to be ignored and
    // socket.read() to return WouldBlock immediately in a 100% CPU spin-loop.
    socket
        .set_nonblocking(false)
        .map_err(|error| error.to_string())?;
    socket
        .set_read_timeout(Some(read_timeout))
        .map_err(|error| error.to_string())?;
    socket
        .set_write_timeout(Some(write_timeout))
        .map_err(|error| error.to_string())?;
    Ok(())
}
```

### 1.2 Branchement dans `communicate(...)`
1. Juste après `Ok((mut candidate, _)) => {` (l. 1338), remplacer les deux appels `set_read_timeout` / `set_write_timeout` par :
   ```rust
   configure_ipc_socket(&candidate, Duration::from_secs(2), Duration::from_secs(2))?;
   ```
   *(Cela corrige aussi une course silencieuse où le `Hello` pouvait échouer par `WouldBlock` avant d'arriver pendant le handshake.)*
2. Après la sortie de la boucle `accept` (l. 1406), appeler :
   ```rust
   configure_ipc_socket(&socket, Duration::from_millis(30), Duration::from_secs(2))?;
   ```
3. Dans la boucle de lecture principale (l. 1451–1456), séparer `TimedOut` et `WouldBlock` comme garde-fou défensif :
   ```rust
   Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
   Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
       std::thread::sleep(Duration::from_millis(5));
   }
   ```
   *(En mode bloquant, `TimedOut` a déjà dormi 30 ms dans le noyau OS ; le `sleep(5ms)` sur `WouldBlock` garantit qu'un comportement plateforme inattendu ne pourra plus jamais saturer un cœur.)*

### 1.3 Test unitaire obligatoire (`src/sites/flow_browser/embed.rs::tests`)
- **`accepted_ipc_socket_is_blocking_and_respects_read_timeout`** :
  1. Crée un `TcpListener::bind(("127.0.0.1", 0))` avec `listener.set_nonblocking(true)`.
  2. Connecte un client `TcpStream` qui n'écrit rien.
  3. Accepte `candidate` côté serveur, appelle `configure_ipc_socket(&candidate, Duration::from_millis(45), Duration::from_secs(2))?`.
  4. Mesure `Instant::now()` puis appelle `candidate.read(&mut buf)`.
  5. Vérifie que `read` échoue avec `TimedOut` ou `WouldBlock` **ET** que `elapsed >= Duration::from_millis(25)` (prouvant que la socket a réellement dormi dans le noyau au lieu de tourner en spin-loop).

---

## 2. Étape 2 — Throttle des Snapshots JSON sur le Thread `main` (`src/ui_v2/mod.rs`)

### 2.1 Helper pur testable
Ajouter dans `src/ui_v2/mod.rs` :
```rust
const HOST_SNAPSHOT_SYNC_INTERVAL: Duration = Duration::from_millis(250);

pub(crate) fn should_refresh_host_snapshot(
    last_refresh: Option<Instant>,
    force: bool,
    now: Instant,
    interval: Duration,
) -> bool {
    force || last_refresh.is_none_or(|previous| now.saturating_duration_since(previous) >= interval)
}
```

### 2.2 Application dans `UiV2HostApp`
1. Ajouter 2 champs sur `UiV2HostApp` (initialisés à `None` dans `new()`) :
   - `last_browser_snapshot_at: Option<Instant>`
   - `last_hyperframes_snapshot_at: Option<Instant>`
2. Capturer dans `tick(...)` :
   - `let screen_changed = active_screen != self.last_active_screen;`
   - `let project_changed = active_project_id != self.last_active_project_id;`
   - `let had_hyperframes_commands = !commands.is_empty();`
   - `let had_browser_commands = !browser_commands.is_empty();` *(en collectant `let browser_commands = self.bridge.drain_browser_commands();` avant la boucle `for command in browser_commands`)*
   - `let now = Instant::now();`
3. Remplacer le bloc inconditionnel des snapshots (l. 314–327) :
   - **Browser snapshot :** ne recalculer `self.sites_workspace.browser_snapshot()` que lorsque `(viewport_visible || active_screen == "browser" || had_browser_commands)` **ET** `should_refresh_host_snapshot(self.last_browser_snapshot_at, screen_changed || project_changed || had_browser_commands, now, HOST_SNAPSHOT_SYNC_INTERVAL)`. Mettre à jour `self.last_browser_snapshot_at = Some(now)`.
   - **HyperFrames snapshot :** ne recalculer `self.hyperframes_workspace.snapshot()` que lorsque `should_refresh_host_snapshot(self.last_hyperframes_snapshot_at, screen_changed || project_changed || had_hyperframes_commands, now, HOST_SNAPSHOT_SYNC_INTERVAL)`. Mettre à jour `self.last_hyperframes_snapshot_at = Some(now)`.
   - Conserver la garde `if state.snapshot != hyperframes_snapshot { state.snapshot = hyperframes_snapshot; }`.
   - *Vérification fonctionnelle :* lors d'un clic sur HyperFrames Studio ou le Navigateur, `screen_changed == true` force le rafraîchissement dès la toute première frame (zéro flash "EN ATTENTE"), tandis qu'en régime permanent à 60 Hz, la sérialisation JSON passe de **60×/s à 4×/s** (-93 % de travail JSON sur `main`).
4. **Test unitaire obligatoire dans `src/ui_v2/mod.rs::tests` :**
   - **`host_snapshot_refresh_throttles_periodic_ticks_but_allows_forced_updates`** : vérifie `true` sur `None`, `false` après 16 ms sans `force`, `true` après 16 ms avec `force == true`, et `true` après 250 ms sans `force`.

---

## 3. Étape 3 — Plafond Automatique de `desktop_agent_events` (`src/agent_runtime/store.rs`)

### 3.1 Règle de rétention en ligne (O(1) amorti, zéro perte de dialogue)
Dans `src/agent_runtime/store.rs` :
1. Définir les constantes de rétention :
   ```rust
   const MAX_RETAINED_NON_MESSAGE_EVENTS: i64 = 2_000;
   const MAX_RETAINED_MESSAGE_EVENTS: i64 = 500;
   const EVENT_PRUNE_STRIDE: i64 = 100;
   ```
2. Ajouter une fonction `fn prune_old_events(connection: &rusqlite::Connection, max_non_messages: i64, max_messages: i64) -> Result<(), String>` qui exécute :
   - Purge des événements non-messages au-delà des `max_non_messages` plus récents :
     ```sql
     DELETE FROM desktop_agent_events
     WHERE kind NOT IN ('user.message', 'agent.message')
       AND event_id <= COALESCE(
         (SELECT event_id FROM desktop_agent_events
          WHERE kind NOT IN ('user.message', 'agent.message')
          ORDER BY event_id DESC LIMIT 1 OFFSET ?1),
         -1
       )
     ```
     *(Avec `OFFSET = max_non_messages`, les `max_non_messages` plus récentes lignes restent intactes et l'index `PRIMARY KEY (event_id)` rend la requête quasi instantanée en < 1 ms !)*
   - Même requête bornée pour les messages dialogue (`kind IN ('user.message', 'agent.message')`) avec `OFFSET = max_messages` (`500`).
3. Dans `Store::insert_event(...)` (l. 341) :
   - Après l'insertion, récupérer `let row_id = connection.last_insert_rowid();`.
   - Si `row_id > 0 && row_id % EVENT_PRUNE_STRIDE == 0`, appeler `let _ = Self::prune_old_events(connection, MAX_RETAINED_NON_MESSAGE_EVENTS, MAX_RETAINED_MESSAGE_EVENTS);` (ne jamais faire échouer une écriture d'événement si le nettoyage rencontre un verrou transitoire).
4. **Test unitaire obligatoire dans `src/agent_runtime/store.rs` (ou `src/agent_runtime/tests.rs`) :**
   - **`prune_old_events_caps_non_messages_while_preserving_recent_dialogue_messages`** : insère 20 événements `state.changed` et 5 `agent.message`, appelle `prune_old_events(&conn, 10, 5)`, vérifie qu'il reste exactement **10** `state.changed` (les 10 plus récents) et que les **5** `agent.message` sont tous préservés (et vérifie que `insert_event` déclenche bien la purge sur multiple de `EVENT_PRUNE_STRIDE` sans casser les curseurs récents).

---

## 4. Étape 4 — Polish `Capture-PerfBaseline.ps1` (ASCII pur strict)

Dans `native/track-content-desktop/packaging/Capture-PerfBaseline.ps1` :
1. Mettre à jour les 4 regex `qualityGate` pour accepter à la fois `.` et `,` (`([0-9]+(?:[.,][0-9]+)?)`), puis convertir la valeur avec `[double]::Parse($raw.Replace(',', '.'), [Globalization.CultureInfo]::InvariantCulture)` afin que `qualityGate.{durationSec,cargoClippySec,cargoTestSec,uiBuildSec}` ne soient plus `null` sur Windows FR.
2. Pour le choix du binaire `cliInspect`, utiliser `releaseExe` s'il existe et est plus récent que `debugExe`, sinon `debugExe` (et augmenter le timeout `WaitForExit` de `3000` à `5000` ms si le budget total de 15 s le permet).
3. Vérifier **0 octet non-ASCII** et **0 erreur AST PowerShell**.

---

## 5. Portes de validation obligatoires (séquentielles — TOUTES à code retour 0)

Exécuter dans cet ordre exact et consigner les sorties exactes dans `native/track-content-desktop/docs/performance-evolution/LOT-P4-REPORT.md` :

1. **Contrôle fichiers protégés, tailles & ASCII/AST PowerShell :**
   - `Cargo.toml`, `Cargo.lock`, `build.rs`, `src/storage*`, `resources/ui-v2/*`, `src/ui_v2/cef_compositor.rs`, `scripts/bridge-watch.ps1` **intacts** sur la passe P4.
   - `src/ui_v2/mod.rs` **< 26 500 o**, `src/agent_runtime/store.rs` **< 27 000 o**, **0 fichier `.rs` > 204 800 o**, **0 `#[allow(dead_code)]` ajouté**.
   - `Capture-PerfBaseline.ps1` : **0 octet non-ASCII**, **0 erreur AST**.
2. **Clippy strict :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
   ```
3. **Tests ciblés + Porte Qualité Unifiée 6/6 :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop flow_browser::embed --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_v2 --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_runtime --jobs 2 -- --test-threads=1
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -Samples 3 -IntervalSeconds 2
   ```
   *(Vérifier que `04_reports/perf-baseline.json` remplit désormais correctement les 4 champs numériques non-null dans `qualityGate` !)*
4. **Compilation binaire à jour (`debug`) :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2
   ```
   *(Afin que l'utilisateur puisse immédiatement relancer l'application et vérifier la chute de `flow-cef-transport` de 89,8 % à < 1 % CPU.)*
