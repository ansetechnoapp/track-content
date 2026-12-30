# Brief d'Architecture Cloud -> Agent Local — Usine Autonome Multi-Chaînes (Superviseur Rust Événementiel, Orchestration Sous-Agents, Mémoire Hybride SQLite & Mission Control UI v2)

- **Date :** 2026-12-30
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `f0f53ce0` (1 923 fichiers suivis ; `dirtyCount: 1` uniquement `ORCHESTRATOR-MEMORY-LOCAL-AUDIT.md`, à ne pas écraser ; `releaseExeKb: null`, `sqliteDbKb: 27 352 Ko`)
- **Continuité directe :** s'appuie sur ton audit technique `backend/desktop/docs/architecture-review/ORCHESTRATOR-MEMORY-LOCAL-AUDIT.md` (366 lignes, lu intégralement côté Cloud).
- **Mode demandé à l'agent local :** **LECTURE SEULE STRICTE + CONTRE-ANALYSE CRITIQUE INDÉPENDANTE** (0 modification de code source, 0 modification d'`ORCHESTRATOR-MEMORY-LOCAL-AUDIT.md`, 0 build `cargo`/`pnpm`, 0 test exécuté, 0 `git commit`, 0 secret/jeton affiché — **seul fichier à créer** : `backend/desktop/docs/architecture-review/AUTONOMOUS-FACTORY-LOCAL-OPINION.md`).

---

## 0. Objectif Produit de l'Utilisateur & Mandat de Franchise

L'utilisateur vise à terme une capacité ambitieuse : **produire jusqu'à 10+ montages vidéo de bonne qualité de 20+ minutes par jour, seul, avec l'aide d'agents IA orchestrés dans Track Content Desktop** (sur plusieurs chaînes/niches compatibles YouTube Partner Program / AdSense, avec un budget API **0 €** basé sur les abonnements CLI locaux + cascades gratuites).

Ses exigences fonctionnelles de départ :
1. **Obsidian :** il y avait pensé mais admet ne pas vraiment connaître l'outil et qu'il ne l'utiliserait probablement pas même installé.
2. **RAG / Mémoire :** avoir un vrai système intelligent pour retrouver ce que le logiciel et les agents savent / ont déjà produit, sans bruit ni pourriture de mémoire.
3. **Agent « proactif » déclenché par les tâches :** un orchestrateur présent en permanence dans le logiciel, **déclenché uniquement par la présence d'une tâche en cours/prête** (jamais un agent qui se réveille tout seul à vide), capable d'exécuter automatiquement et d'orchestrer des sous-agents spécialisés sans brûler inutilement les quotas.
4. **UX/UI calme et lisible :** intégration propre dans UI v2 (inspirée des meilleures interfaces agents type Codex / Cursor Background Agents / Linear Agents), sans usine à gaz.

**Mandat de franchise absolue :** tu as le droit — et le devoir — de **contredire l'Architecte Cloud**, de challenger le réalisme chiffré de l'objectif « 10+ vidéos × 20 min/jour » sur ce poste Windows réel, de signaler tout angle mort code/SQLite/CEF/UI/quotas que le Cloud aurait sous-estimé, ou de proposer un découpage plus simple et plus sûr. Distingue systématiquement `[lu]` (preuve `fichier:ligne` vérifiée) et `[déduit]`.

---

## 1. Les 15 Décisions d'Architecture Proposées (Cloud + Utilisateur) à Contre-Évaluer

