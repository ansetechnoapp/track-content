# Lots B0 à B4 — rapport local consolidé

- **Date :** 26 décembre 2026
- **Base :** `main` @ `9a5763b2`, bundle Cloud `tc_v1.198.0_browser_ux_lots_b0_to_b4.zip`
- **Destinataire :** audit Cloud final
- **Commit :** aucun. Le commit d’hygiène demandé par `LOT-B0-SPEC.md` n’a pas été fait, faute de demande de commit.

Chaque constat est marqué **[observé]** (vu dans une vraie fenêtre ou une sortie de commande), **[lu]** (déduit du code) ou **[calculé]**.

## 1. Résultat

Les cinq lots sont raccordés et fonctionnent dans une vraie fenêtre WebView2 + CEF : capture en un clic, import, icônes de site, raccourcis, menus au-dessus de la page.

La revue a relevé 32 défauts : 25 dans le code livré ou ses raccordements, 7 antérieurs aux lots. Tous sont corrigés, sauf les points de la section 7.

## 2. Validations

| Contrôle | Résultat exact |
|---|---|
| `pnpm check` | 437 fichiers, **0 erreur**, 3 avertissements dans des fichiers non touchés (`GovernanceDecisionInbox`, `FrameDesignCanvasStage`, `CreatorsRadarManageDrawer`) |
| `pnpm build` | **réussi**, 132 fichiers, 2 804,1 Ko, entrée 85,3 Ko |
| `cargo clippy --bins --tests -- -D warnings` | **0 avertissement, 0 erreur**; même résultat avec `--workspace` |
| `cargo test --workspace --bins --tests` | **0 échec** : 299 (`tc_agent_cli`), 124 + 1 ignoré (`tc_core`), 1 226 (`tc_studio`), 381 + 2 ignorés (Desktop, exécutés pour ses deux binaires), 7 (`no_unprotected_commands`) |
| `browser-runtime` : tests | **51 réussis, 0 échec** |
| `browser-runtime` : clippy `-D warnings`, toutes cibles | **0 avertissement, 0 erreur** |
| `browser-runtime` : build | **réussi**, installé dans `runtime/cef/154.0.34`, manifeste au protocole 11 |
| `Invoke-MaintenanceGate.ps1` (sans `-Jobs`, 8 cœurs) | **PASS 6/6**, 0 FAIL, 0 WARN, 1 020,8 s, rapport daté du 26 décembre 2026 à 02:52 |

Les 3 tests ignorés l’étaient déjà : ils demandent une base ou un dossier fournis à la main. La porte a tourné avec un dossier de données isolé.

Après la porte, une seule source a changé : un import de test dans `browser-runtime/src/host.rs`. Les tests, clippy et le build du moteur ci-dessus sont postérieurs à ce changement.

## 3. Défauts trouvés et corrections

### 3.1 Interface (B1, B2, B4)

| # | Défaut du code livré | Correction |
|---|---|---|
| 1 | `failedCount` lu alors que Rust envoie `failed_count` : un import partiel s’affichait comme réussi **[lu]** | champs alignés, textes distincts pour partiel et échoué |
| 2 | « Reprendre » relançait un import neuf au lieu de vérifier l’import en attente **[lu]** | appel de `browser.media.reverify` |
| 3 | B4 sans effet : tout menu ouvert demandait encore le masquage complet **[observé]** | seules les vraies modales masquent la page |
| 4 | Rectangles d’occlusion lus une seule fois, plusieurs surfaces oubliées **[lu]** | `lib/viewportOcclusion.ts`, suivi par `MutationObserver` |
| 5 | Une icône en échec bloquait toutes les suivantes; cache sans limite **[lu]** | 3 essais par icône, cache borné |
| 6 | Géométrie jamais renvoyée après un échec RPC **[lu]** | signature effacée en cas d’échec |
| 7 | Clic du milieu sur un onglet : défilement automatique de WebView2 **[lu]** | comportement par défaut annulé |
| 8 | Sélection en pause sans bouton pour la reprendre **[lu]** | bouton « Continuer » |
| 9 | État mort laissé dans `browser.svelte.ts` **[lu]** | supprimé |
| 10 | `Échap` fermait le rail avant le menu; verrou silencieux; notification ancrée sur le rail **[lu]** | ordre corrigé, message affiché, ancrage retiré |
| 11 | `openProjectMedia` attendu mais jamais envoyé : compteur `Médias` figé **[lu]** | signal d’import, compteur vérifié en direct (0 → 2) |
| 12 | Erreurs RPC avalées **[lu]** | notification |
| 13 | **Page masquée sans fin au retour du dock**, 1 fois sur 2 mesurée **[observé]** | un seul propriétaire de la vue, un seul envoi à la fois; 8 passages sur 8 ensuite |
| 14 | Bandeau d’import impossible à fermer, boutons de 22 px **[observé]** | bouton « Fermer », boutons de 24 px |
| 15 | Bandeau d’erreur préfixé par le nom technique `browser ·` **[observé]** | préfixe retiré |
| 16 | Maquettes : émojis, couleurs d’accent et du thème sombre hors `tokens.css` **[observé]** | corrigées, 7 PNG régénérés |

