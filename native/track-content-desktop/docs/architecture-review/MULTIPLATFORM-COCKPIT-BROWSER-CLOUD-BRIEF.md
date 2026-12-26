# Brief d'Architecture Cloud -> Agent Local — Cockpit Analytique Multi-Plateformes (YouTube + futur TikTok), Fusion « 1 Seule App » Studio <-> CEF & Couche Petit Agent

- **Date :** 2026-12-26
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `801c8c3c` (`dirtyCount: 0`, 1 649 fichiers suivis) — juste après `961d33a9` (`feat(navigateur): refonte du navigateur intégré, lots B0 à B4`, protocole CEF v11), `ef44dc4a` (`LOT-FREE4` Connections Hub OAuth), `a74a322f` (`LOT-FREE5`), `1fdd5558` (`AGENTS.md`) et `801c8c3c` (mémoire/hooks). Dernière porte de maintenance vérifiée (`2026-12-26 02:52:40`) : **6/6 PASS (FAIL: 0, WARN: 0)**, `Rust >200KB: 0`, `UI v2 >45KB: 0`.
- **Mode demandé à l'agent local :** **LECTURE SEULE + CONTRE-ANALYSE CRITIQUE** (aucune modification de code source, aucun build Cargo/pnpm, aucun commit Git — seul fichier à créer : `native/track-content-desktop/docs/architecture-review/MULTIPLATFORM-COCKPIT-BROWSER-LOCAL-OPINION.md`).

---

## 0. Contexte & Objectif de cette consultation

L'utilisateur souhaite faire évoluer Track Content Desktop autour de **4 exigences complémentaires** et nous confie l'arbitrage technique **après croisement Cloud + Agent Local** :

1. **Performance, fluidité et sensation « UNE SEULE APPLICATION » Studio <-> Navigateur CEF :**
   - Le Navigateur intégré doit rester **synchronisé et optimisé au plus près du Studio** pour qu'à l'usage on ressente une seule application unifiée (zéro couture visuelle, zéro mur clavier, zéro saccade de montage/export malgré la cohabitation WebView2 + CEF).
2. **Cockpit analytique & d'observation multi-chaînes pour les agents (YouTube aujourd'hui, TikTok prévu dès la conception) :**
   - Chaque compte / chaîne dispose de sa propre identité isolée (session CEF dédiée, métriques réelles : courbes de rétention, CTR/impressions ou complétion/hook 2–3 s, sources de trafic, audience) pour boucler `Production -> Publication -> Post-Mortem sur Timeline -> Évolution des Skills`.
3. **Multi-niches propre sans casser une chaîne :**
   - Supporter plusieurs sous-niches compatibles sur une même chaîne (modèle *Chaîne Ombrelle + Piliers*), ainsi que la scission vers une autre chaîne/plateforme quand les audiences divergent.
4. **Navigation à coût de contexte minimal pour petits agents :**
   - Un petit modèle à faible fenêtre de contexte doit pouvoir identifier la chaîne, lire ses signaux de performance et déclencher une observation ciblée en quelques appels courts, sans exploration aveugle ni saturation par des captures plein écran.

**Règle de franchise absolue :** tu as le droit — et le devoir — de **contredire la proposition Cloud** si un mécanisme existe déjà partiellement, si un coût Win32/CEF/OAuth est sous-estimé, si une piste TikTok ou YouTube est prématurée/over-engineered, ou si un autre ordre de lots te semble nettement meilleur. Cite les chemins exacts, structs, fonctions et tailles vérifiés sur disque.

---

## 1. État réel vérifié dans le dépôt (ce qui existe déjà vs ce qui manque)

Vérifié via `query-request.txt` (`2026-12-26 08:05`):

