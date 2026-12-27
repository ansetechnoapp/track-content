# Avis local — Session par défaut et chargement paresseux des onglets

- **Date :** 2026-12-27. **Base lue :** arbre de travail sur `main` @ `2261c74c`, avec le lot `tc_v1.207` indexé mais non commité. Les lignes citées sont celles de cet arbre.
- **Méthode :** lecture seule, sans build, test ni lancement du logiciel. `[lu]` = lu dans le code ; `[déduit]` = conséquence du code, à confirmer par un essai. Je n'emploie pas `[observé]` : je n'ai rien vu tourner.
- **Emplacements :** `host.rs`, `protocol.rs` sous `browser-runtime/src/` ; `flow_browser.rs`, `media_helpers.rs`, `browser_tabs.rs`, `tab_suspender.rs`, `bookmarks.rs` sous `src/sites/` ; `embed.rs`, `lifecycle.rs`, `page_recovery.rs`, `session_worker.rs` sous `src/sites/flow_browser/`.

## 0. Verdict global franc (Accord / Désaccord avec le Cloud)

**D'accord sur l'objectif et sur l'option B, avec un protocole 14. Pas d'accord pour la livrer telle quelle.** Le Cloud présente la veille de `host.rs` comme un mécanisme complet. Elle a en fait trois défauts, rares aujourd'hui parce que peu d'onglets dorment. Avec le démarrage paresseux, presque tous dormiront et ces défauts deviendront courants. Il faut les corriger d'abord.

**Angles morts, du plus grave au moins grave :**

1. **Un onglet réveillé deux fois crée deux Chromium.** `activate_page` lit `discarded_pages` sans retirer l'entrée (`host.rs:1758-1795`) ; elle ne part qu'à `on_after_created` (3502). Un second ordre avant cette création en lance une autre, acceptée elle aussi (3497-3503). Le bouton `↗` d'une session le fait sans double-clic : `detach_browser_session` envoie `ActivatePage` puis `DetachPage` (`lifecycle.rs:138-140`), et `set_page_detached` recrée la page depuis la même entrée (`host.rs:901-947`). `[lu]`, effet `[déduit]`
2. **Fermer l'onglet actif à côté d'un onglet en veille ouvre une page Google parasite.** `close_page` choisit le voisin sans le réveiller (`host.rs:831-839`). `on_before_close` ne lui trouve pas de navigateur (3675-3678) et crée `DEFAULT_HOME_URL` (3746). `[lu]`
3. **Les sondes d'agents expireraient.** Une page demandée pendant un démarrage rejoint `startup_pages` sans devenir active (`page_recovery.rs:103-126`). Si tout sauf l'actif dort, elle ne charge jamais et n'a pas de `targetId`. `opened_target_id` ne renvoie rien (`browser_agent_cli.rs:406-420`) et la CLI finit en `SESSION_TARGET_NOT_FOUND` (802). `[déduit]`
4. **La sauvegarde des onglets peut être effacée.** L'hôte compte les seuls navigateurs vivants pour sa limite de 32 (`host.rs:1296`, 2046, 2061, 3378, 3415). Avec 31 onglets en veille, Ctrl+T dépasse 32. `Snapshot::new` refuse alors, et `persist_pages` **efface** le fichier précédent (`flow_browser.rs:1931-1942`). Une seule adresse de plus de 4 096 octets suffit aussi (`bookmarks.rs:1229`).
5. **L'axe 5 n'est pas qu'un gain.** `sleep_other_sessions_if_needed` est neutralisé aujourd'hui par la vue Principal. L'activer dès le départ ferme en 30 s (`tab_suspender.rs:7`) une génération Flow ou un formulaire laissé dans une autre session.
6. **Mettre `browser_principal_view` à `false` ne suffit pas.** L'interface affiche aussi Principal quand `activeSessionId` est nul (`navigatorActions.svelte.ts:48`, 128), ce qui est le cas pendant tout le démarrage.