### 3.2 Hôte Rust (B1, B4)

| # | Défaut | Correction |
|---|---|---|
| 17 | `capture_actions.rs` appelait des méthodes inexistantes, donc ne pouvait pas compiler **[lu]** | réécrit, 16 tests |
| 18 | Pas d’import différé sans projet, pas d’annulation, dossier d’import mal borné **[lu]** | ajoutés |
| 19 | La lecture de l’état consommait les signaux : le premier lecteur les faisait perdre aux autres **[lu]** | compteurs croissants, `browser_snapshot(&self)` en lecture seule |
| 20 | Titre, adresse et nombre de sélections changés sans être poussés à l’interface **[lu]** | envoi à chaque changement visible |
| 21 | Au-delà de 8 surfaces, l’occlusion oubliait les suivantes **[lu]** | masquage complet au-delà de 8 ou de 75 % de couverture |

### 3.3 Moteur CEF (B3)

| # | Défaut | Correction |
|---|---|---|
| 22 | `favicons.rs` ne pouvait pas compiler (dépendance `base64` absente) et sa limite était sous la taille maximale possible **[lu]** | encodage local, limite 4 350 octets, 5 tests |
| 23 | Raccordement : aucune icône reçue. `CefStringList::clone()` rend une liste vide, et 32 DIP produisent un PNG de 64 px, refusé **[observé]** | liste prise sans copie, demande de 16 DIP |
| 24 | **`+` et `Ctrl+T` refusés pendant une session de capture** : « Adresse de page refusée par le routeur CEF » **[observé]** | page vierge autorisée à la création, test ajouté |
| 25 | Garde de version oublié dans `Build-DesktopPackage.ps1` **[lu]** | les quatre gardes passent à 11 |

### 3.4 Défauts antérieurs aux lots, corrigés au passage

| # | Défaut | Correction |
|---|---|---|
| 26 | Toute erreur utilisateur remplaçait la page par « La session navigateur s’est interrompue » **[observé]** | erreur affichée dans le bandeau, page conservée |
| 27 | Un refus du moteur (`Event::Error`) était traité comme une panne de session **[lu]** | nouvel événement `Notice` |
| 28 | Relance manuelle des téléchargements perdue lors du retrait d’egui **[lu]** | rétablie |
| 29 | « Réessayer » muet quand des pages existaient **[lu]** | message ou action réelle |
| 30 | `browser.surface.select` accepté mais jamais traité **[lu]** | retiré |
| 31 | `browser-runtime/build.mjs` bridait le processeur, contrairement à la règle du dépôt **[lu]** | tous les cœurs |
| 32 | **Pont UI : réponse HTTP parfois annulée par Windows** (`os error 10054`). `api_media_returns_no_cache_etag_and_304…` échouait déjà 5 fois sur 6 avec un binaire antérieur **[observé]** | fermeture ordonnée du socket; 6 passages sur 6 ensuite |

## 4. Revue visuelle réelle

Fenêtre WebView2 + CEF, 96 DPI, données isolées, page locale de test. Exécutable et interface identiques octet pour octet aux fichiers livrés. Captures : `design/native-desktop-mockups/browser-ux-2026-12-26/after/`.

| Vue | 1360 × 860 clair | 1360 × 860 sombre | 980 × 680 clair | 980 × 680 sombre |
|---|---|---|---|---|
| Navigation | conforme | conforme | conforme | conforme |
| Tiroir Sessions | conforme | conforme | conforme | conforme |
| Favoris | conforme | conforme | conforme | conforme |
| Rail 48 px | conforme | conforme | conforme | conforme |