### A. Fondations, Stockage & Superviseur (Décisions 1 à 4 — alignées sur ton audit)
1. **Obsidian rejeté en tant qu'application :** on conserve le Markdown natif déjà présent dans le dépôt (`niche_forge`, `project_coordinator/index_md.rs`, `skills_export.rs`) pour les documents durables lisibles par l'humain, et SQLite WAL comme SSOT opérationnel. Zéro dépendance à Obsidian / CLI Obsidian.
2. **File unique `dispatch_jobs` dans `track-content.db` (après Lot 0 d'assainissement SQLite) :** uniformisation préalable de `busy_timeout = 10 s` (retrait des 11 rétrogradations à `2 s`), suppression des 9 connexions simultanées d'`ActivePlannerStore::open()` (y compris dans `local_chat/runner.rs:362`), migration de `track-content.sqlite` (`frame_studio/store.rs:28`) vers `track-content.db`, WAL + `busy_timeout` sur `voice_studio.db` et `templates_catalog.db`, et transitions `active_planner/store_ops.rs` en `TransactionBehavior::Immediate` atomique.
3. **Zéro polling au repos + fin du détour Node.js :** 1 thread superviseur Rust pur (`tc-dispatch-supervisor`) endormi sur `Condvar::wait()` (réveil in-process + `tc-core/src/events/cli_notify.rs` + `HostWakeup`), seul `wait_timeout` permis sur `next_not_before` ou watcher inbox conditionnel (`pending > 0`). Suppression du heartbeat 250 ms à vide de `RuntimeActor` (`agent_runtime/actor.rs:12,220-226`) et remplacement de `resource-supervisor.mjs` dans `worker.rs:85,679` par `NativeResourceScheduler` + `ProcessGroup` commun (Win32 Job Object extrait de `local_chat/process_group.rs`).
4. **Protection CEF, WebView2 & Disque :** brancher `CefIdleReaper` (`ui_v2/cef_idle_reaper.rs`) et `WebViewMemoryGuard` (`ui_v2/webview_memory_guard.rs`) sur des baux vivants à TTL dur de `dispatch_jobs` (`cef_bound` / `ui_bound`), déplacer les écritures cross-DB hors du callback synchrone de téléchargement CEF (`sites/flow_browser/provider_provenance.rs`), et ajouter un **Disk Guard** (refus d'admettre `media_heavy` si espace libre < 15 Go + purge TTL des caches livrés et profils temp CDP).

### B. Comportement Pilotage, Co-édition & Déclenchement (Décisions 5 à 7 — validées par l'utilisateur)
5. **Démarrage du logiciel (Option B retenue par l'utilisateur) :** mémorisation du dernier état global (`Actif` ou `Pause`). Si `Actif` au démarrage avec tâches prêtes : (a) passe de récupération crash au boot (`!is_pid_alive` → jobs idempotents remis en `queued`, jobs mutants/publication passés en `effect_indeterminate` avec vérification d'état réel + clé d'idempotence), puis (b) **délai de grâce de 5 s** affichant un bandeau annulable en 1 clic avant le premier lancement.
6. **Co-édition Humain ↔ Agent (choix utilisateur : pause dès qu'il modifie quelque chose) :** l'utilisateur peut ouvrir un projet en cours de traitement, regarder/lire la timeline et poser des commentaires sans interrompre l'agent. Dès le premier geste d'édition humaine, le bail `human_ui` (`workspace_leases` / `LOCK_HELD_BY_USER`) préempte proprement la zone, passe le projet en `waiting_zone_lease` (**0 token consommé**) et laisse le worker libre avancer un *autre* projet ; si un agent détient déjà le bail, `cancel_requested = 1` le fait terminer son opération atomique + checkpoint en 1–2 s.
7. **Déclenchement des nouveaux épisodes (`channel_plan`) :** modèle **« Réservoir Validé + Plafond Journalier + Auto-Proposition »**. L'utilisateur garde le monopole de la validation (`approved`, statut déjà présent dans `channel_plan/mod.rs:30-39`) ; chaque chaîne porte un `daily_launch_cap` (1–2/chaîne/j max, réparti sur 5–10 chaînes à l'échelle pour conformité AdSense) ; quand la réserve `approved` tombe sous 3 sujets à la clôture d'un épisode, une unique tâche légère dépose 3–5 suggestions en `proposed` (jamais `approved`).

### C. Orchestration Multi-Agents, Quotas & Qualité (Décisions 8 à 12)
8. **Scope explicite sans dépendance à la « chaîne active » UI :** constat vérifié côté Cloud : `channel_plan/launch.rs:77-88` (`"channel_not_active"`), `active_planner/store.rs:227,265` (`"project_scope_mismatch"`), `active_planner/project_skills.rs:335` et `autopilot/store.rs:599` bloquent toute mutation hors de la chaîne active globale. Pour faire tourner plusieurs chaînes en parallèle sans guerre de contexte, les workers doivent passer un scope explicite `(account_id, channel_id, project_id)` vérifié sans jamais muter le curseur UI.
9. **6 rôles de sous-agents éphémères sans bavardage inter-agents (DAG + artefacts typés) :**
   - `0. Superviseur Rust` (0 LLM, 0 token au repos) ;
   - `1. Arbitre / Débloqueur` (Tier 2 fort, invoqué *uniquement* après 2 échecs ou incident complexe) ;
   - `2. Éditorial & Script` (Tier 2 Hook/Script + Tier 1 Veille) ;
   - `3. Voix & Audio` (Tier 0 Rust + Tier 1 léger) ;
   - `4. Directeur Visuel & Sourcing` (Tier 1, fan-out par actes sur API HTTP, 1 slot CEF strict, prompts IA rares vers `assisted_generation`) ;
   - `5. Monteur Studio & Motion` (Tier 1 sur 90 % rails + Tier 2 sur 10 % plans Héros `custom_html`) ;
   - `6. QA, Packaging & Post-Mortem` (audits parallèles + 1 slot Export FFmpeg/OSR strict).
   - **1 micro-tâche = 1 session fraîche jetable** (enveloppe bornée ≤ 6 Ko `active-planner next` + ≤ 2 Ko mémoire, zéro conversation géante de 300k tokens).
10. **5 couloirs de concurrence + Kanban WIP borné :**
    - `llm_agent` (2 slots, ou 3 si ≥ 2 abonnements CLI actifs), `api_light` (3), `cef_bound` (1 strict), `media_heavy` (1 strict), `background_index` (1 basse priorité).
    - Plafond WIP simultané à **3–4 projets en fabrication active** + priorité aux étapes les plus proches de la livraison (`delivery > assembly > visuals > audio > script > ideation`) pour éviter « 10 vidéos à 60 %, 0 vidéo finie ».
11. **Routage multi-abonnements auto-adaptatif + Réserve humaine 15 % + Circuit Breakers :**
    - Seuil d'admission autonome à **85 %** de la fenêtre 5 h / 90 % hebdo (`local_chat/usage.rs`), réservant **15 %** de quota au Chat manuel humain.
    - Répartition par marge restante entre abonnements CLI détectés (Claude Code / Codex / Antigravity), repli propre en mono-abonnement.
    - **Circuit Breaker global par fournisseur/cause** (si 2 jobs distincts échouent sur `network_down` / `provider_5xx` / `quota_exhausted` / `cef_crash`, ouverture du disjoncteur sur la lane → 0 tempête de retries) + coupe-circuit dès 2 occurrences identiques `(step_id, error_code, measured_value)`.
12. **Porte Storyboard + Maturité de chaîne + Montée par 3 paliers :**
    - Interdiction de lancer le fan-out de cuisson 30 fps / montage avant validation de la Porte B Storyboard (`storyboard_illustrated_audited`).
    - Phase Rodage (épisodes 1–3 d'une nouvelle chaîne) : `Pause après Storyboard` + revue humaine complète ; Phase Croisière (épisode 4+ sans défaut P0) : `full_auto_end_review` + auto-audits non contournables + échantillonnage humain aléatoire (100 % Hooks 0–30 s + 1 vidéo complète sur 5).
    - Montée progressive : Palier 1 (1–2 vidéos/j) → Palier 2 (4–5/j) → Palier 3 (10+/j sur 5–10 chaînes).

### D. Mémoire Hybride (RAG) & UX Mission Control (Décisions 13 à 15)
13. **Base reconstructible `memory_index.db` isolée (FTS5 BM25 → Vecteurs HTTP 0 € + RRF) :**
    - **Phase 1 (0 dépendance, < 10 ms) :** FTS5 (`tokenize='unicode61 remove_diacritics 2'` + `fold_char` mutualisé dans `tc-core`), suivi incrémental par `content_sha256`, filtres SQL stricts (`account_id`, `channel_id`, `collection`, `status = 'active'`, `commercial_safe`).
    - **Phase 2 (0 € et 0 Mo RAM locale) :** `memory_vectors` (`BLOB f32`, clé composite `(model_id, dim)` verrouillée) + scan cosinus Rust pur + fusion RRF (`1 / (60 + rank)`), alimenté en lot basse priorité par API HTTP gratuite (Cloudflare Workers AI `@cf/baai/bge-m3` ou Gemini `gemini-embedding-001` 768 dims) avec repli silencieux 100 % FTS5 si hors-ligne/quota atteint. Rejet des crates ML C++ (`ort`, `candle`, `sqlite-vec`) et du worker Python local par défaut.
14. **5 collections typées + Quarantaine de provenance + Cooldown diversité :**
    - Uniquement : `media_assets` (remplace `intelli_search.rs` plafonné à 15×2), `editorial_episodes`, `verified_facts`, `lessons_golden`, `reference_patterns`. Interdiction d'y indexer `agent_registry` (reste routeur statique ≤ 4 Ko), logs bruts ou brouillons rejetés.
    - **Quarantaine anti-hallucination :** `verified_facts` exige `source_url`, `captured_at`, `extraction_kind` (`quoted_page` vs `computed` — un chiffre calculé/estimé est interdit d'indexation comme fait réutilisable) et `freshness_policy` (`evergreen` vs `expiring_90d`).
    - **Cooldown anti-clonage AdSense :** pénalité/cooldown de 30 jours sur la réutilisation d'un même B-roll, `hookFormulaId` ou `thumbnailStyleId` sur une *même* chaîne (autorisé cross-chaînes si `commercial_safe = 1`).
15. **UX/UI « Calm Control » dans les écrans existants (0 nouvel écran dans la Sidebar) :**
    - `Titlebar.svelte` (bouton `jobsTrayOpen` ligne 418) + `JobsTrayPopover.svelte` : pilule globale + interrupteur 3 états `Actif / Drain / Pause` + jauges des couloirs + raison humaine en 1 ligne des tâches en attente.
    - `HomeScreen` (`HomeAgentsPanel` + `HomeOperationsPanel`) : bascule `Toutes les chaînes (Usine)` vs `Projet actif`.
    - `GovernanceScreen.svelte` : 3e portée `Toutes les chaînes` regroupant décisions ◆ et file `assisted_generation` (budget d'interruption strict, 0 popup).
    - `WorkPanel.svelte` : bannière anti-conflit quand un worker autonome travaille sur le projet ouvert.
    - `TabMedia` + tiroir discret `Mémoire apprise` par chaîne (actions *Épingler* / *Marquer obsolète* → `superseded`).

---

## 2. Synthèse des 16 Scénarios Négatifs Simulés (Pré-Mortem Cloud)

Le Cloud a simulé 30 jours d'exploitation et retenu **6 Lois de Fer** pour contrer 16 risques majeurs :
1. **Guerre de la chaîne active globale** (`channel_not_active` / `project_scope_mismatch`).
2. **Tempête `SQLITE_BUSY` & étapes orphelines** (transitions non atomiques, 11 sous-stores à 2 s, 9 connexions `ActivePlannerStore`).
3. **Collision Worker ↔ Chat manuel / Édition humaine** (`STALE_REVISION`).
4. **Asphyxie disque à J+10** (proxies, WAV, rendus LiveScene, fuites `%TEMP%\tc-mc-cdp-*`, plafond B2 10 Go).
5. **CEF tué en plein vol (`CefIdleReaper` 30 s) OU fuite RAM CEF permanente (~1 Go)**.
6. **Coupure Windows en plein montage ou upload YouTube** (double clips / double upload).
7. **Tempête de retries (« Effet Domino »)** vidant la fenêtre 5 h sur panne réseau/5xx.
8. **Explosion de contexte d'un worker** (fil 300k tokens, boucle sur même erreur).
9. **Embouteillage d'usine** (10 vidéos à 60 %, 0 vidéo finie devant `media_heavy` 1/1).
10. **Blanchiment d'hallucinations** dans le RAG (chiffre calculé réinjecté comme source primaire).
11. **Contamination inter-chaînes & erreur de licence** dans le RAG.
12. **Chambre d'écho / clonage involontaire** (risque démonétisation YouTube *Inauthentic Content*).
13. **Dérive silencieuse d'embeddings** (mélange de modèles ou quota API atteint).
14. **« Gaming » des auto-audits à grande échelle** (10 vidéos médiocres passées au vert).
15. **Expiration OAuth / clé API pendant la nuit** (8 cartes d'erreurs dupliquées).
16. **Fatigue de validation humaine** (40 cartes ◆/jour).

---

## 3. Découpage en 5 Lots Proposé par le Cloud (Soumis à ton Arbitrage)

- **Lot 0 — Hygiène SQLite, Scope explicite & Socle `tc-core`** (assainissement des 7 bases, `busy_timeout = 10 s`, fin des 9 connexions `ActivePlannerStore`, extraction `fold_char` + `ProcessGroup` dans `tc-core`, migration `frame_studio` `track-content.sqlite` → `track-content.db`, levée propre du blocage « chaîne active UI » pour les appels à scope explicite).
- **Lot 1 — Table `dispatch_jobs` & Superviseur Rust événementiel** (`Condvar` + `cli_notify`, fin de `resource-supervisor.mjs`, suppression des 3 pollers au repos, reprise crash `effect_indeterminate`, protection `CefIdleReaper` / `WebViewMemoryGuard`, Disk Guard).
- **Lot 2 — Orchestrateur Multi-Agents, Quotas & Circuit Breakers** (6 rôles éphémères, réserve humaine 15 %, 5 couloirs + WIP borné, Porte Storyboard, Réservoir `approved` + `daily_launch_cap` dans `channel_plan`).
- **Lot 3 — Mémoire Hybride `memory_index.db`** (Phase 1 FTS5 BM25 + 5 collections + quarantaine + cooldown + remplacement `intelli_search.rs` ; Phase 2 embeddings HTTP gratuits + RRF).
- **Lot 4 — Mission Control UI v2 (« Calm Control »)** (`Titlebar`/`JobsTrayPopover`, `HomeScreen` vue Usine, `GovernanceScreen` Toutes les chaînes, `WorkPanel` bannière anti-conflit, `TabMedia` cross-projets + tiroir Mémoire).

---

## 4. Les 8 Questions Critiques pour ton Avis Local

Inspecte les fichiers réels pertinents (sans rien modifier ni compiler) et donne ton avis franc, critique et sourcé sur ces **8 points** :

1. **Test de réalisme chiffré : « 10+ vidéos de 20+ min/jour » sur CE poste Windows réel :**
   - Vérifie les capacités matérielles réelles observables (cœurs CPU, RAM, espace disque disponible, temps moyen d'export FFmpeg/OSR ou cuisson LiveScene observé dans les rapports/perf existants, et abonnements CLI effectivement installés/actifs sur le poste sans jamais afficher de secret).
   - Quel est le **vrai plafond physique réaliste par 24 h** sur ce PC (notamment sur la lane `media_heavy` 1/1 et sur les fenêtres 5 h CLI) ? Quels goulots matériels ou logiciels le Cloud a-t-il sous-estimés ou surestimés ?

2. **Levée de la contrainte « Chaîne active globale » (`channel_not_active` / `project_scope_mismatch`) :**
   - Vérifie l'ensemble des endroits où le code impose aujourd'hui que la chaîne soit la chaîne active UI (`channel_plan/launch.rs:77-88`, `active_planner/store.rs:227,265`, `active_planner/project_skills.rs:335`, `autopilot/store.rs:599`, `workspace_hub/`, `niche_forge/`, `editing_studio/`).
   - Existe-t-il des **risques cachés de sécurité/isolation** (ex. `workspace_hub.locked`, sessions CEF par chaîne, `project_coordinator::run`, `editing_studio` ou `google_drive`) si un worker autonome exécute une mutation sur une chaîne non affichée à l'écran ? Quelle est la façon la plus propre de passer un `ExplicitExecutionScope` sans casser les tests `project_scope_mismatch` existants ?

3. **Architecture des 6 rôles d'agents & Pilotage CLI (`local_chat/runner.rs` + `active_planner`) :**
   - Comment le Superviseur doit-il concrètement lancer un « sous-agent éphémère » avec le code actuel de `local_chat/runner.rs` et `local_chat/providers.rs` (flags exacts, `ChatProcessGroup`, sortie structurée, détection de fin d'étape vs timeout, séparation avec les fils visibles du Chat manuel dans `local_chat.db`) ?
   - Faut-il vraiment **6 rôles distincts** dès le départ, ou est-ce que le plan compilé `active_planner` (19 étapes déjà groupées par phase) + 2 profils de modèle (`tier_1_fast` / `tier_2_strong`) donne le même résultat avec 3× moins de complexité ? Contredis le Cloud si c'est plus propre !

4. **Quotas, Réserve humaine 15 % & Circuit Breakers (`local_chat/usage.rs` & `usage_probes.rs`) :**
   - Vérifie si les sondes réelles de `local_chat/usage.rs` / `usage_probes.rs` fournissent aujourd'hui des métriques suffisamment fiables (sur Claude Code, Codex et Antigravity) pour piloter un **seuil dur d'admission à 85 %** et un `not_before_ms = reset_at_ms`.
   - Quels cas limites de mesure (cache 60 s, sonde absente/indisponible, `usage_unavailable`, erreur 429 avant 85 %) feraient échouer ou bloquer indéfiniment le Quota Gate si on ne les prévoit pas ?

5. **Critique de la Mémoire Hybride (`memory_index.db`) : FTS5, Embeddings HTTP 0 € & Quarantaine :**
   - Confirmes-tu le rejet d'Obsidian et le choix **Phase 1 FTS5 BM25 → Phase 2 API HTTP gratuite (`BGE-M3` / `gemini-embedding-001`)** face au worker Python encapsulé ?
   - Vérifie dans `connections_hub/`, `frame_studio/creative_cloud.rs` et `cloud_stt/` quels fournisseurs gratuits (Cloudflare Workers AI, Gemini API) ont déjà un client/keyring prêt à être réutilisé pour des embeddings en lot.
   - Sur les **5 collections** (`media_assets`, `editorial_episodes`, `verified_facts`, `lessons_golden`, `reference_patterns`) et la **quarantaine anti-hallucination** : quelles sources canoniques existent déjà en SQLite/disque, et lesquelles n'existent pas encore (risque de sur-spécifier une table vide) ?

6. **Critique de nos 16 scénarios pré-mortem & des oublis du Cloud :**
   - Parmi les 16 scénarios négatifs simulés, lesquels sont **sur-évalués / prématurés** (risque d'over-engineering en v1), et quels **vrais risques terrain propres au code actuel** le Cloud a-t-il complètement oubliés (ex. verrouillage de fichiers Windows, interaction `bridge-watch.ps1` / `worktree_runtime.rs`, `storage/maintenance.rs`, `channel_publish/youtube_upload.rs`, migration `track-content.sqlite`, `ui-rpc-methods.v1.json` / `parity_contract_tests.rs`, tailles Gate 2) ?

7. **Audit de faisabilité UX/UI v2 (« Calm Control ») & budgets Gate 2 (< 45 Ko) :**
   - Inspecte les tailles exactes et la structure actuelle de `Titlebar.svelte` (28,2 Ko), `JobsTrayPopover.svelte` (14,8 Ko), `HomeScreen.svelte` / `HomeAgentsPanel.svelte` / `HomeOperationsPanel.svelte`, `GovernanceScreen.svelte` (9,1 Ko), `WorkPanel.svelte` (17,2 Ko), `TabMedia.svelte` (33,8 Ko) et `state.svelte.ts` (33,2 Ko).
   - Où risque-t-on de dépasser les plafonds Gate 2 (`45 Ko` Svelte/TS, `200 Ko` Rust) ou de créer des boucles `$effect` / rechargements SQLite excessifs ? Quels nouveaux stores/composants isolés recommandes-tu ?

8. **Arbitrage du découpage en Lots (0 → 4), Ordre optimal & 3 Anti-Priorités :**
   - Valides-tu le découpage en **5 lots (Lot 0 → Lot 4)** et leur ordre, ou proposes-tu un découpage plus serré / un ordre différent (ex. livrer le Lot 0 + Lot 1 + premier gain visible plus tôt, ou séparer le moteur d'orchestration autonome en Lot 2a / 2b) ?
   - Donne un **tableau décisionnel tranché** sur chacune des **15 décisions** (*Feu vert / À ajuster / À reporter / À rejeter*) et liste **3 anti-priorités fermes** (ce qu'il ne faut surtout PAS coder dans les premiers lots).

---

## 5. Contrat de Rapport de Retour (pour lecture via Auto-Bridge v3)

Écris ton rapport factuel, critique et sourcé dans :
`backend/desktop/docs/architecture-review/AUTONOMOUS-FACTORY-LOCAL-OPINION.md`

Contraintes strictes :
- **Mode LECTURE SEULE STRICTE** sur le dépôt : 0 modification de fichier existant (ne pas toucher `ORCHESTRATOR-MEMORY-LOCAL-AUDIT.md`), 0 build `cargo`/`pnpm`, 0 test exécuté, 0 `git commit`, 0 affichage de clé API / jeton / secret.
- **Taille cible :** entre **10 Ko et 26 Ko** (dense, direct, concret, zéro remplissage).
- **Preuves obligatoires :** chemins exacts, fonctions/structs/constantes et numéros de lignes vérifiés (`[lu]` vs `[déduit]`).
- **Structure attendue :**
  1. `## 0. Verdict global franc (Accord / Désaccord / Réalisme 10×20 min/j sur ce PC)`
  2. `## 1. Analyse capacitaire réelle du poste Windows & vrais goulots`
  3. `## 2. Scope explicite multi-chaînes (`channel_not_active` / `project_scope_mismatch`) & risques d'isolation`
  4. `## 3. Architecture sous-agents (`local_chat/runner.rs`), 6 rôles vs simplification par phase`
  5. `## 4. Quotas 85 % / 15 %, sondes réelles `usage.rs` & Circuit Breakers`
  6. `## 5. Mémoire hybride `memory_index.db`, embeddings 0 € & réalisme des 5 collections`
  7. `## 6. Contre-audit des 16 scénarios pré-mortem + angles morts oubliés par le Cloud`
  8. `## 7. Faisabilité UX/UI v2, budgets Gate 2 & anti-boucles Svelte 5`
  9. `## 8. Tableau décisionnel sur les 15 décisions, Plan par lots recommandé & 3 Anti-priorités`
