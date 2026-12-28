# Brief d'Architecture & UX/UI Cloud -> Agent Local — Suivi Précis des Quotas, Fenêtre de Contexte & Relais de Secours (Chat Multi-Abonnements)

- **Date :** 2026-12-28
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `2a749bf0` (`dirtyCount: 0`, 100 % propre après les Lots 1–4 Chat + refonte UI `tc_v1.221.0` & `tc_v1.222.0`).
- **Mode demandé à l'agent local :** **LECTURE SEULE + AUDIT TERRAIN + RÉFLEXION CRITIQUE** (0 modification de code source, 0 build/test `cargo`/`pnpm`, 0 commit Git ; seul fichier à créer : `backend/desktop/docs/architecture-review/QUOTA-CONTEXT-FALLBACK-LOCAL-OPINION.md`).
- **Règle de confidentialité absolue :** ne recopie **jamais** de jeton OAuth, cookie, clé API ou secret brut dans ton rapport (uniquement des chemins, noms de champs JSON, structures et codes HTTP/statuts).

---

## 0. Objectif Produit & Priorité UX/UI

L'utilisateur veut pouvoir suivre **précisément et en temps réel** son usage et ses quotas d'abonnements IA (**Claude Code**, **Codex CLI**, **Antigravity `agy.exe`**) directement depuis **Track Content Desktop**, ainsi que la **fenêtre de contexte (`Context Window`)** de sa conversation active, avec un **relais de secours (`Fallback`)** fluide lorsqu'un abonnement atteint sa limite — dans l'esprit combiné de **Timon** (suivi live multi-fournisseurs + bascule sans perte de fil) et **T3 Code** (jauges compactes `usage window` / `weekly limit` / `context window`).

**Exigence explicite de l'utilisateur :**
> *« Pense toujours expérience utilisateur, bonne disposition et jolie UI/UX. »*

En conséquence, la proposition ne doit **jamais** alourdir l'interface NLE ni réintroduire de tableaux de bord bruyants dans le panneau Chat qui vient d'être épuré (`tc_v1.222.0`). Chaque indicateur doit rester **calme, lisible en un coup d'œil, 100 % `tokens.css` (Clair & Sombre), zéro couleur hex/`rgba` en dur**, et dévoiler le détail uniquement au clic (divulgation progressive).

Tu as mandat total pour **critiquer, nuancer, enrichir ou contredire** chaque point de ce plan avec preuves tirées du code réel et de l'environnement Windows local (sans rien modifier).

---

## 1. État Réel Vérifié du Codebase (`2a749bf0`)

- `backend/desktop/src/local_chat/providers.rs` (`23 375 o`, 651 lignes) : sonde disque rapide `< 2 ms` détectant les 3 binaires (`claude.exe`, `vendor/.../codex.exe`, `~/.gemini/bin/agy.exe`) + `refresh_provider_metadata_blocking`.
- `backend/desktop/src/local_chat/runner.rs` (`39 273 o`, 1 116 lignes) : exécution non-interactive + streaming coalescé `35 ms` + `ChatProcessGroup` (`KILL_ON_JOB_CLOSE`) + condensé SQLite `handoff_history` (`MAX_HANDOFF_CHARS = 4 200`) lors d'un changement de fournisseur. `rg "usage" --path backend/desktop/src/local_chat` = **0 résultat** : `ParsedStreamLine` n'extrait encore ni les tokens, ni le contexte, ni les erreurs typées `quota_exhausted`.
- `backend/desktop/src/local_chat/store.rs` (`22 080 o`, 582 lignes) : base SQLite WAL autonome `local_chat.db` (0 octet dans `src/storage/mod.rs`).
- Quotas gratuits 0 € déjà présents ailleurs dans le Studio (hors Chat) :
  - `backend/desktop/src/editing_studio/cloud_stt/quota.rs` (`13 622 o`, 355 lignes) — sous-titres Groq/Gemini/Cloudflare.
  - `backend/desktop/src/editing_studio/frame_studio/creative_quota.rs` (`9 930 o`, 284 lignes) — Frame & Design.