| Brique existante | Fichiers vérifiés | État actuel constaté | Écart par rapport à la vision cible |
| :--- | :--- | :--- | :--- |
| **Navigateur UX Lots B0–B4 (CEF v11)** | `NavigatorRail.svelte`, `NavigatorWorkspace.svelte`, `NavigatorActions.svelte`, `NavigatorSessionsDrawer.svelte`, `favicons.rs`, `browser_occlusion.rs`, `viewportOcclusion.ts`, `rail_preference.rs`, `native_commands.rs` | Rail `224/48 px` sans transition width, actions fusionnées dans `Titlebar`, favicons natifs v11, `Ctrl+T`/`Ctrl+W`/`Ctrl+1..8`, occlusion partielle Win32 (max 8 rects), 6 correctifs UX livrés. | 1) **Point laissé ouvert en B0–B4 (`design/.../README.md`) :** en thème sombre, la barre d'adresse Chromium et la page/fond restent clairs. 2) **Raccourcis globaux Shell** (`Ctrl+K`, retour Studio, toggle rail) non relayés quand le focus Win32 est dans CEF. 3) **Aucune liaison automatique** entre la chaîne active et la session CEF active. |
| **Gestion RAM/Idle CEF** | `src/ui_v2/cef_idle_reaper.rs` (`DEFAULT_CEF_IDLE_TIMEOUT_SECS = 180`), `src/sites/tab_suspender.rs` (`DEFAULT_TAB_DISCARD_IDLE_SECS = 300`, `MAX_LIVE_TABS = 6`), `src/ui_v2/webview_memory_guard.rs` | `CefIdleReaper` éteint CEF après 180 s caché ; `TabSuspender` décharge les onglets inactifs (`DiscardPage`). Zéro processus CEF au repos (`cefBrowserCount: 0`). | Pas de suspension/gel symétrique explicite des boucles WebGL2 Studio quand le Navigateur plein écran est actif, pas de bridage OS (EcoQoS / priorité `BELOW_NORMAL`) des renderers CEF pendant la lecture/export Studio, et pas de plafond explicite du nombre de **sessions CEF chaudes simultanées** (le catalogue autorise `MAX_SESSIONS = 32`). |
| **Sessions CEF isolées** | `src/sites/browser_sessions.rs` | `BrowserSession { id, name }`, `DEFAULT_SESSION_ID = "default"`, `MAX_SESSIONS = 32`, `SCHEMA_VERSION = 1`. | Totalement découplé de `workspace_channels` (aucun `cef_session_id` sur une chaîne). |
| **Modèle Chaînes & Piliers** | `src/workspace_hub/store_channels.rs`, `src/channel_plan/mod.rs` | `workspace_channels` porte `(channel_id, account_id, slug, name, niche_topic, language, target_format, description, accent_color, dna_json, is_default, archived)`. `channel_plan` possède **déjà** `ChannelPillarRecord` (`MAX_PILLARS_PER_CHANNEL = 12`, `target_share_pct`, `default_format`), `ITEM_STATUSES` (`published`), `TopicSkillSeed` et `MonetizationPlan`. | `workspace_channels` n'a pas encore `platform` (`youtube | tiktok | multi`), `cef_session_id`, `external_channel_id` / `external_handle`. `channel_plan_items` / projets n'ont pas encore `published_external_id`, `published_url`, `published_at_ms`, `style_variation_id`. |
| **OAuth & Connexions (FREE-4)** | `src/connections_hub/oauth_flows.rs`, `src/google_drive/oauth.rs` | PKCE Loopback Desktop déjà opérationnel pour Google (`YOUTUBE_READONLY_SCOPE = youtube.readonly`), GitHub Device Flow, Hugging Face PKCE. | Limité à `youtube.readonly` (Data API v3) au niveau global compte/vault ; ne couvre pas encore `yt-analytics.readonly` / Reporting API ni le scoping multi-chaînes (Brand Accounts), ni l'abstraction plateforme pour TikTok. |
| **Pilotage agent navigateur** | `src/browser_agent_cli.rs`, `src/sites/media_helpers.rs`, `src/sites/flow_browser/human_verification.rs` | `BrowserNavigateInSession`, `human_verification` actif sur login Google, `capture-target` déjà disponible. | Pas encore de couche « Index L1 `< 400 tokens` » multi-chaînes/analytique ni de recettes déterministes bornées avec séparation « Agent Sonde » vs « Agent Stratège ». |