Sur ces 16 vues, la mesure donne 0 pixel de débordement et aucun bouton visible sous 24 × 24 px. Les 16 images ont aussi été relues à l’œil.

Parcours observés :

- **Capture :** un seul clic, sélecteur actif en 6 à 8 s (Chromium est relancé). À 980 px, `Médias`, `● 2`, `Importer (2)` et `×` tiennent dans la barre.
- **Import :** 2 images sur 2 enregistrées dans un hub isolé, puis visibles dans le hub média du Studio.
- **Import impossible :** message dans le bandeau, sélection conservée, nouvel essai réussi.
- **Raccourcis dans la page :** `Ctrl+T` et `Ctrl+W` agissent; pendant la sélection ils sont refusés avec un message.
- **Menu et notification :** dessinés au-dessus de la page, qui reste visible. Le découpage natif est confirmé par test de position sous le menu.
- **Dock :** clair et sombre, 8 passages écran ↔ dock sans page masquée.
- **Rail replié :** conservé après redémarrage.
- **Icônes :** affichées pour la page locale et pour `google.com`.

## 5. Baseline et maquettes (B0)

19 captures baseline, 7 PNG de maquettes et 24 captures finales se trouvent dans `design/native-desktop-mockups/browser-ux-2026-12-26/`, avec leur `README.md`. Les PNG sont ignorés par Git. La baseline montre encore le `Tabstrip`, car son masquage n’était pas dans le commit de départ.

## 6. Écarts assumés par rapport aux specs

- `Notice` et `SetCaptureLock` s’ajoutent au protocole prévu. Sans eux, un refus passait pour une panne et le moteur ignorait le verrou.
- `favicons.rs`, `capture_actions.rs` et `browser_occlusion.rs` ont été réécrits, pas seulement branchés.
- La notification n’est plus ancrée sur le rail : l’occlusion partielle rend ce contournement inutile.
- « Nouvelle session » est un `+` dans l’en-tête du tiroir, alors que la maquette montre une ligne en pointillés.
- Le pont UI (défaut 32) est hors du périmètre des lots, mais il faisait échouer la suite de tests.

## 7. Points ouverts et non observés

- **Un démarrage raté, non reproduit.** Juste après un remplacement du moteur, Chromium s’est fermé avant sa connexion. « Réessayer » a suffi. Les redémarrages suivants ont tous réussi. Cause inconnue.
- **Premier démarrage lent.** Jusqu’à 26 s après une copie neuve du moteur, 8 à 10 s ensuite.
- **Raccourcis.** Les touches ont été envoyées à la page par le protocole de débogage, pas par un clavier physique. Dans une session sans capture, `Ctrl+T` passe par le même code, mais n’a pas été observé.
- **Non testés en vrai :** Google Flow, compte connecté, double authentification, page détachée, import sans projet, import partiel, écran à plus de 100 %, lecteur d’écran.
- **Thème sombre :** la barre d’adresse de Chromium reste claire, comme avant.
- **Favoris d’un profil neuf :** le message dit « ouvre le Navigateur » alors qu’il est déjà ouvert. Texte antérieur aux lots, laissé tel quel.
- **`Workspace.last_error`** n’est affiché nulle part dans l’interface v2 **[lu]**. Laissé tel quel.
- **Ancien exécutable :** tout bundle Desktop publié avant ce lot garde son propre moteur au protocole 10. Aucun nouveau bundle n’a été publié. `target/debug/track-content-desktop.exe` est à jour.

## 8. Règles du dépôt

- **Fichiers protégés :** aucun modifié, vérifié par `git diff --name-only HEAD`, `browser-runtime/Cargo.toml` et `Cargo.lock` compris.
- **Motifs interdits :** aucun `#[allow(dead_code)]` ni `Command::new` ajouté, vérifié sur le diff. Le test `no_unprotected_commands` passe.
- **Tailles :** 0 fichier Rust au-dessus de 200 Ko, 0 fichier UI v2 au-dessus de 45 Ko.
- **Index Git :** des fichiers y étaient déjà préparés avant ce travail (`Tabstrip.svelte`, un ancien `dist/`, le brief). Il faut réindexer `dist/` avant tout commit, sinon l’ancien build partirait.

## 9. Fichiers créés ou modifiés

Tailles en octets sur disque. `dist/` : 133 fichiers, 2 871 375 octets.