- Frontend Chat actuel :
  - `frontend/desktop-ui/src/components/chat/WorkPanelChatView.svelte` (`20 172 o`) : en-tête minimaliste `26 px` (titre + `+` + horloge), messages en flux ouvert, compositeur unifié 1 carte (`ChatInlineComposer.svelte`) avec pilules inline.
  - `frontend/desktop-ui/src/components/chat/ChatModelPicker.svelte` (`9 728 o`) : popover `Tous | ★ Favoris` avec en-têtes par fournisseur (`group.status`).
  - `frontend/desktop-ui/src/components/screens/settings/LocalAgentSubscriptionsCard.svelte` (`2 840 o`) : carte des 3 abonnements dans `Paramètres → Connexions`.
  - `frontend/desktop-ui/src/styles/local-chat.css` (`19 804 o`) : 0 `#` hex, 0 `rgba(` (vérifié par `parity_contract_tests.rs`).

---

## 2. Plan d'Architecture Proposé par le Cloud

### 2.1 Backend Rust — Nouveau module `backend/desktop/src/local_chat/usage.rs` (0 nouvelle crate)

Séparer nettement **2 niveaux de télémétrie** pour une précision maximale :

1. **Fenêtre de contexte du fil (`ThreadContextMeter`) — 100 % local, temps réel à chaque tour :**
   - Étendre `ParsedStreamLine` dans `runner.rs` pour capturer les métriques d'usage déjà émises dans les flux JSONL des 3 CLI (`input_tokens`, `cache_read_input_tokens`, `cache_creation_input_tokens`, `output_tokens`, `reasoning_tokens`, `context_window_max`).
   - Persister le dernier relevé de contexte par fil dans `local_chat.db` (nouvelle table `chat_thread_usage` ou colonnes dédiées) + diffuser `chat.stream.usage` sur le WebSocket à la fin du tour.
   - Permet d'afficher la jauge exacte `Ctx 34% (68k / 200k)` + taux de cache + alerte douce au-delà de `75%` proposant d'ouvrir un nouveau fil (ou de compacter).