**Une cause à corriger dans le diagnostic :** aujourd'hui, l'hôte ouvre d'abord la page d'index **0**, pas l'onglet actif (`session_worker.rs:328`, `host.rs:2535`). Mettre en veille les seules `RestorePage` chargerait donc deux pages, dont une inutile.

## 1. Option A (Desktop pur) vs Option B (Veille native CEF host.rs) — Arbitrage technique

**Option B, sans hésiter.** L'option A évite les défauts 1 et 2 au démarrage, mais pas pour les onglets endormis ensuite par `tab_suspender`. Elle ajoute surtout un second modèle de veille à côté de `discarded_pages` :

- l'hôte ignorerait les onglets dormants : Ctrl+Tab et Ctrl+1 à 8 suivent `page_order` (`host.rs:1303-1315`) et les sauteraient ;
- fermer le seul onglet vivant ouvrirait l'accueil (`host.rs:845-852`), alors que des dormants existent ;
- un onglet réveillé serait ajouté en fin de `page_order` : l'ordre du Desktop et celui de l'hôte divergeraient ;
- `kept_page_ids`, `detach_page`, `last_page_by_session` et `persist_pages` devraient tous traduire des identifiants virtuels.

### Protocole : passer à 14

Le faire sans incrément est possible, mais ce serait une erreur. Le sens de `config.url` change, et un ancien runtime chargerait tout sans rien signaler. `host.rs` doit de toute façon être recompilé.

```rust
RestorePage { url, session_id, restore_index,
              #[serde(default)] title: String,
              #[serde(default)] load: bool }   // true : charger tout de suite
```

- `StartupRestore` garde ses champs, mais `config.url` et `config.session_id` désignent désormais la page **active**, placée dans l'emplacement `active_index`.
- Quatre endroits supposent l'index 0 : `begin_restore` (`host.rs:152`), `assign_restore_slot` (173), le refus `restore_index == 0` (2024) et `initial_restore_index` (2535). Côté Desktop : `session_worker.rs:328` et `.skip(1)` (`embed.rs:1093`).
- Ne pas mettre toutes les pages dans `Config` : l'hôte refuse un fichier de plus de 16 Kio (`MAX_MESSAGE`), et une seule adresse peut en prendre 8.

### Pièges de `host.rs`

| Piège | Règle à appliquer |
| :--- | :--- |
| Identifiants : une page prend celui de son navigateur CEF, et `page()` se rabat sur l'identifiant brut (683-693) | Réserver une plage haute, par exemple `1 << 30` + index. Un petit entier positif entrerait en collision |
| `RestoreComplete` n'est émis que par `on_after_created` ou sur échec | Quand la dernière place est remplie par un dormant, l'émettre depuis `RestorePage` et vider `restore_slots` |
| Ordre des événements : `RestoreComplete` crée des pages sans adresse si elles sont inconnues (`embed.rs:1214`), ce qui bloque `persist_pages` (`flow_browser.rs:1920`) | Émettre chaque `PageDiscarded` **avant** `RestoreComplete` |
| `emit_page_metadata` remplace l'adresse connue par celle du cadre, peut-être vide au réveil (1746) | Ne jamais remplacer une adresse connue par une valeur vide, côté hôte et côté Desktop |
| `Created` ne part que pour la page active avec sa fenêtre (1889-1907) | Aucun changement : la page active est justement celle qui charge |

**Réveil sûr.** Ajouter `waking_pages: HashMap<PageId, bool>`, où le booléen indique « détachée ». Le premier ordre crée le navigateur. Un second ne fait que modifier cette intention. Un échec remet la page en veille.

**Fermeture sûre.** Si le voisin dort, appeler `activate_page`. Dans `on_before_close`, ne créer l'accueil que si `page_order` est vide.

**Ctrl+Tab.** Il traverse aujourd'hui toutes les sessions : il réveillerait un onglet d'un autre compte et y basculerait l'interface. Filtrer `page_order` sur la session active avant `selected_page`. Même règle pour le voisin choisi à la fermeture. Si c'est le dernier onglet de la session, revenir à l'accueil **dans cette session**.