| Fichier | État | Octets |
|---|---|---:|
| `design/native-desktop-mockups/browser-ux-2026-12-26/README.md` | nouveau | 6 132 |
| `agent-control/core.mjs` | modifié | 15 760 |
| `browser-runtime/build.mjs` | modifié | 12 464 |
| `browser-runtime/src/favicons.rs` | nouveau | 7 508 |
| `browser-runtime/src/host.rs` | modifié | 156 753 |
| `browser-runtime/src/lib.rs` | modifié | 869 |
| `browser-runtime/src/native_commands.rs` | modifié | 8 594 |
| `browser-runtime/src/protocol.rs` | modifié | 20 284 |
| `docs/browser-ux-evolution/MASTER-PLAN.md` | nouveau | 6 605 |
| `docs/browser-ux-evolution/mockups/browser-ux-mockups.html` | nouveau | 17 204 |
| `docs/interface-ui-ux-reference.md` | modifié | 800 867 |
| `docs/maintenance-gate-report.md` | modifié | 2 513 |
| `docs/sites-integration.md` | modifié | 87 740 |
| `packaging/Build-AgentUpdate.mjs` | modifié | 10 155 |
| `packaging/Build-DesktopPackage.ps1` | modifié | 35 074 |
| `resources/ui-v2/src/App.svelte` | modifié | 20 431 |
| `resources/ui-v2/src/components/Titlebar.svelte` | modifié | 26 995 |
| `resources/ui-v2/src/components/browser/NavigatorActions.svelte` | nouveau | 5 504 |
| `resources/ui-v2/src/components/browser/NavigatorRail.svelte` | modifié | 17 507 |
| `resources/ui-v2/src/components/browser/NavigatorSessionsDrawer.svelte` | nouveau | 7 553 |
| `resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` | modifié | 14 821 |
| `resources/ui-v2/src/lib/browser.svelte.ts` | modifié | 10 459 |
| `resources/ui-v2/src/lib/navigatorActions.svelte.ts` | nouveau | 5 438 |
| `resources/ui-v2/src/lib/types.ts` | modifié | 33 777 |
| `resources/ui-v2/src/lib/viewportOcclusion.ts` | nouveau | 2 070 |
| `resources/ui-v2/src/styles/navigator-workspace.css` | modifié | 21 433 |
| `resources/ui-v2/src/styles/shell-overhaul.css` | modifié | 7 495 |
| `src/editing_studio/native_export/engine_tests.rs` | modifié | 1 886 |
| `src/sites.rs` | modifié | 55 318 |
| `src/sites/flow_browser.rs` | modifié | 139 801 |
| `src/sites/flow_browser/capture_actions.rs` | nouveau | 14 485 |
| `src/sites/flow_browser/capture_actions_tests.rs` | nouveau | 9 355 |
| `src/sites/flow_browser/controller.rs` | modifié | 65 255 |
| `src/sites/flow_browser/embed.rs` | modifié | 74 536 |
| `src/sites/flow_browser/lifecycle.rs` | modifié | 12 691 |
| `src/sites/flow_browser/media_import.rs` | modifié | 85 256 |
| `src/sites/flow_browser/native_downloads.rs` | modifié | 60 109 |
| `src/sites/flow_browser/page_recovery.rs` | modifié | 7 689 |
| `src/sites/media_helpers.rs` | modifié | 100 463 |
| `src/sites/rail_preference.rs` | nouveau | 4 745 |
| `src/ui_bridge/browser.rs` | modifié | 3 716 |
| `src/ui_bridge/handlers/browser_dispatch.rs` | modifié | 11 504 |
| `src/ui_bridge/mod.rs` | modifié | 56 817 |
| `src/ui_bridge/parity_contract_tests.rs` | modifié | 36 439 |
| `src/ui_v2/browser_occlusion.rs` | nouveau | 3 995 |
| `src/ui_v2/cef_compositor.rs` | modifié | 31 059 |
| `src/ui_v2/host_cef_slot.rs` | modifié | 12 600 |
| `src/ui_v2/mod.rs` | modifié | 29 664 |

« Nouveau » signifie absent de `9a5763b2`; plusieurs de ces fichiers viennent du bundle Cloud. Les specs, le brief, l’avis local, `docs/INDEX.md` et `Tabstrip.svelte` n’ont pas été modifiés pendant ce travail et ne sont pas listés.