---

## 2. Position d'Architecture Cloud (soumise à ton audit critique)

### Axe 1 — Fusion « 1 Seule Application » & Performances Studio <-> Navigateur CEF
**Thèse Cloud :** conserver le socle hybride `tao + wry/WebView2 + CEF isolé` (jamais remplacer WebView2 par CEF ni embarquer un NLE dans CEF), et fermer les **5 coutures** qui trahissent encore la présence de deux moteurs :

1. **Verrou GPU/RAM « Un seul moteur chaud à la fois » :**
   - Lorsque l'écran *Navigateur* plein écran est actif -> pause immédiate des boucles `rAF` WebGL2 / preview Studio en arrière-plan.
   - Lorsque le *Studio* est actif -> masquage HWND CEF + politique de suspension renforcée en mode Dock (`tab_suspender.rs`) + abaissement de priorité Windows (`BELOW_NORMAL` / EcoQoS) sur les processus CEF d'arrière-plan pendant lecture timeline et export FFmpeg.
   - **Plafond sessions CEF chaudes :** 32 sessions isolées *sur disque* (`browser_sessions.rs`), mais **maximum 1 à 2 profils/sessions chauds simultanés en RAM** (déchargement propre LRU des contextes inactifs, et cycle éphémère séquentiel pour les sondes agents).
2. **Verrou Clavier « Zéro Mur Invisible » :**
   - Relayer via `OnPreKeyEvent` dans `browser-runtime` une **liste blanche stricte** de raccourcis globaux du Shell (`Ctrl+K` Palette, bascule rapide Studio <-> Navigateur, toggle rail) vers l'hôte Rust/WebView2, tout en laissant 100 % des frappes locales (`Ctrl+C/V/F/Z/A`, saisie) à la page web.
3. **Verrou Visuel « Zéro Couture / Zéro Flash » :**
   - Résoudre le point ouvert des lots B0–B4 : propager le thème actif (`light | dark`) + couleur `--bg-app` vers le runtime CEF (préférence thème sombre Chromium + couleur de fond initiale du HWND/surface CEF) afin de supprimer le flash blanc et la barre d'adresse claire en thème sombre.
   - Stabiliser le redimensionnement du panneau `WorkPanel` en mode `dock` (coalescing `rAF` / `DeferWindowPos` ou gel temporaire pendant le drag).
4. **Verrou « Cerveau Unique » (`Chaîne active <-> Session CEF active`) :**
   - Lier explicitement `ChannelRecord.cef_session_id` à une session CEF (création ou liaison en 1 clic).
   - Changer de chaîne dans `Titlebar` bascule automatiquement le contexte du Navigateur sur la session CEF de cette chaîne (avec sa couleur `accent_color` et ses raccourcis rapides adaptés à la plateforme : *YouTube Studio* pour une chaîne YouTube, *TikTok Studio* pour une chaîne TikTok).
5. **Verrou « Isolation Agent vs Humain » :**
   - Aucune tâche agent navigateur ne doit voler l'onglet actif ni interrompre un montage en cours ; l'analytique de fond passe en priorité par l'API (0 Mo CEF) ou un contexte/onglet dédié non intrusif.

### Axe 2 — Analytique Multi-Plateformes (YouTube + futur TikTok) : Stratégie Hybride par Plateforme
**Thèse Cloud :** **NE PAS** utiliser le scraping CEF comme source principale de métriques (lourd en RAM, fragile au DOM, risque réel de sanctions anti-bot sur des chaînes monétisées Google et TikTok). Adopter un **moteur analytique Rust agnostique par adaptateur de plateforme** (`ChannelAnalyticsProvider`) stockant des snapshots normalisés dans SQLite :