## 2. Session par défaut & avenir de Principal · Tous

**Garder la vue, mais la rétrograder.** Elle reste utile pour retrouver un onglet. La renommer « Toutes les sessions », la placer en bas de la carte, ne jamais l'ouvrir par défaut ni la mémoriser.

**Source de vérité : `browser-tabs.json` seul.** La session active est `pages[active_index].session_id`. Une préférence SQLite pourrait contredire ce fichier. Le cas invoqué par le Cloud, une restauration désactivée, n'existe pas en pratique : `set_restore_tabs_enabled` n'est appelé que par un test (`flow_browser.rs:3655`).

**À modifier :**

- `media_helpers.rs:1054`, 1854 et `ui_bridge/browser.rs:82` : `false`.
- `active_session_id()` (`flow_browser.rs:965`) : sans page active, renvoyer la session de `startup_pages[startup_active_index]`. Ne pas utiliser `pending_activate_session_id` pour cela : il bloque la veille inter-sessions et resterait posé après un démarrage raté.
- Interface : distinguer « session inconnue » (« Ouverture… ») de la vue globale.
- `media_helpers.rs:1988` : `false`. Le Desktop bascule déjà sur `default` (`flow_browser.rs:721-751`).
- **Oubli du brief :** `browser.svelte.ts:310` attend `__principal__` après une suppression. Sans correction, le point d'attente resterait affiché jusqu'au délai de 4 s (ligne 129).

**Risque lié à la suppression.** Si la page supprimée se ferme avant le réveil de l'onglet de repli, le défaut n° 2 recrée une page dans la session supprimée. Au lancement suivant, le fichier cite une session absente : la restauration est refusée et la sauvegarde bloquée (`flow_browser.rs:1646-1656`). `[déduit]` Il faut donc écarter les seules pages orphelines au lieu de tout refuser, après avoir copié le fichier d'origine.

**Premier démarrage sans fichier :** Google dans `default`. C'est déjà le comportement actuel, à garder.

## 3. Format browser-tabs.json (titres, rétrocompatibilité, ordre)

**Passer à `schema_version: 3`** avec deux champs optionnels par page :

```json
{"url":"…","session_id":"…","title":"…","last_in_session":true}
```

- **Retour à une ancienne version :** rester en v2 n'aiderait pas, car `deny_unknown_fields` refuse aussi un champ ajouté. Dans les deux cas, l'ancien binaire conserve le fichier, mais ne restaure rien et n'enregistre plus. Copier le fichier v2 en `browser-tabs.v2.json` à la première écriture v3 rend ce retour possible à la main.
- **Lecture :** garder v1 et v2, titre vide. `shortTabTitle` affiche déjà le nom du site dans ce cas (`NavigatorRail.svelte:87-95`).
- **Titre :** retirer les caractères de contrôle et tronquer à 512 octets sur une frontière UTF-8. Ne jamais refuser une sauvegarde à cause d'un titre. Relever `MAX_SNAPSHOT_BYTES` d'environ 33 Kio, car le JSON peut doubler guillemets et barres obliques inverses.
- **Écritures disque :** `persist_pages` compare l'instantané entier à chaque passage (`flow_browser.rs:1949`) et `save` force l'écriture physique (`browser_tabs.rs:136`). Un titre qui clignote, comme « (3) Messages », provoquerait des écritures en continu. Comparer **sans** les titres et les écrire au plus toutes les 30 s s'ils changent seuls.

**Mémoriser le dernier onglet par session : oui.** `last_page_by_session` est vidé à chaque redémarrage du moteur, donc aussi au passage en mode capture. Le repli `.rev()` prend alors le dernier onglet **dans l'ordre**, pas le dernier utilisé (`flow_browser.rs:993-999`). Le marqueur doit être par page : il survit aux déplacements, et `deduplicate_home_pages` doit le reporter sur la page gardée.