2. **Quotas globaux d'abonnement (`ProviderQuotaSnapshot`) — 1 stratégie propre par fournisseur :**
   - **Codex CLI (`codex_cli`) — Lecture disque 100 % passive (`< 2 ms`, 0 sous-processus, 0 réseau) :**
     - Scanner le fichier de session le plus récent (`rollout-*.jsonl`) sous `%USERPROFILE%\.codex\sessions\` pour lire le dernier événement `token_count` / `rate_limits` (`primary` fenêtre courte 5 h + `secondary` fenêtre hebdomadaire `10080 min`, `used_percent`, `resets_at`, `credits`).
     - Avantage : reflète même l'usage Codex fait hors Track Content Desktop, à coût zéro.
   - **Antigravity (`antigravity_cli`) — Sonde arrière-plan silencieuse mise en cache (`TTL 3 min`) :**
     - Interroger `agy.exe` via `system_command::background_command` (0 fenêtre console) ou fichier d'état local si disponible, pour récupérer les fenêtres restantes + `resets_at` par famille de modèles (Gemini vs modèles tiers) et crédits éventuels.
     - *(À vérifier concrètement par l'agent local sur l'exécutable `agy.exe 1.5.2` installé sur ce poste !)*
   - **Claude Code (`claude_code`) — Double source sûre (à arbitrer avec l'agent local) :**
     - *Piste 1 (précise multi-appareils) :* lecture **strictement en lecture seule** du jeton OAuth Claude local (sans jamais rafraîchir ni réécrire le secret) + requête `GET` vers l'endpoint d'usage Anthropic avec cache SQLite `3–5 min` et backoff exponentiel sur HTTP `429`.
     - *Piste 2 (repli 100 % hors-ligne si OAuth inaccessible ou 429) :* comptabilité locale glissante 5 h / 7 j calculée depuis les logs locaux Claude (`~/.claude/projects/.../*.jsonl`) + `local_chat.db`, affichée honnêtement avec mention `Estimé local` au lieu de mentir sur un pourcentage serveur.

3. **Détection `quota_exhausted` & Relais de secours (`Fallback` style Timon) :**
   - Dans `runner.rs`, classifier proprement les erreurs de limite atteinte (`429`, `rate limit`, `usage limit`, `quota`, `credit`, `hit your limit`) en `errorKind: "quota_exhausted"` avec éventuelle heure de reset extraite et `suggestedFallback` (prochain fournisseur prêt avec la meilleure marge restante).
   - Politique de relais persistée dans `local_chat.db` (`chat_fallback_policy`) :
     - Mode par défaut : **`ask`** (*Demander* — zéro surprise, carte d'action 1-clic dans le fil : *« Continuer avec Codex sans perdre le fil → »*).
     - Mode optionnel : **`auto`** (*Relais automatique* — réutilise immédiatement le `handoff_history` existant de `runner.rs` vers le prochain fournisseur prêt de l'ordre prioritaire, en insérant un repère discret dans le fil).
   - Garde-fou : maximum 1 bascule automatique par tour pour éviter toute boucle infinie si les 3 comptes sont à sec.

4. **Agrégation lecture seule des quotas médias 0 € existants :**
   - Exposer un résumé léger en lecture seule de `cloud_stt::quota` et `frame_studio::creative_quota` via `chat.usage.summary` (ou un RPC dédié) pour que l'utilisateur puisse consulter **tous ses quotas IA** au même endroit sans dupliquer aucune base.

5. **Nouvelles surfaces RPC & CLI (API-First / Agent-First) :**
   - RPC : `chat.usage.status` (rapide `< 5 ms`, lit cache SQLite + disque Codex + contexte du fil actif), `chat.usage.refresh` (rafraîchissement à la demande des sondes réseau/CLI, borné par cooldown), `chat.fallback.get` / `chat.fallback.set`.
   - CLI : `chat usage [--refresh]` et `chat fallback [show|set --mode ask|auto --order ...]`, enregistrés dans `agent_registry` (`catalog_cli_chat.rs`) et `ui-rpc-methods.v1.json`, avec garde `Conseil` (lecture seule autorisée sur `chat usage`, mutation refusée sur `chat fallback set` et `chat usage --refresh`).

---

### 2.2 Plan Expérience Utilisateur & UI/UX (Calme, Élégant, Zéro Surcharge)

Principe directeur : **ne pas surcharger la barre de titre (`Titlebar.svelte`) ni polluer le flux de conversation.** Tout reste ancré là où l'utilisateur prend ses décisions :

| Surface UI v2 | Ce que voit l'utilisateur | Pourquoi c'est propre et agréable |
| :--- | :--- | :--- |
| **1. En-tête du Chat (`WorkPanelChatView.svelte`)** | À gauche des icônes `+` et `🕒`, une **micro-pilule discrète** (`22 px` de haut) : petit anneau/jauge + `%` de la fenêtre la plus tendue du fournisseur actif (ou micro-indicateur `Ctx 34%`). Couleur neutre `< 70%`, ambre doux (`--warning`) `70–89%`, corail doux (`--error`) `>= 90%`. | Prend ~65 px maximum dans un header déjà libre, zéro surcharge permanente, informe en périphérie sans distraire du montage. |
| **2. Popover Quotas & Contexte (`ChatQuotaPopover.svelte`, ouvert au clic)** | Carte flottante élégante (`320 px`, ancrée sous le header du Chat, `100 % tokens.css`) organisée en 3 blocs nets :<br>• **Fil actif (`Contexte`)** : barre fine + `68k / 200k (34%)` + badge cache + bouton discret *« Nouveau fil »* si `> 75%`.<br>• **Abonnements CLI (0 €)** : les 3 fournisseurs avec **double micro-barre 5 h & 7 j**, compte à rebours humain (*« reset dans 2h 14m »*), pastille de provenance (`Serveur` vs `Local`), et bouton 1-clic *« Utiliser »*.<br>• **Relais de secours** : switch compact `Demander | Auto` + ordre des fournisseurs.<br>• *(Section pliable discrète)* **Quotas médias 0 €** (Sous-titres & Frame Studio). | Toute la richesse d'information de Timon + T3 Code est accessible en **1 clic**, puis disparaît aussitôt (`Escape` ou clic extérieur) pour rendre le calme au Studio. |
| **3. Sélecteur de modèles (`ChatModelPicker.svelte`)** | Sur l'en-tête de chaque groupe fournisseur, remplacer le texte générique *« Abonnement prêt »* (dès qu'un quota est connu) par une micro-lecture sobre : `5h 42% · 7j 61%` (avec pastille couleur uniquement si tension). | L'utilisateur choisit le bon modèle **avant** d'envoyer son message, sans ouvrir une autre fenêtre. |
| **4. Bannière Relais inline (`WorkPanelChatView.svelte`)** | Lorsqu'un tour échoue pour `quota_exhausted` (mode `ask`), afficher une carte sobre et utile à la place d'une erreur brute : *« Limite 5 h atteinte sur Claude Code · reset dans 1h 40m »* + bouton principal **`Continuer avec Codex (28% utilisés) →`**. | Transforme un blocage frustrant en un geste fluide d'1 clic sans perdre le fil. |
| **5. `Paramètres → Connexions` (`LocalAgentSubscriptionsCard.svelte`)** | Enrichir les 3 cartes existantes avec leurs doubles barres `5h` / `7j`, le temps avant reset, le mode de relais (`Demander | Auto`) + ordre prioritaire, et un bouton *« Actualiser les quotas »*. | Cohérence totale entre le Chat rapide et la vue Paramètres complète. |

---

### 2.3 Découpage Proposé en 2 Lots Ordonnés (soumis à ton arbitrage)

- **Lot Q1 — Moteur Quotas, Context Window & Relais (`Backend Rust + CLI + RPC + Tests hors-ligne`) :**
  - `src/local_chat/usage.rs` (sonde passive Codex, sonde cachée Antigravity, sonde sûre + fallback local Claude, lecteur quotas médias 0 €),
  - extraction usage/tokens + détection `quota_exhausted` + relais auto/suggest dans `runner.rs`,
  - persistance cache/politique/contexte dans `store.rs` (`local_chat.db`),
  - RPCs `chat.usage.*` / `chat.fallback.*`, CLI `chat usage` / `chat fallback`, schémas, `agent_registry`, `ui-rpc-methods.v1.json`, garde `Conseil`, tests unitaires 100 % hors-ligne.
- **Lot Q2 — Expérience UI/UX Quotas & Relais (`UI v2 100 % tokens.css`) :**
  - `ChatQuotaPopover.svelte` (< 18 Ko) + micro-pilule dans `WorkPanelChatView.svelte`,
  - mise à jour de `ChatModelPicker.svelte`, `LocalAgentSubscriptionsCard.svelte`, `localChat.svelte.ts`, `local-chat.css` (0 hex / 0 `rgba(`),
  - maquette/vérification visuelle Clair & Sombre (`320–400 px` de panneau droit) + `parity_contract_tests.rs` + `Invoke-MaintenanceGate.ps1` 6/6 PASS.

---

## 3. Les 7 Questions & Points d'Avis Demandés à l'Agent Local

Inspecte le code source réel et vérifie **en lecture seule** sur cette machine Windows (sans modifier aucun fichier ni réécrire aucun token/config) :

1. **Vérité terrain Windows des 3 CLI installés (CRUCIAL) :**
   - **Codex CLI (`0.104.0`) :** vérifie l'emplacement exact et le schéma JSON réel d'un fichier `rollout-*.jsonl` sous `%USERPROFILE%\.codex\sessions\` (noms exacts des champs `rate_limits`, `primary`, `secondary`, `used_percent`, `window_minutes`, `resets_at`, `token_count`, `total_token_usage`, `last_token_usage`). Existe-t-il un cas où le dernier fichier n'a pas encore de `rate_limits` (comment remonter au précédent) ?
   - **Antigravity (`agy.exe 1.5.2`) :** vérifie via `agy.exe --help` / sous-commandes lecture seule ou fichiers d'état locaux sous `%USERPROFILE%\.gemini\` quelle commande exacte ou quel fichier retourne le quota/usage en JSON (ou texte), combien de ms cela prend, et quels champs exacts sont disponibles.
   - **Claude Code (`claude.exe`) :** vérifie (sans exposer aucun secret !) où sont stockées les sessions JSONL locales (`~/.claude/projects/`), comment les tokens `usage` apparaissent dans `claude -p --output-format stream-json`, et si l'accès en lecture seule au statut/quota OAuth sur Windows (Keyring vs `~/.claude/.credentials.json`) est réaliste, fiable ou risqué (ex. rotation de token, 429 fréquents). Quelle stratégie hybride recommandes-tu pour Claude ?

2. **Extraction `Context Window` dans `runner.rs` :**
   - Vérifie les formats JSONL réels de `usage` pour **Claude**, **Codex (`exec --json`)** et **Antigravity (`agy -p --output-format stream-json`)** afin que notre calcul de `Context Window` distingue bien le **contexte actif du dernier tour** (`input + cache_read + cache_creation`) du **cumul total de la session** (piège classique qui fait dépasser 100 % !).

3. **Fiabilité de la détection `quota_exhausted` & Relais (`Fallback`) :**
   - Quels motifs d'erreurs exacts (`stdout` JSON ou `stderr`) émettent Claude, Codex et Antigravity quand une limite 5 h / 7 j est atteinte ?
   - Le relais automatique en mode `Studio` (où le CLI précédent a peut-être déjà modifié des fichiers avant de couper à 429) comporte-t-il un risque ? Faut-il limiter `auto` au mode `Conseil` par défaut ou ajouter une note explicite dans le prompt de relais ?

4. **Cohabitation avec `cloud_stt/quota.rs` et `frame_studio/creative_quota.rs` :**
   - Peux-tu vérifier les signatures publiques existantes de ces 2 modules dans `tc-studio` et dire si leur exposition lecture seule dans le popover Quotas est triviale (< 30 lignes) ou si elle risque d'alourdir `local_chat` ?

5. **Critique UX/UI & Disposition (priorité absolue de l'utilisateur) :**
   - Examine `WorkPanelChatView.svelte` (largeur typique `340–400 px`), `ChatModelPicker.svelte`, `LocalAgentSubscriptionsCard.svelte` et `local-chat.css` :
     - La micro-pilule dans le header du Chat risque-t-elle d'écraser le titre du fil à `340 px` ? Vaut-il mieux la placer dans le **header du Chat**, dans la **barre d'ancrage du compositeur**, ou dans le **pied du compositeur** ?
     - Faut-il aussi une option très discrète en bas de la Sidebar ou dans la Titlebar, ou confirmes-tu qu'il ne faut **surtout pas** ré-encombrer la Titlebar ?
     - Quelles améliorations visuelles (jauges circulaires SVG vs micro-barres fines, indicateur de rythme *pace*, micro-états « Donnée fraîche / il y a 3 min / Estimé local », bouton *« Nouveau fil avec résumé »* quand `Ctx > 75%`) rendraient l'interface vraiment belle et intuitive ?

6. **Multi-comptes (Timon) & Budgets de modularité :**
   - Faut-il garder V1 centrée sur les 3 abonnements locaux existants (1 profil par CLI) tout en gardant un schéma SQLite extensible (`account_slot`), ou vois-tu un intérêt immédiat à gérer plusieurs comptes Claude/Codex ?
   - Vérifie les tailles actuelles (`runner.rs` = 39 Ko, `WorkPanelChatView.svelte` = 20 Ko, `localChat.svelte.ts` = 21,6 Ko, `local-chat.css` = 19,8 Ko) pour t'assurer qu'aucun fichier UI v2 n'approchera les 45 Ko (et que `local-chat.css` reste 100 % `tokens.css`).

7. **Tes suggestions originales, pièges cachés & Tableau Décisionnel :**
   - Propose librement toute amélioration UX/UI ou technique à laquelle le Cloud n'a pas pensé.
   - Conclus par un tableau décisionnel clair (**Feu vert / À ajuster / À reporter / À rejeter**) et ton découpage final recommandé (Q1 / Q2 ou autre).

---

## 4. Contrat de Rapport de Retour

Rédige ton rapport dans :
`backend/desktop/docs/architecture-review/QUOTA-CONTEXT-FALLBACK-LOCAL-OPINION.md`

Contraintes :
- **Taille cible :** `8 Ko` à `22 Ko` (factuel, précis, zéro remplissage, zéro secret).
- **Preuves obligatoires :** cite les chemins exacts, champs JSON réellement observés sur ce poste, et résultats de tes vérifications lecture seule.
- **Structure attendue :**
  1. `## 0. Verdict global franc (Accord / Désaccord avec le Cloud)`
  2. `## 1. Vérité terrain Windows des 3 CLI (Codex, Antigravity, Claude)`
  3. `## 2. Calcul exact de la Context Window & pièges à éviter`
  4. `## 3. Relais de secours (Fallback) & sécurité mode Conseil vs Studio`
  5. `## 4. Intégration quotas médias 0 € & budgets de modularité`
  6. `## 5. Avis UX/UI & suggestions de disposition (Clair & Sombre)`
  7. `## 6. Tableau décisionnel final & plan recommandé (Lots Q1 / Q2)`
- **Interdictions strictes :** 0 modification de fichier source, 0 build/test `cargo`/`pnpm`, 0 `git commit`, 0 secret recopié.