| Plateforme | Voie principale (0 risque anti-bot, 0 Mo CEF) | Voie complémentaire CEF (chirurgicale, humaine/à la demande) | Métriques clés normalisées |
| :--- | :--- | :--- | :--- |
| **YouTube (aujourd'hui)** | **APIs officielles Google (90 % des besoins) :** extension de `connections_hub/oauth_flows.rs` avec `yt-analytics.readonly` (courbe de rétention 100 points `audienceWatchRatio`, AVD, sources, abonnés, audience) + **YouTube Reporting API v1** (`channel_reach_basic_a1` / `channel_reach_combined_a1` pour Impressions & CTR quotidiens mis en cache SQLite). | **CEF chirurgical (10 %) :** temps réel **H+1 à H+48** (avant disponibilité API), audit visuel *Test & Compare* miniatures, ou actions sensibles sous supervision humaine (`human_verification.rs`). | `hook_hold_pct` (à 30 s), `retention_curve` (100 pts), `ctr_pct` & `impressions`, `avd_sec` / `apv_pct`, `subs_per_1k_views`, segmentation 3 niveaux (*New / Casual / Regular*). |
| **TikTok (futur, modèle prêt dès J1)** | **Pourquoi PAS la Business API en prérequis J1 :** en 2026, la *Display API* ne donne que des compteurs cumulés basiques (`views/likes/comments/shares`), tandis que la *TikTok Accounts API (Business)* (`video.insights` : courbe de rétention 61 pts, complétion) impose une app développeur approuvée + site HTTPS + validation Business lourde pour un logiciel desktop local.<br>**Voie pragmatique J1 (0 risque, 0 friction) :** import natif Rust de l'**export CSV/XLSX officiel de TikTok Studio** (gratuit dès 1 vidéo publique, jusqu'à 365 jours d'historique) + adaptateur optionnel `Display API / Content Posting API (Drafts)` si l'utilisateur branche un jour une app. | **CEF session isolée TikTok :** accès direct à `tiktok.com/tiktokstudio` connecté 1 fois par l'humain, **lecture seule à la demande** (zéro polling bot en boucle pour éviter la détection `X-Argus` / shadowban), téléchargement assisté du CSV Studio ou `capture-target` ponctuel sur la courbe 2–3 s. | `hook_hold_pct` (à **2–3 s**), `completion_rate_pct` (watched full video), `avg_watch_time_sec`, `saves_per_1k`, `shares_per_1k`, `search_traffic_pct`, **médiane 7 jours** des 15–20 derniers posts (au lieu du CTR YouTube). |

**Boucle fermée « Studio <-> Plateforme » :**
- Rattacher chaque projet / `channel_plan_item` publié à `(platform, published_external_id, published_url, published_at_ms, pillar_id)`.
- **Killer feature NLE :** afficher la courbe de rétention issue de SQLite (YouTube 100 pts ou TikTok 61 pts/CSV) **en surimpression discrète sur `<TimelineCanvasSurface>`** face aux vrais cuts/scènes, pour que l'humain et l'agent voient à la seconde exacte où l'audience décroche.

### Axe 3 — Multi-Niches Propre sans Duplication du Modèle de Données
- **Ne PAS créer une nouvelle table `NichePillar` redondante :** réutiliser `workspace_channels` (1 chaîne = 1 plateforme principale ou cible, 1 avatar, 1 promesse ombrelle, 1 `cef_session_id`) + **`channel_plan_pillars` existant** (`ChannelPillarRecord`, déjà plafonné à 12/chaîne) relié optionnellement à une `style_variation_id` de `niche_forge`.
- **Rejeter le mythe YouTube « décocher Informer les abonnés »** comme garde-fou algorithmique (cela coupe les notifications cloche/flux Abonnements, mais n'empêche pas la recommandation sur la page d'Accueil des abonnés).
- **Audience Drift Guard objectif par pilier :** suivre par pilier sur fenêtre glissante *Quality CTR* (YT) / *2–3 s Hold + Completion* (TikTok) + *Abonnés gagnés / 1 000 vues* (`< 5/1K` = signal faible, `5–15` = sain, `15+` = fort) ; proposer automatiquement un ajustement packaging ou une scission vers une nouvelle chaîne + nouvelle session CEF en cas de dérive sur 3–5 vidéos consécutives.
- **Format vertical natif pour TikTok / Shorts :** `workspace_channels.target_format` existe déjà (`16:9`) et peut nativement porter `9:16` (1080×1920) avec des règles de pacing/hook propres dans `niche_forge` (sans mélanger un canal long-format 16:9 YouTube avec un compte TikTok 9:16).

### Axe 4 — Couche « Petit Agent » Low-Context (Hiérarchie inversée : JSON d'abord, Vision chirurgicale)
- **Corriger le « réflexe capture écran en premier » :** des captures pleine vue à chaque étape explosent la fenêtre de contexte des petits modèles (~1 300+ tokens/image accumulés) et induisent des erreurs OCR sur les chiffres.
- **Hiérarchie stricte en 3 paliers :**
  1. **Palier 1 (Défaut, `< 400 tokens`) :** une commande/index L1 compact (`channel-analytics pulse` ou extension de `--compact agent context`) qui lit SQLite et renvoie : chaînes + plateforme + `cef_session_id` + piliers + derniers KPIs/alertes.
  2. **Palier 2 (Temps réel H+6 / non-API) :** recettes de vue Studio déterministes (URL directe + extraction DOM/CSV structurée, zéro découverte manuelle).
  3. **Palier 3 (Vision chirurgicale) :** `browser capture-target` recadré uniquement pour juger une miniature, une comparaison A/B ou un graphique non exportable.
- **Séparation des rôles :** *Agent Sonde* (checklist fixe déterministe -> écrit un `studio-pulse.json` compact + PNG ciblés éventuels) vs *Agent Stratège* (lit uniquement le pulse compact sans ouvrir CEF -> propose des ajustements concrets de `project_skills` / `niche_skills` / `channel_plan`).

### Découpage en 3 Lots proposé par le Cloud (soumis à ton arbitrage)
- **Lot C1 — Fusion « 1 Seule App » & Performance Studio <-> CEF :** thème sombre CEF (barre d'adresse + fond `--bg-app` sans flash blanc), relais `OnPreKeyEvent` raccourcis globaux Shell, liaison `ChannelRecord.cef_session_id` + `platform` (`youtube | tiktok | multi`) + `external_channel_id` avec bascule auto depuis `Titlebar`, plafond sessions CEF chaudes + EcoQoS/priorité basse pendant lecture/export Studio + gel `rAF` WebGL2 quand le Navigateur plein écran est actif.
- **Lot C2 — Socle Analytique Multi-Plateformes (YouTube API + Import CSV TikTok) & Surimpression Timeline :** extension OAuth `connections_hub` (`yt-analytics.readonly` + Reporting v1, scoping par chaîne), tables SQLite unifiées `channel_analytics_snapshots` / `video_analytics_snapshots`, importeur natif CSV TikTok Studio, rattachement `published_external_id` sur `channel_plan_items`/projets, détection de dérive par pilier (`channel_plan_pillars`) et surimpression de la courbe de rétention sur `<TimelineCanvasSurface>`.
- **Lot C3 — Couche « Petit Agent » (Index L1 `< 400 tokens` + Recettes CEF chirurgicales YT/TikTok) :** point d'entrée compact L1, 3–4 recettes de vues directes lecture seule (`yt_realtime_h6`, `yt_thumbnail_ab`, `tiktok_studio_overview`, `tiktok_studio_export_assist`) avec hiérarchie `JSON -> DOM -> capture-target`, garde `human_verification` stricte et boucle Post-Mortem J+1/J+7/J+28 reliée à `creators_radar`.

---

## 3. Les 7 Questions Précises pour ton Avis Local

Inspecte directement les fichiers réels concernés (`browser-runtime/src/`, `src/ui_v2/`, `src/sites/`, `src/workspace_hub/`, `src/channel_plan/`, `src/connections_hub/`, `src/browser_agent_cli.rs`, `resources/ui-v2/src/components/studio/timeline/`, `StudioPreviewStage.svelte`) **sans rien modifier ni lancer de build**, puis réponds franchement à ces 7 points :

1. **Verdict global & contradictions factuelles :**
   - Sur quoi es-tu en accord avec le Cloud, sur quoi es-tu en désaccord, et quels angles morts techniques majeurs (Win32, CEF, OAuth, SQLite, UI v2, budgets de taille) le Cloud a-t-il sous-estimés ou ratés ?

2. **Fusion « 1 Seule App » & Performances WebView2 <-> CEF (réalité du code post-B0..B4) :**
   - **Thème sombre Chromium / flash blanc :** en inspectant `browser-runtime/src/host.rs`, `native_chrome.rs`, `native_viewport.rs` et `src/ui_v2/cef_compositor.rs`, comment corriger proprement le point laissé ouvert en B0–B4 (barre d'adresse Chromium claire + fond de chargement en thème sombre) ? Cela impose-t-il une montée `PROTOCOL_VERSION = 11 -> 12` ?
   - **Relais clavier `OnPreKeyEvent` (`Ctrl+K`, retour Studio, toggle rail) :** est-ce faisable proprement dans `browser-runtime/src/native_commands.rs` ou `host.rs` sans casser la saisie web ni les raccourcis CEF déjà livrés en B3 (`Ctrl+T`/`Ctrl+W`) ? Quels sont les exacts raccourcis à relayer ?
   - **Perf & RAM réelles :** vérifie ce que font aujourd'hui `StudioPreviewStage.svelte`, `webgl2Compositor.ts`, `cef_idle_reaper.rs` (`180 s`), `tab_suspender.rs` (`300 s`, `MAX_LIVE_TABS = 6`) et `session_contexts.rs` (les 32 sessions CEF).
     - Les `RequestContext` CEF de sessions inactives restent-ils en mémoire aujourd'hui ? Un plafond de **1–2 sessions chaudes** est-il nécessaire ou déjà couvert par `DiscardPage` ?
     - Le bridage priorité Windows (`BELOW_NORMAL` / EcoQoS) des processus CEF pendant lecture/export Studio et le gel `rAF` WebGL2 hors écran Studio apportent-ils un vrai gain mesurable ou un risque d'instabilité ?

3. **Liaison `Chaîne active <-> Session CEF active` & Modèle Multi-Plateformes (`youtube | tiktok`) :**
   - Vérifie `src/workspace_hub/store_channels.rs`, `src/workspace_hub/validation.rs`, `schemas/workspace-channel-request.v1.schema.json` et `src/sites/browser_sessions.rs` :
     - Quelle est la façon la plus propre de relier une chaîne (`ChannelRecord`) à sa `cef_session_id` sans casser la suppression/renommage d'une session dans le tiroir Navigateur ni les comptes/chaînes existants ?
     - Que faut-il prévoir dans `workspace_channels` + `niche_forge` + `channel_plan` dès aujourd'hui pour supporter **TikTok** proprement plus tard (format `9:16`, plateforme `youtube | tiktok`, métriques et garde-fous spécifiques) **sans sur-architecturer ni polluer les workflows YouTube actuels** ?
     - Confirmer si la réutilisation de `channel_plan_pillars` (+ `style_variation_id`) suffit pour le multi-niche sur une chaîne, ou s'il manque une donnée précise.

4. **Analytique YouTube (OAuth APIs) vs CEF — Faisabilité réelle dans `connections_hub` :**
   - En lisant `src/connections_hub/oauth_flows.rs`, `src/connections_hub/mod.rs` et `src/creators_radar/keyring_store.rs` :
     - Comment gérer proprement le **multi-chaînes OAuth** (plusieurs comptes Google / Brand Accounts sur la même installation Track Content) sans casser le token YouTube global livré en Lot FREE-4 ?
     - L'ajout des scopes `yt-analytics.readonly` + YouTube Reporting API v1 (`channel_reach_basic_a1`) pose-t-il des contraintes particulières (ex. écran de consentement Google OAuth non vérifié en mode Testing / limite de 100 utilisateurs test, expiration refresh token 7 jours en mode Testing, coût réseau/SQLite) dont l'utilisateur doit être averti clairement ?

5. **Stratégie TikTok (CSV Studio + CEF lecture seule vs APIs officielles) :**
   - Es-tu d'accord avec la stratégie **3 voies** du Cloud pour TikTok (CSV officiel TikTok Studio en voie principale locale + session CEF isolée en lecture seule à la demande sans polling + trait Rust extensible pour future API), ou vois-tu une faille / meilleure approche (y compris pour la veille créateurs TikTok future dans `creators_radar`, vu l'absence de RSS natif TikTok) ?

6. **Surimpression de la courbe de rétention sur `<TimelineCanvasSurface>` & Couche « Petit Agent » (`L1 < 400 tokens` + Recettes CEF) :**
   - Vérifie `timelineCanvasRenderer.ts` et `TimelineCanvasSurface.svelte` : quel est le coût réel d'une couche optionnelle « Courbe de rétention » (overlay léger 100 pts synchronisé sur la durée de la timeline) en respectant le plafond `< 45 Ko` ?
   - Vérifie `src/browser_agent_cli.rs`, `src/agent_cli/mod.rs` et `src/agent_registry/` : quelle est la meilleure porte d'entrée pour l'index L1 `< 400 tokens` et les recettes de vues Studio (CLI dédiée vs extension de `--compact agent context` + recettes JSON), et comment garantir qu'un agent CEF ne perturbe jamais l'onglet actif de l'utilisateur ?

7. **Découpage, ordre de priorité et tableau décisionnel final :**
   - Faut-il vraiment attaquer `C1 -> C2 -> C3` maintenant, ou modifier l'ordre / fusionner / reporter certaines briques (notamment par rapport aux vrais priorités de publication terrain) ?
   - Conclue par un **tableau décisionnel tranché** (`Feu vert maintenant` / `À ajuster` / `À reporter` / `À rejeter`) pour chaque brique proposée, avec tailles estimées (`S/M/L`), besoin ou non de montée `PROTOCOL_VERSION = 12` (recompilation `browser-runtime`), et 2 anti-priorités claires.

---

## 4. Contrat de Rapport de Retour (pour lecture via Auto-Bridge v3)

Écris ton avis dans :
`native/track-content-desktop/docs/architecture-review/MULTIPLATFORM-COCKPIT-BROWSER-LOCAL-OPINION.md`

Contraintes de format :
- **Taille cible :** entre **7 Ko et 22 Ko** (dense, factuel, zéro remplissage).
- **Preuves obligatoires :** cite les fichiers, lignes/fonctions, structs, constantes et budgets de taille réellement vérifiés sur disque.
- **Structure attendue :**
  1. `## 0. Verdict global franc (Accord / Désaccord avec le Cloud)`
  2. `## 1. Fusion « 1 seule app » & Performances Studio <-> CEF (post-B0..B4)`
  3. `## 2. Modèle Multi-Plateformes (YouTube + futur TikTok), Liaison Session CEF & Multi-Niches`
  4. `## 3. Faisabilité OAuth YouTube Analytics/Reporting (multi-comptes, Testing mode, Keyring)`
  5. `## 4. Stratégie TikTok (Analytique CSV/CEF + Veille créateurs future)`
  6. `## 5. Surimpression Rétention Timeline & Couche Petit Agent (L1 + Recettes CEF)`
  7. `## 6. Plan recommandé, impact PROTOCOL_VERSION & Tableau décisionnel final`
- **Interdictions strictes :** ne modifie aucun fichier de code source, ne touche à aucun fichier protégé, ne lance aucun build/test `cargo` ou `pnpm`, et ne fais aucun `git commit`.