**Un seul constructeur de plan.** `PageState` est reconstruit à la main dans au moins six endroits : `persist_pages`, `switch_mode`, `apply_extensions_restart`, `plan_extensions_restart_pages`, `preserve_live_pages_for_relaunch` et `cached_page_states`. Un seul oubli y perdrait les titres. Une fonction commune corrigerait aussi un piège : `saved_page_url("")` renvoie `chrome://bookmarks/` (`flow_browser.rs:100-103`). Un onglet en cours de réveil, encore sans adresse, serait donc rouvert sur les favoris.

`load` ne doit pas entrer dans `PageState`, qui est enregistré. Créer un type en mémoire `StartupPage { state, load }`.

## 4. Audit des interactions sensibles (agents, capture, extensions, 2FA, background/idle)

| Sujet | Effet | Action |
| :--- | :--- | :--- |
| `BrowserNavigateInSession` | Régression n° 3 si `load` est oublié. Sinon, gain net : une sonde ne recharge plus tous les comptes | `load: true` pour toute page demandée explicitement, y compris dans `waiting_pages` |
| `targets_in_session` | Un dormant n'a pas de cible CDP. L'agent ouvre un doublon au lieu de le réveiller (`browser_agent_cli.rs:662-668`) | Accepter au premier lot ; réutiliser plus tard un dormant de même adresse exacte |
| `BrowserControl` | `ActivateTab` et `CloseTab` fonctionnent avec les identifiants réservés | Couvert par le réveil sûr |
| `kept_page_ids` | Reste juste : les dormants sont dans `pages`, et la liste est vide pendant un redémarrage | Rien |
| `target_id` | `PageDiscarded` garde l'ancienne cible (`embed.rs:1165-1170`) : au réveil, le contrôleur peut viser une page morte | Mettre `target_id = None` |
| Capture (`switch_mode`) | Redémarre Chromium, mais ne recharge plus que la page active. `resume_picker_after_mode_switch` attend `controls_ready`, donc rien ne casse | Test de non-régression |
| Extensions automatiques | Même gain. `plan_extensions_restart_pages` désigne déjà la page cible | Passer par le constructeur commun |
| 2FA / `↗` | Cas nominal du défaut n° 1 : une session non visitée n'a que des dormants | Réveil sûr obligatoire avant livraison |
| `request_background_start` | Appelé seulement à l'entrée dans l'écran (`media_helpers.rs:2192-2199`), pas au lancement du logiciel | Rien |
| `CefIdleReaper` | Ferme le moteur après 180 s par défaut, puis relit le fichier au retour. **C'est là que le gain sera le plus fréquent** | Rien |
| Favoris | Voir ci-dessous | Cibler `default` |

**Favoris : un défaut existant que ce chantier rendra courant.** Quand le Navigateur tourne, `open_native_bookmark_manager` passe par `open()`, qui navigue dans la page **active** (`flow_browser.rs:2663-2672`), donc dans sa session. Or le rail ne lit que `Default/Bookmarks` (`bookmarks.rs:278`). En démarrant sur « Recherche », l'utilisateur ouvrirait les favoris de « Recherche », différents de ceux du rail, et perdrait la page affichée. Il faut appeler `open_page_in_session("chrome://bookmarks/", DEFAULT_SESSION_ID, false)`.

**Veille inter-sessions.** Le démarrage paresseux règle déjà l'essentiel de la mémoire, et la limite de 6 onglets vivants reste active. Je porterais `DEFAULT_SESSION_SLEEP_SECS` de 30 à 180 s. La vraie protection, ne pas endormir une page qui lit un son ou génère un média, demande un signal que l'hôte ne transmet pas : à traiter à part.

## 5. Meilleures améliorations complémentaires

1. **Rail rempli tout de suite.** Afficher `startup_pages` en veille dès la lecture du fichier, sans attendre Chromium. L'attente ressentie baisse plus qu'avec tout autre réglage. Ces lignes restent non cliquables tant que `tabsLocked` est vrai.
2. **État « réveil en cours ».** Entre le clic et `Activated`, rien ne change à l'écran, ce qui pousse à recliquer. Remplacer `☾` par un indicateur d'attente.
3. **Compteur discret** par session : « 6 · 1 chargé », dans l'infobulle seulement.
4. **Clic strict, jamais au survol.** Parcourir le rail suffirait à relancer 20 pages et à contacter les sites de plusieurs comptes.
5. **Icônes des dormants.** Sans cache sur disque, ils affichent une lettre. À reporter : le titre suffit pour commencer.

## 6. Plan d'implémentation recommandé & tableau décisionnel

**Lot P0 — Fiabiliser la veille existante (utile seul, sans changement de protocole)**
- `host.rs` : réveil sûr, fermeture sûre, limite calculée sur `page_order.len()`, adresse jamais vidée, Ctrl+Tab par session.
- `embed.rs` : `target_id = None` et adresse conservée. `flow_browser.rs` : écarter une page non restaurable au lieu d'effacer la sauvegarde.
- `host.rs` pèse 170 Ko pour un plafond de 200 Ko dans les plans de lots : mettre les décisions pures dans un nouveau `page_lifecycle.rs`, testable sans CEF.

**Lot P1 — Format et session par défaut (Desktop et interface)**
- `browser_tabs.rs` v3, constructeur commun dans `page_recovery.rs`, session de démarrage, suppression vers `default`, favoris, libellés.

**Lot P2 — Démarrage paresseux (protocole 14)**
- `protocol.rs`, `host.rs`, `session_worker.rs`, `embed.rs`, `StartupPage`.
- Valeurs 13 écrites en dur : `protocol.rs:280`, `embed.rs:1967`, `engine_tests.rs:27`, `Build-DesktopPackage.ps1:95` et 101.
- **Déjà en retard :** `agent-control/core.mjs:100` n’accepte pas un runtime 13 ; à aligner sur 14.
- Livrer le Desktop et le runtime **ensemble** : la version du protocole est vérifiée des deux côtés.

**Tests à ajouter**
- Hôte : double réveil → une seule création ; réveil puis détachement → une page détachée ; fermeture près d'un dormant → pas d'accueil ; plan `active_index = 3` sur 7 → une création, ordre intact ; identifiants réservés distincts.
- Desktop : v1 et v2 lus, v3 aller-retour ; titre trop long tronqué ; titre seul modifié → pas d'écriture immédiate ; sonde en arrière-plan → `load: true` ; adresse vide → jamais les favoris ; session orpheline → autres onglets conservés.
- Essai réel : 7 onglets sur 3 sessions, compter les cibles CDP au démarrage (attendu : 1), puis `↗` sur une session non visitée, suppression de la session active et passage en mode capture.

| Brique | Verdict |
| :--- | :--- |
| Démarrer sur la dernière session | **Feu vert**, avec le repli de `active_session_id()` |
| Préférence SQLite de session | **À rejeter** : seconde source de vérité inutile |
| `Principal · Tous` | **À ajuster** : renommée, en bas, jamais par défaut |
| Titres dans le fichier | **Feu vert** en v3, écritures espacées |
| Dernier onglet par session | **Feu vert**, marqueur par page |
| Option A (identifiants virtuels) | **À rejeter** |
| Option B sans changement de protocole | **À rejeter** |
| Option B, protocole 14, champ `load` | **Feu vert, après P0** |
| Corrections de la veille (P0) | **Feu vert, en premier** |
| Veille inter-sessions à 30 s dès le départ | **À ajuster** : 180 s |
| Réveil au survol | **À rejeter** |
| Icônes sur disque, réutilisation des dormants par les agents | **À reporter** |

**Si un seul point doit être retenu :** livrer P2 sans P0 remplacerait un démarrage lent par des pages en double et des onglets Google parasites.
