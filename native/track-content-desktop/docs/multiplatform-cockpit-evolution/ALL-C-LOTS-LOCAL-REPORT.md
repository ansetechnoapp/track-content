# Lots C1 → C2a → C3 → C2b — rapport local consolidé

- **Date :** 26 décembre 2026
- **Base :** `main` @ `e6a54107`, bundle Cloud `tc_v1.200.0_multiplatform_cockpit_lots_c1_to_c2b.zip`
- **Audit :** relu par l'agent Cloud, en deux passes : cinq correctifs, puis trois finitions (section 3.4)
- **Commit :** un seul commit local sur `main`, après accord de l'utilisateur; rien n'est envoyé sur GitHub

Ce rapport remplace la version du 26 décembre à 12 h 10. Celle-ci décrivait un premier câblage de C2a, C3 et C2b, fait par un autre agent à partir de mon lot C1 et de mon cœur analytique. J'ai relu ce câblage, puis je l'ai corrigé : plusieurs affirmations du premier rapport étaient fausses (section 3.2).

Chaque constat est marqué **[observé]** (vu dans une vraie fenêtre ou une sortie de commande), **[lu]** (déduit du code) ou **[calculé]**.

## 1. Résultat

Les quatre lots sont câblés, avec une seule montée de protocole (11 → 12) et une seule recompilation du moteur installé. La porte de maintenance est à **6/6 PASS, FAIL 0, WARN 0** sur le code final.

La revue a relevé 41 défauts, tous corrigés : 22 dans le code livré, 10 dans le premier câblage, 9 trouvés en utilisant le logiciel. Quatre de ces neuf étaient déjà dans `main`. L'audit du Cloud en a trouvé cinq de plus, puis demandé trois finitions (section 3.4).

Deux points restent à confirmer :

1. **Google n'a jamais répondu en vrai.** Aucun compte n'a été relié. La connexion, la synchronisation et les impressions sont testées avec des réponses types, pas avec Google.
2. **Les en-têtes des CSV TikTok Studio restent à confirmer.** Aucune source publique ne les donne. Un vrai export peut demander un libellé de plus.

## 2. Validations

| Contrôle | Résultat exact |
|---|---|
| `browser-runtime` : clippy `-D warnings`, toutes cibles | **0 avertissement, 0 erreur** |
| `browser-runtime` : tests | **59 réussis, 0 échec** |
| `browser-runtime` : build unique | installé dans `runtime/cef/154.0.34` à 10 h 46, `protocol_version` 12; empreintes des trois fichiers identiques au manifeste; aucune source du moteur changée depuis |
| `pnpm check` | 442 fichiers, **0 erreur**, 3 avertissements déjà dans `main` (`GovernanceDecisionInbox`, `FrameDesignCanvasStage`, `CreatorsRadarManageDrawer`) |
| `pnpm build` | **réussi**, 135 fichiers dont 134 dans `assets/`, 2 832,9 Ko, entrée 86,7 Ko |
| `Invoke-MaintenanceGate.ps1` (8 cœurs) | **PASS 6/6**, FAIL 0, WARN 0, rapport daté du 26 décembre 2026 à 15 h 36; relancée en entier après chaque passe d'audit |
| dont `cargo test --workspace --bins --tests` | **2 537 réussis, 0 échec** : 302 (`tc_agent_cli`), 132 + 1 ignoré (`tc_core`), 1 286 (`tc_studio`), 405 + 2 ignorés (Desktop, exécutés pour ses deux binaires), 7 (`no_unprotected_commands`) |
| `pnpm run desktop:e2e` | **38 contrôles sur 38** en 14 scénarios; tous les écrans et toutes les vues Studio s'ouvrent sans erreur |
| `cargo build --workspace --bins` | **réussi**, `track-content-desktop.exe` de 89 578 496 octets, 15 h 39 |
| Smoke tests CLI `--compact` | trois commandes, **code 0**, aucune sortie d'erreur; sur données isolées, puis sur les vraies données |

Les 3 tests ignorés l'étaient déjà dans `main` : ils demandent une base ou un dossier fournis à la main. La porte a tourné avec un dossier de données isolé. Aucun fichier source n'a changé après son lancement; seule la documentation a été complétée.

### Sorties exactes

**Moteur v12** — `cargo clippy --all-targets -- -D warnings`, puis `cargo test`

```text
Finished `release` profile [optimized] target(s) in 12.03s
test result: ok. 59 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
runtime.json : protocol_version 12 | cef 154.0.34 | startedAt 2026-12-26T09:45:34.528Z | completedAt 2026-12-26T09:46:45.579Z
track-content-browser.dll : 1 494 528 octets | sha256 745fe1d14e5885f2f8b72524c125e828734f35826598d0ecbf198c1f5a8bc38a (identique au manifeste)
```

**Interface** — `pnpm check`, puis `pnpm build`

```text
COMPLETED 442 FILES 0 ERRORS 3 WARNINGS 3 FILES_WITH_PROBLEMS
✓ built in 53.71s
```

**Porte de maintenance** — `packaging/Invoke-MaintenanceGate.ps1`, données isolées

```text
Cargo jobs: 8 (all 8 logical CPUs (max-performance default))
[PASS] 1. Workspace Hygiene -- No residual artifacts or non-ASCII .ps1 issues. (5,3s)
[PASS] 2. Modularity Budget -- Rust >200KB: 0 | Rust 100-200KB: 16 | UI v2 >45KB: 0 (0,7s)
[PASS] 3. Cargo Check -- 0 compile errors (--workspace --bins --tests), proven by the clippy pass. (0,0s)
[PASS] 4. Cargo Clippy (-D warnings) -- 0 Clippy warnings/errors (--workspace --bins --tests). (186,0s)
[PASS] 5. Cargo Test -- test result: ok. 302 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 46.00s | test result: ok. 132 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 59.91s | test result: ok. 1286 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 453.26s | test result: ok. 405 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 65.96s | test result: ok. 405 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 55.20s | test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 35.22s (960,8s)
[PASS] 6. UI v2 (pnpm check & build) -- 0 svelte-check errors, dist built (entry: 86,7 KB (limit 205 KB), largest: 179,9 KB, total: 2832,9 KB, 134 assets). (189,9s)
```

**Parcours de bout en bout** — `pnpm run desktop:e2e`, programme final, profil jetable

```text
ok 1 - ouvrir chaque écran et chaque vue Studio sans erreur
ok 2 - scénario 2 : la vidéo de la vue Frame suit la tête de lecture
ok 3 - scénario 3 : un push CLI ne change de chronologie que si on suit l’agent
ok 4 - scénario 4 : l’ordre des chronologies glissées survit au rechargement
ok 5 - scénario 5 : l’aperçu d’un clip Motion Craft s’affiche sans erreur
ok 6 - au repos, aucune vue Studio ne rappelle le même service en boucle
ok 7 - une relecture arrivée en retard n’efface pas un push CLI
ok 8 - e2e-ls-undo-unified : Ctrl+Z dans la scène puis Ctrl+Y dans la timeline
ok 9 - e2e-ls-zorder-native-above : un texte posé au-dessus d’une scène reste cliquable
ok 10 - e2e-reveal-in-timeline-xy : une sélection hors champ ramène le clip à l’écran
ok 11 - e2e-agent-control-7-fixes : le pilotage agent produit l’effet demandé
ok 12 - e2e-revision-monotonic-and-pointercancel : un geste coupé ne bloque rien, un retard n’écrase rien
ok 13 - e2e-hover-zero-rpc : survoler les clips n’appelle jamais le moteur
ok 14 - e2e-timeline-nle-overview-empty-and-atomic-undo : minimap, pistes vides et suppression multi-clips en 1 Undo
# tests 38
# pass 38
# fail 0
# cancelled 0
# skipped 0
```

**`analytics pulse`** — vraies données, 984 octets sur 1 400 autorisés. Identifiants et noms de chaînes masqués ici.

```json
{"activeChannelId":"<chaîne 1>","channels":[{"alerts":["no_cef_session"],"authState":"not_connected","id":"<chaîne 1>","name":"<nom masqué>","platform":"youtube"},{"alerts":["no_cef_session"],"authState":"not_connected","id":"<chaîne 2>","name":"<nom masqué>","platform":"youtube"},{"alerts":["no_cef_session"],"authState":"not_connected","id":"<chaîne 3>","name":"<nom masqué>","platform":"youtube"},{"alerts":["no_cef_session"],"authState":"not_connected","id":"<chaîne 4>","name":"<nom masqué>","platform":"youtube"},{"alerts":["no_cef_session"],"authState":"not_connected","id":"<chaîne 5>","name":"<nom masqué>","platform":"youtube"}],"recipes":["yt_realtime_h6","yt_thumbnail_ab","tiktok_studio_overview","tiktok_studio_export_assist"],"schemaVersion":1}
```

**`agent schema analytics-pulse-response.v1`**

```json
{"filename":"analytics-pulse-response.v1.schema.json","id":"analytics-pulse-response.v1","schema":{"$schema":"https://json-schema.org/draft/2020-12/schema","additionalProperties":false,"properties":{"activeChannelId":{"type":["string","null"]},"channels":{"items":{"additionalProperties":false,"properties":{"alerts":{"items":{"type":"string"},"type":"array"},"apvPct":{"type":["number","null"]},"authState":{"type":"string"},"cefSession":{"type":["string","null"]},"ctrPct":{"type":["number","null"]},"externalId":{"type":["string","null"]},"id":{"type":"string"},"name":{"type":"string"},"platform":{"enum":["youtube","tiktok"],"type":"string"},"views28d":{"type":["integer","null"]}},"required":["id","name","platform","authState","alerts"],"type":"object"},"type":"array"},"omittedChannels":{"minimum":1,"type":"integer"},"recipes":{"items":{"type":"string"},"type":"array"},"schemaVersion":{"const":1,"type":"integer"}},"required":["schemaVersion","activeChannelId","channels","recipes"],"title":"AnalyticsPulseResponseV1","type":"object"},"schema_version":1}
```

**`agent search "analytics retention tiktok"`** — 18 résultats; les six commandes `analytics` sortent en tête, avec leur score :

```text
545  cli.analytics.import_tiktok_csv
380  cli.analytics.post_mortem
380  cli.analytics.sync_youtube
330  cli.analytics.probe
315  cli.analytics.pulse
315  cli.analytics.reporting_sync
```

## 3. Défauts trouvés et corrections

### 3.1 Code livré par le Cloud

Chaque ligne a été revérifiée dans les fichiers tels qu'ils ont été livrés.

| # | Lot | Défaut | Correction |
|---|---|---|---|
| 1 | C2a | **Écart de signature :** `build_pkce_authorize_url_for_scope` appelé avec 6 arguments dans le désordre au lieu de 7, donc impossible à compiler. Il manquait aussi `access_type=offline` : sans jeton de renouvellement, la connexion ne tenait pas **[lu]** | appel réécrit, `access_type=offline` et `prompt=consent` |
| 2 | C2a | Un refus 401 de l'API Google n'était pas reconnu, donc jamais signalé « à reconnecter » **[lu]** | corps de l'erreur analysé, `google_api.rs` |
| 3 | C2a | `source_kind` dans la clé primaire : une même vidéo occupait plusieurs lignes **[lu]** | une ligne par vidéo, complétée sans rien effacer |
| 4 | C2a | `pulse` ne gardait que les six premières chaînes, sans la chaîne active si elle venait après. Son plafond de 1 400 octets n'était pas appliqué **[lu]** | chaîne active toujours gardée, autres comptées dans `omittedChannels` |
| 5 | C2a, C3 | Mesure absente enregistrée à 0 **[lu]** | valeur inconnue, affichée « — » |
| 6 | C2a | Courbe demandée avec un tri que Google ne documente pas; identifiant de vidéo placé tel quel dans l'adresse **[lu]** | tri retiré, identifiant contrôlé |
| 7 | C2a | Tenue de l'accroche lue au point le plus proche, et à 30 s même pour une vidéo de 20 s **[lu]** | valeur interpolée, 3 s pour une vidéo courte |
| 8 | C3 | CSV découpé ligne par ligne : une légende contenant un retour à la ligne cassait la ligne **[lu]** | lecture du texte d'un bloc, `csv_table.rs` |
| 9 | C3 | Une ligne sans lien devenait une fausse vidéo `tiktok_row_N` **[lu]** | ligne ignorée et comptée dans `skippedRows` |
| 10 | C3 | L'en-tête « profile views » était pris pour « views » **[lu]** | en-tête exact ou expression entière |
| 11 | C3 | `12.5K` lu 125 et `1234.0` lu 12 340 **[lu]** | lecture des nombres français et anglais |
| 12 | C3 | Unité des pourcentages devinée case par case : « 0.5 » devenait 50 % **[lu]** | unité décidée pour toute la colonne |
| 13 | C3 | Taux « vue en entier » enregistré comme part regardée; moyennes non pondérées par les vues **[lu]** | deux champs distincts, moyennes pondérées |
| 14 | C3 | Totaux depuis la publication présentés comme « 28 jours » **[lu]** | période absente, libellé « Vues importées » |
| 15 | C3 | Sonde : états du navigateur écrits en dur (`false`, `None`); identifiants placés tels quels dans l'adresse et le nom du fichier **[lu]** | états réels, noms contrôlés |
| 16 | C2b | Chaque fichier d'un jour remplaçait les impressions du précédent **[lu]** | table `analytics_reach_daily`, cumul à la lecture |
| 17 | C2b | Une seule page de rapports lue; un fichier corrigé par Google n'était pas distingué de l'ancien **[lu]** | pagination, fichier le plus récent retenu pour chaque jour |
| 18 | C2b | Jeton envoyé à l'adresse reçue, sans contrôle **[lu]** | hôte `*.googleapis.com` en HTTPS exigé |
| 19 | C2b | Unité du CTR devinée ligne par ligne **[lu]** | décidée pour le fichier entier |
| 20 | C2b | Titre, auteur et vignette attendus de TikTok, qui ne les documente plus; auteur inventé « @tiktok » **[lu]** | auteur lu dans l'adresse, titre facultatif saisi |
| 21 | C1 | Touche maintenue : bascule en boucle. `AltGr` signalé par son seul drapeau non filtré **[lu]** | premier appui seulement, drapeau `AltGr` contrôlé |
| 22 | C1 | Thème « auto » : fond de page toujours sombre **[lu]** | thème de Windows suivi, `ui_v2/appearance.rs` |

Les tests livrés ont été gardés dans leur intention et complétés. Le code passe de 2 034 à 2 128 fonctions `#[test]`, soit **94 de plus et aucune retirée** **[calculé]**.

### 3.2 Premier câblage de C2a, C3 et C2b

| # | Affirmation ou défaut | Réalité et correction |
|---|---|---|
| 23 | « `--session` fail-closed » | La commande lisait des champs que le programme ne publiait pas. Elle attendait jusqu'à 90 s et ne trouvait aucune page **[lu]**. Le programme publie maintenant `pages[].targetId`; sans page de la session, refus immédiat |
| 24 | « Sonde reliée aux états live » | Une lecture impossible comptait comme « tout va bien » **[lu]**. Refus `browser_state_unknown` |
| 25 | « Ouvrir dans CEF » | Appel d'une route inexistante, `browser.open_url_in_session` **[lu]**. Remplacée par `browser.page.open_in_session` |
| 26 | « 100 % variables CSS » | `--bg-input` n'existe pas dans `tokens.css` **[lu]**. Remplacée |
| 27 | Style du pilier copié dans le sujet à la création **[lu]** | hérité au lancement : sujet, puis pilier, puis rotation |
| 28 | Fin de l'accord Google perdue en quittant l'écran **[lu]** | suivie par le store global |
| 29 | Ruban de rétention dessiné par-dessus la première piste, comme le prévoyait la spec **[lu]** | pistes décalées de 52 px |
| 30 | Références TikTok comptées comme des vidéos YouTube : 0 vue, ratio 0, paliers, classements, synchronisation **[lu]** | exclues de ces calculs, avec leur propre carte |
| 31 | Une même vidéo publiée pouvait être reliée à deux sujets **[lu]** | refus `published_video_already_linked` |
| 32 | Aucune synchronisation YouTube depuis la CLI; options inconnues acceptées en silence **[lu]** | `analytics sync-youtube`, options contrôlées |

### 3.3 Défauts trouvés en utilisant le logiciel

Les quatre premiers sont aussi dans `main`. Ils bloquaient les parcours de C2a et C3, donc je les ai corrigés.

| # | Défaut | Correction |
|---|---|---|
| 33 | Tout refus du logiciel devenait « La commande navigateur Desktop a échoué » côté agent, sans la raison **[observé]** | texte d'origine transmis |
| 34 | `--session` depuis un navigateur utilisé à la main se refusait lui-même, car le redémarrage verrouille les onglets **[observé]** | la page demandée rejoint les onglets à rouvrir |
| 35 | Une page demandée pendant le démarrage arrêtait tout le navigateur (« Index de restauration CEF dupliqué ») **[observé]** | attente courte, puis nouvel essai automatique |
| 36 | **Onglets enregistrés perdus** (3 → 1) quand une page était demandée avant la première ouverture du Navigateur **[observé]** | onglets relus d'abord, page ajoutée après eux |
| 37 | Après un redémarrage, un ancien onglet de la session pouvait être pris pour la page demandée **[observé]** | anciens numéros exclus |
| 38 | Cadre noir quand TikTok limite son lecteur (HTTP 429) **[observé]** | raison affichée et bouton « Réessayer » |
| 39 | Sonde devant la page de connexion TikTok : « une capture ou un import est actif » **[observé]** | la connexion est annoncée en premier |
| 40 | Messages « connexion Google » même devant une page TikTok **[lu]** | texte valable pour les deux |
| 41 | Un sujet de 45 s affiché « 1 min » **[lu]** | secondes affichées sous 90 s |

### 3.4 Post-audit Cloud (5 correctifs et 3 finitions)

**Première passe.** L'audit du Cloud a relevé cinq points. Chacun a été rejoué sur l'ancienne version, puis sur la nouvelle, dans un profil jetable.

| # | Défaut | Avant | Après |
|---|---|---|---|
| 42 | **Vidéo supprimée** dans un rapport d'impressions | une ligne sans `video_id` faisait échouer toute la lecture (`invalid_reach_csv`) **[observé]** | ligne comptée dans le total de la chaîne, jamais comme une vidéo; plusieurs lignes du même jour s'additionnent. Une ligne vraiment malformée reste refusée **[observé par test]** |
| 43 | **Compte verrouillé** | l'import CSV écrivait; les deux synchronisations et la demande d'accord Google passaient le verrou **[observé]** | `account_locked` avant tout fichier, réseau ou écriture, pour les deux synchronisations, l'import, l'accord Google et la sonde. Les lectures restent permises **[observé]** |
| 44 | **Isolation des comptes** | un compte lisait la vidéo d'un autre à partir de son projet; `--channel` était ignoré par `post-mortem` **[observé]** | seul le compte actif est lu; `--channel` et `channelId` filtrent vraiment **[observé]** |
| 45 | **Clic dans le ruban de rétention** | la sélection s'effaçait et un lasso démarrait **[observé]** | la sélection reste, aucun lasso **[observé]** |
| 46 | **Sonde au démarrage** | l'interface la refusait à tort (`browser_state_unknown`) pendant les 3 à 4 premières secondes **[observé]** | l'état de départ dit que rien ne tourne **[observé]**. La commande agent n'était pas touchée |

**Différences avec les consignes de l'audit :**

- **42 — lignes gardées, pas ignorées.** Google laisse ces lignes [pour préserver le total de la chaîne](https://developers.google.com/youtube/reporting/v1/reports). Les ignorer aurait baissé les impressions et faussé le CTR. Google précise aussi que ses rapports ne contiennent pas de ligne de total : rien n'est compté deux fois.
- **43 — sonde ajoutée.** Elle écrit un plan et un journal, l'audit ne la citait pas. `disconnect` refusait déjà un compte verrouillé, par la fiche de chaîne; il le vérifie maintenant aussi en tête.
- **43 — verrou lu avec la chaîne.** `ChannelScope` porte l'état du verrou, lu en même temps que le compte. `ensure_unlocked()` se teste donc sans ouvrir de vraie base.
- **45 — clic droit inchangé.** Il n'effaçait rien, et il doit continuer à bloquer le menu du navigateur.
- **Chaîne YouTube sans vidéo : ce n'était pas un défaut.** Une liste vide ne déclenchait déjà aucun appel. Un test le garantit maintenant, et `pull_videos()` le dit explicitement.

Cinq tests ajoutés à cette passe : `deleted_videos_stay_in_the_channel_total_without_becoming_a_video`, `a_published_video_is_read_only_from_its_account_and_requested_channel`, `a_locked_account_refuses_every_write_before_any_file_or_network`, `a_channel_without_video_asks_google_nothing`, `a_browser_never_opened_is_known_to_be_free`. Le clic dans le ruban a été vérifié à la souris dans l'interface; il n'a pas de test automatique.

**Seconde passe — finitions.**

| # | Finition | Résultat |
|---|---|---|
| 47 | Import de l'export quotidien « Vue d'ensemble » | le message « CSV importé : 0 vidéo. » devient « Vue d'ensemble TikTok importée. » **[observé]**, réponse d'import simulée |
| 48 | « Ouvrir dans le Navigateur » depuis le lecteur | ouvre la vidéo dans la session de la chaîne si elle existe encore, sinon dans la session courante **[observé]**, liste des sessions simulée |
| 49 | Chaîne reliée ensuite à un autre compte YouTube | les 28 jours, l'échelle du CTR, les vidéos et les compteurs ne lisent que le compte relié **[observé par test]** |

**49 — filtre appliqué à tout le calcul.** Limité à l'échelle du CTR, comme demandé, il créait un défaut : avant le premier rapport du nouveau compte, un CTR de 5,2 % d'une ancienne vidéo serait devenu 520 %. Les anciennes vidéos gardent maintenant leurs chiffres. Test ajouté : `another_youtube_account_never_mixes_with_the_previous_one`.

Contrepartie : l'échelle du CTR se déduit des seuls fichiers du compte relié. Si Google livre des pourcentages et que toutes les valeurs du nouveau compte sont à 1 ou moins, elles seront lues comme des rapports. C'est la limite déjà décrite en section 7.

Vérifié aussi : `ChannelOAuthAttempt::begin` et `disconnect` appellent `scope.ensure_unlocked()` avant tout le reste.

## 4. Vérification en vrai

### 4.1 Vraie fenêtre WebView2 et moteur v12

Fenêtre isolée : données, projets et sessions fictifs, 1360 × 860. Tout ce qui suit est **[observé]**.

- **Moteur :** le programme et le moteur se reconnaissent en version 12. L'ancien verrou de profil v11 est nettoyé au premier démarrage.
- **Raccourcis dans la page :** `Ctrl+K` ouvre la palette, sauf dans un champ de saisie. `Ctrl+Maj+E` revient au Studio. `Ctrl+Maj+B` bascule le rail une seule fois, même maintenu. `AltGr` arrive à la page.
- **Thème :** la page reçoit clair ou sombre sans rechargement.
- **Panneau latéral :** pendant le glissement, la page reste à 536 px et ne reçoit aucun redimensionnement; au relâchement, elle passe à 736 px.
- **Onglets :** quatre onglets enregistrés et une page demandée donnent cinq onglets, chacun dans sa session. Même résultat avec neuf onglets et un clic sur « Ouvrir dans la session … ».
- **Sonde en arrière-plan :** refusée en 0,5 s quand le Navigateur est utilisé à la main (`MANUAL_SESSION_ACTIVE`), sans rien déplacer. Acceptée ensuite en 2,1 s, sans changer l'onglet affiché.
- **`--session` :** capture d'écran et capture d'un élément prises dans la bonne session; session inconnue refusée en 0,25 s (`SESSION_NOT_FOUND`).
- **Connexion TikTok :** page de connexion reconnue (`tiktok_login`), sonde arrêtée, onglets conservés.
- **Fiche de chaîne :** plateforme, compte public et session enregistrés; une nouvelle chaîne TikTok propose 9:16 et 60 s.

### 4.2 Interface seule, profil jetable

- **Parcours TikTok complet :** import du CSV, lien des vidéos, courbe sur la timeline, pastille « À revoir » et alerte dans `channel_plan.summary`, avec les vraies commandes.
- **États YouTube :** connecté, chiffres absents, accord attendu, à reconnecter, synchronisation partielle. La réponse reçue par la page était simulée; le programme et sa base ne changeaient pas.
- **Thèmes :** clair et sombre pour l'audience, le lien publié, la courbe et l'épinglage. Aucune erreur d'interface, 0 pixel de débordement à 1360 px pour l'audience.
- **Captures :** 31 images dans `design/native-desktop-mockups/multiplatform-cockpit-2026-12-26/after/`, comparées aux maquettes dans le `README.md` voisin. Les PNG sont ignorés par Git. Ces maquettes n'ont pas encore été approuvées.

## 5. Exigences des spécifications et emplacement dans le code

| Exigence | Emplacement |
|---|---|
| **C1** — protocole 12 et ses gardes | `browser-runtime/src/protocol.rs`, `Build-DesktopPackage.ps1`, `flow_browser/embed.rs`, `engine_tests.rs`, plus deux gardes absentes de la spec : `agent-control/core.mjs` et `Build-AgentUpdate.mjs` |
| C1 — relais clavier, thème, sessions à la demande | `keyboard_relay.rs`, `host.rs`, `session_contexts.rs` |
| C1 — fond uni sans flash, thème système | `native_viewport.rs`, `ui_v2/host_cef_slot.rs`, `ui_v2/appearance.rs` |
| C1 — focus rendu à l'interface | `ui_v2/mod.rs`, `lib/shellShortcuts.ts` |
| C1 — pause du Studio, 6 ou 2 onglets, veille à 30 s pendant un export | `App.svelte`, `tab_suspender.rs`, `cef_idle_reaper.rs` |
| C1 — chaîne reliée à une session | `workspace_hub/store_channel_links.rs`, `WorkspaceHubModal.svelte`, `NavigatorRail.svelte` |
| C1 — durées courtes | `channel_plan/mod.rs`, `workspace_hub/validation.rs` |
| **C2a** — routes, schémas, CLI, registre | `ui_bridge/analytics.rs`, `agent_cli/{analytics,schemas}.rs`, `catalog_cli_analytics.rs` |
| C2a — accord Google par chaîne | `youtube_oauth.rs`, `connections_hub/{oauth_flows,guides}.rs` |
| C2a — piliers, vidéo publiée, dérive | `channel_plan/{pillar_health,published_link,launch}.rs` |
| C2a — ruban de rétention | `timelineRetentionOverlay.ts`, `lib/studio/retentionRibbon.svelte.ts` |
| **C3** — session manuelle protégée, onglet de fond | `sites/media_helpers.rs`, `flow_browser/page_recovery.rs`, `host.rs` |
| C3 — `--session` par page et session | `browser_agent_cli.rs` |
| C3 — CSV à deux niveaux, sonde journalisée | `tiktok_csv.rs`, `csv_table.rs`, `probes.rs` |
| **C2b** — impressions et CTR | `youtube_reporting.rs`, `store_reach.rs`, `sync.rs` |
| C2b — épinglage TikTok | `tiktok_oembed.rs`, `store_tiktok.rs`, `CreatorsRadarManageDrawer.svelte` |

## 6. Écarts assumés par rapport aux spécifications

- **Module :** `channel_analytics` est déclaré dans `crates/tc-studio`, pas dans `desktop_main.rs`. C'est là que vivent ses voisins.
- **Ruban :** la spec le posait sur les pistes, ce qui cachait la première. Les pistes sont décalées de 52 px.
- **Style de pilier :** hérité au lancement, pas copié à la création. Changer le pilier agit donc sur les sujets déjà en file.
- **Session supprimée :** la chaîne est déliée après la suppression confirmée, pas avant. Une session inconnue est refusée.
- **`--session` sans `--background` :** la commande prend la main sur un navigateur utilisé à la main. Il redémarre et garde ses onglets. La spec ne protégeait que le mode sonde.
- **Sonde :** elle prépare et journalise le plan. L'agent lit ensuite la page avec les commandes du navigateur.
- **Page demandée avant la première ouverture :** les onglets enregistrés sont rouverts d'abord, même pour une sonde.
- **Pause du Studio :** posée dans `App.svelte`, pour couvrir aussi l'ouverture par un agent.
- **Épinglage TikTok :** un champ « Titre (facultatif) » et le lecteur officiel s'ajoutent, car TikTok ne documente plus le titre.
- **Ajouts :** routes `workspace.browser_sessions`, `analytics.overview`, `analytics.oauth.status` et `analytics.probe`; commandes `analytics sync-youtube` et `browser … --background`; champ facultatif `omittedChannels`.

## 7. Points ouverts et non observés

- **Google :** aucune vraie connexion ni réponse. Google peut refuser la connexion dans un navigateur embarqué. Le lien s'ouvre donc d'abord dans le navigateur du système, comme pour Google Drive; il peut aussi être copié ou ouvert dans la session de la chaîne.
- **CTR :** Google ne dit pas si la valeur va de 0 à 1 ou de 0 à 100. Un fichier où toutes les valeurs sont à 1 ou moins est lu comme un rapport : 0,05 donne 5 %.
- **CSV TikTok :** en-têtes français et anglais déduits, à confirmer avec un vrai export. Une colonne inconnue reste vide; sans colonne de vues, l'import est refusé avec un message.
- **Date d'une vidéo TikTok :** lue dans l'identifiant quand l'export ne la donne pas. Cette règle est connue, mais TikTok ne la documente pas.
- **Vidéo épinglée :** TikTok répond aussi « OK » pour une vidéo inexistante. L'épinglage ne prouve donc pas qu'elle existe.
- **Lecteur TikTok :** il a refusé la lecture pendant mes essais (limite d'usage). Une lecture réussie n'a pas été vue.
- **Raccourcis :** ils ne sont pas relayés quand le curseur est dans la barre d'adresse de Chromium. Mes touches ont été envoyées par le protocole de débogage, pas par un clavier physique.
- **Commande agent sans `--session` :** au redémarrage du moteur, elle remplace encore l'adresse de l'onglet affiché. Comportement de `main`, laissé tel quel.
- **Thème avec plusieurs sessions :** changement à chaud vu avec une page affichée; pas mesuré avec de nombreuses sessions ouvertes.
- **Non testés :** fenêtre sous 1360 px, écran réglé à plus de 100 %, lecteur d'écran, gain de mémoire ou de vitesse. Aucun gain n'est donc annoncé.
- **Logiciel installé :** le bundle agent déjà installé garde l'ancien moteur. `target/debug/track-content-desktop.exe` est à jour; aucun nouveau bundle n'a été publié.

## 8. Sources vérifiées

Consultées le 26 décembre 2026.

- **YouTube Reporting :** [rapports par chaîne](https://developers.google.com/youtube/reporting/v1/reports/channel_reports), [mesures](https://developers.google.com/youtube/reporting/v1/reports/metrics), [fichiers quotidiens et corrections](https://developers.google.com/youtube/reporting/v1/reports), [pagination](https://developers.google.com/youtube/reporting/v1/reference/rest/v1/jobs.reports/list).
- **YouTube Analytics :** [rapports](https://developers.google.com/youtube/analytics/channel_reports), [requêtes](https://developers.google.com/youtube/analytics/reference/reports/query), [délais](https://developers.google.com/youtube/analytics/data_model).
- **Accord Google :** en mode *Testing*, l'accord expire après sept jours; « Publish app » passe en production ([audience de l'application](https://support.google.com/cloud/answer/15549945), [OAuth 2.0](https://developers.google.com/identity/protocols/oauth2)). Un écran « application non vérifiée » peut apparaître ([détails](https://support.google.com/cloud/answer/7454865)). Aucune de ces pages ne parle de coût : le mot « gratuit » du guide vient de la spec.
- **TikTok :** la page [Embed Videos](https://developers.tiktok.com/doc/embed-videos/) annonce sa fin et ne documente ni titre, ni auteur, ni vues. Elle renvoie vers le [lecteur officiel](https://developers.tiktok.com/doc/embed-player), qui prévient de limites d'usage par domaine. Son code d'erreur `TOO_MANY_REQUESTS` a été observé; il n'est pas documenté.
- **Appels réels à TikTok :** cinq requêtes oEmbed, une page de connexion et le lecteur, uniquement avec la vidéo d'exemple publique de TikTok. Aucune donnée privée n'a été envoyée.

## 9. Règles du dépôt

- **Fichiers protégés :** aucun modifié. `git status --short` sur `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage/mod.rs` et `bridge-watch.ps1` ne renvoie rien.
- **Motifs interdits :** 0 `#[allow(dead_code)]` et 0 `Command::new` ajoutés, vérifié sur le diff et sur les nouveaux fichiers.
- **Couleurs :** 0 couleur en dur dans les lignes d'interface ajoutées; toutes les variables CSS utilisées existent dans `tokens.css`.
- **Tailles :** 0 fichier Rust au-dessus de 200 Ko, 0 fichier UI v2 au-dessus de 45 Ko. Le plus gros fichier de code touché est `browser-runtime/src/host.rs` (161 149 octets); `ui_bridge/handlers.rs` fait 27 860 octets.
- **Base de données :** aucune écriture directe. Au début du travail, j'ai listé une fois les noms de tables d'une base locale en lecture seule, avant que le garde-fou du dépôt ne le refuse. Rien n'a été modifié et je ne l'ai plus fait.
- **Copie sur Drive :** la porte de maintenance recopie son propre rapport vers le pont Google Drive. C'est son fonctionnement habituel; je n'y ai rien déposé d'autre.
- **Index Git :** refait à 14 h 04, après la première version de ce rapport; il correspondait alors aux fichiers. Les corrections de la section 3.4 et le nouveau `resources/ui-v2/dist/` y ont été ajoutés avant le commit.

## 10. Fichiers créés ou modifiés

139 fichiers hors `dist/` : **42 créés, 97 modifiés**. Tailles lues sur le disque, en octets. « Cloud » donne la taille au moment de la livraison.

### Agents et emballage — `native/track-content-desktop/`

| Fichier | État | Lignes | Octets |
|---|---|---:|---:|
| `agent-control/browser-ensure.mjs` | modifié | +2 −2 | 22 527 |
| `agent-control/core.mjs` | modifié | +1 −1 | 15 760 |
| `packaging/Build-AgentUpdate.mjs` | modifié | +1 −1 | 10 738 |
| `packaging/Build-DesktopPackage.ps1` | modifié | +2 −2 | 35 074 |
| `schemas/analytics-probe-request.v1.schema.json` | créé | +34 | 630 |
| `schemas/analytics-pulse-response.v1.schema.json` | créé | +102 | 1 972 |
| `schemas/analytics-tiktok-import-request.v1.schema.json` | créé | +40 | 670 |
| `schemas/channel-plan-item-request.v1.schema.json` | modifié | +5 −2 | 4 552 |
| `schemas/channel-plan-pillar-request.v1.schema.json` | modifié | +1 −0 | 1 035 |
| `schemas/desktop-command.v1.schema.json` | modifié | +1 −1 | 43 590 |
| `schemas/niche-forge-bootstrap-request.v1.schema.json` | modifié | +9 −2 | 19 377 |
| `schemas/workspace-channel-request.v1.schema.json` | modifié | +17 −3 | 3 558 |

### Moteur du Navigateur — `native/track-content-desktop/browser-runtime/src/`

| Fichier | État | Lignes | Octets |
|---|---|---:|---:|
| `host.rs` | modifié | +134 −25 | 161 149 |
| `keyboard_relay.rs` | créé (Cloud : 7 024) | +257 | 9 544 |
| `lib.rs` | modifié | +1 −0 | 889 |
| `native_viewport.rs` | modifié | +46 −3 | 21 211 |
| `protocol.rs` | modifié | +93 −2 | 23 514 |
| `session_contexts.rs` | modifié | +26 −1 | 11 823 |

### Crates — `native/track-content-desktop/crates/`

| Fichier | État | Lignes | Octets |
|---|---|---:|---:|
| `tc-agent-cli/src/lib.rs` | modifié | +2 −1 | 1 268 |
| `tc-studio/src/lib.rs` | modifié | +2 −0 | 1 681 |

### Interface — `native/track-content-desktop/resources/ui-v2/src/`

| Fichier | État | Lignes | Octets |
|---|---|---:|---:|
| `App.svelte` | modifié | +16 −5 | 21 091 |
| `components/Icon.svelte` | modifié | +1 −0 | 17 110 |
| `components/Titlebar.svelte` | modifié | +4 −3 | 27 020 |
| `components/WorkPanel.svelte` | modifié | +3 −0 | 18 644 |
| `components/browser/NavigatorRail.svelte` | modifié | +50 −7 | 19 323 |
| `components/browser/NavigatorWorkspace.svelte` | modifié | +9 −1 | 15 256 |
| `components/modals/WorkspaceHubModal.svelte` | modifié | +65 −3 | 32 163 |
| `components/planner/PlannerAudiencePanel.svelte` | créé | +238 | 9 445 |
| `components/planner/PlannerChannelPlanView.svelte` | modifié | +67 −4 | 19 851 |
| `components/production/CreatorsRadarBriefing.svelte` | modifié | +4 −2 | 6 302 |
| `components/production/CreatorsRadarManageDrawer.svelte` | modifié | +81 −21 | 11 664 |
| `components/production/CreatorsRadarView.svelte` | modifié | +10 −2 | 13 610 |
| `components/production/CreatorsVideoPlayerModal.svelte` | modifié | +62 −13 | 22 233 |
| `components/studio/timeline/TimelineCanvasSurface.svelte` | modifié | +12 −4 | 10 818 |
| `components/studio/timeline/TimelineToolbar.svelte` | modifié | +9 −0 | 2 285 |
| `components/studio/timeline/TimelineTrackHeaders.svelte` | modifié | +9 −0 | 13 084 |
| `components/studio/timeline/TimelineTracksArea.svelte` | modifié | +5 −3 | 11 033 |
| `components/studio/timeline/UnifiedTimelineToolbar.svelte` | modifié | +16 −0 | 14 946 |
| `components/studio/timeline/montageScrollHost.ts` | modifié | +7 −1 | 2 199 |
| `components/studio/timeline/timelineCanvasRenderer.ts` | modifié | +14 −2 | 17 850 |
| `components/studio/timeline/timelineRetentionOverlay.ts` | créé (Cloud : 4 538) | +142 | 5 529 |
| `lib/analytics.svelte.ts` | créé | +203 | 7 119 |
| `lib/channelPlan.svelte.ts` | modifié | +39 −0 | 12 172 |
| `lib/creatorsRadar.svelte.ts` | modifié | +24 −3 | 17 649 |
| `lib/shellShortcuts.ts` | créé | +37 | 1 507 |
| `lib/state.svelte.ts` | modifié | +4 −0 | 32 734 |
| `lib/state/shellPushHandlers.ts` | modifié | +14 −0 | 8 661 |
| `lib/studio/retentionRibbon.svelte.ts` | créé | +62 | 2 049 |
| `lib/types.ts` | modifié | +7 −0 | 34 063 |
| `lib/workspaceHub.svelte.ts` | modifié | +37 −0 | 6 634 |
| `lib/workspaceLayout.svelte.ts` | modifié | +2 −0 | 5 539 |
| `styles/creators-radar.css` | modifié | +10 −0 | 10 552 |
| `styles/navigator-workspace.css` | modifié | +2 −1 | 21 519 |
| `styles/planner-channel-plan.css` | modifié | +97 −0 | 6 515 |
| `styles/studio-timeline.css` | modifié | +25 −0 | 27 602 |

### Programme Rust — `native/track-content-desktop/src/`

| Fichier | État | Lignes | Octets |
|---|---|---:|---:|
| `agent_cli/analytics.rs` | créé (Cloud : 7 790) | +211 | 8 239 |
| `agent_cli/mod.rs` | modifié | +2 −0 | 76 760 |
| `agent_cli/schemas.rs` | modifié | +3 −0 | 49 613 |
| `agent_registry/catalog_cli.rs` | modifié | +4 −4 | 35 120 |
| `agent_registry/catalog_cli_analytics.rs` | créé (Cloud : 4 054) | +163 | 5 949 |
| `agent_registry/catalog_cli_creators.rs` | modifié | +10 −4 | 17 551 |
| `agent_registry/catalog_live.rs` | modifié | +2 −2 | 13 775 |
| `agent_registry/mod.rs` | modifié | +2 −0 | 16 677 |
| `agent_runtime/contract.rs` | modifié | +5 −0 | 112 489 |
| `browser_agent_cli.rs` | modifié | +274 −46 | 58 792 |
| `channel_analytics/csv_table.rs` | créé | +358 | 13 713 |
| `channel_analytics/google_api.rs` | créé | +170 | 6 496 |
| `channel_analytics/mod.rs` | créé (Cloud : 15 379) | +629 | 22 057 |
| `channel_analytics/overview.rs` | créé | +115 | 4 362 |
| `channel_analytics/post_mortem.rs` | créé | +240 | 10 356 |
| `channel_analytics/probes.rs` | créé (Cloud : 6 903) | +348 | 12 465 |
| `channel_analytics/store.rs` | créé (Cloud : 25 077) | +647 | 26 861 |
| `channel_analytics/store_reach.rs` | créé | +261 | 10 885 |
| `channel_analytics/sync.rs` | créé | +304 | 13 101 |
| `channel_analytics/tests.rs` | créé (Cloud : 10 794) | +612 | 27 066 |
| `channel_analytics/tiktok_csv.rs` | créé (Cloud : 14 203) | +448 | 19 967 |
| `channel_analytics/youtube_api.rs` | créé (Cloud : 10 973) | +396 | 14 502 |
| `channel_analytics/youtube_oauth.rs` | créé (Cloud : 7 460) | +490 | 17 853 |
| `channel_analytics/youtube_reporting.rs` | créé (Cloud : 9 915) | +262 | 10 547 |
| `channel_plan/launch.rs` | modifié | +31 −8 | 19 228 |
| `channel_plan/mod.rs` | modifié | +70 −7 | 16 658 |
| `channel_plan/pillar_health.rs` | créé | +60 | 2 008 |
| `channel_plan/published_link.rs` | créé | +229 | 9 459 |
| `channel_plan/store.rs` | modifié | +87 −27 | 28 063 |
| `channel_plan/store_items.rs` | modifié | +61 −15 | 28 359 |
| `channel_plan/tests.rs` | modifié | +199 −0 | 36 417 |
| `connections_hub/guides.rs` | modifié | +8 −6 | 25 312 |
| `connections_hub/oauth_flows.rs` | modifié | +2 −2 | 19 579 |
| `creators_radar/mod.rs` | modifié | +21 −0 | 6 861 |
| `creators_radar/store.rs` | modifié | +32 −7 | 55 684 |
| `creators_radar/store_tiktok.rs` | créé | +119 | 5 432 |
| `creators_radar/store_videos.rs` | modifié | +25 −6 | 36 020 |
| `creators_radar/tests.rs` | modifié | +74 −0 | 37 574 |
| `creators_radar/tiktok_oembed.rs` | créé (Cloud : 5 797) | +212 | 8 722 |
| `desktop_main.rs` | modifié | +2 −1 | 13 309 |
| `editing_studio/native_export/engine_tests.rs` | modifié | +1 −1 | 1 886 |
| `google_drive/oauth.rs` | modifié | +7 −7 | 23 456 |
| `niche_forge/store.rs` | modifié | +3 −3 | 25 299 |
| `sites.rs` | modifié | +3 −0 | 55 382 |
| `sites/browser_sessions.rs` | modifié | +34 −1 | 13 233 |
| `sites/flow_browser.rs` | modifié | +39 −36 | 140 472 |
| `sites/flow_browser/embed.rs` | modifié | +58 −3 | 76 659 |
| `sites/flow_browser/human_verification.rs` | modifié (Cloud : 7 966) | +72 −4 | 8 394 |
| `sites/flow_browser/lifecycle.rs` | modifié | +61 −0 | 15 538 |
| `sites/flow_browser/page_recovery.rs` | modifié | +279 −17 | 18 126 |
| `sites/flow_browser/session_worker.rs` | modifié | +1 −0 | 20 921 |
| `sites/media_helpers.rs` | modifié | +24 −10 | 101 331 |
| `sites/shell_link.rs` | créé | +65 | 2 271 |
| `sites/tab_suspender.rs` | modifié | +34 −0 | 10 071 |
| `ui_bridge/analytics.rs` | créé | +324 | 12 809 |
| `ui_bridge/browser.rs` | modifié | +3 −0 | 3 867 |
| `ui_bridge/creators_radar.rs` | modifié | +22 −0 | 21 111 |
| `ui_bridge/handlers.rs` | modifié | +4 −0 | 27 860 |
| `ui_bridge/handlers/shell_handlers.rs` | modifié | +3 −0 | 27 307 |
| `ui_bridge/mod.rs` | modifié | +1 −0 | 56 836 |
| `ui_bridge/render_controller.rs` | modifié | +8 −0 | 36 045 |
| `ui_bridge/workspace_hub.rs` | modifié | +17 −3 | 12 942 |
| `ui_v2/agent_live.rs` | modifié | +2 −0 | 33 190 |
| `ui_v2/appearance.rs` | créé | +115 | 3 606 |
| `ui_v2/cef_idle_reaper.rs` | modifié | +35 −0 | 11 298 |
| `ui_v2/host_cef_slot.rs` | modifié | +44 −2 | 14 060 |
| `ui_v2/mod.rs` | modifié | +100 −13 | 33 029 |
| `workspace_hub/mod.rs` | modifié | +11 −0 | 5 973 |
| `workspace_hub/store.rs` | modifié | +49 −8 | 37 911 |
| `workspace_hub/store_channel_links.rs` | créé | +356 | 14 057 |
| `workspace_hub/store_channels.rs` | modifié | +54 −13 | 12 766 |
| `workspace_hub/validation.rs` | modifié | +102 −1 | 18 729 |

### Maquettes — `design/native-desktop-mockups/`

| Fichier | État | Lignes | Octets |
|---|---|---:|---:|
| `multiplatform-cockpit-2026-12-26/README.md` | créé | +89 | 6 827 |

### Mémoire du dépôt — `memory/`

| Fichier | État | Lignes | Octets |
|---|---|---:|---:|
| `2026-12-26/navigateur-onglets-perdus-et-refus-muets.md` | créé | +40 | 2 616 |
| `index.md` | modifié | +2 −0 | 272 724 |

### Documentation — `native/track-content-desktop/docs/`

| Fichier | État | Lignes | Octets |
|---|---|---:|---:|
| `interface-ui-ux-reference.md` | modifié | +13 −0 | 803 852 |
| `maintenance-gate-report.md` | modifié | +9 −9 | 2 513 |
| `multiplatform-cockpit-evolution/ALL-C-LOTS-LOCAL-REPORT.md` | créé | ce rapport | ce rapport |
| `multiplatform-cockpit-evolution/LOCAL-REVIEW-AND-WIRING-GUIDE.md` | créé | +29 | 3 866 |
| `multiplatform-cockpit-evolution/LOT-C1-SPEC.md` | créé | +40 | 4 707 |
| `multiplatform-cockpit-evolution/LOT-C2A-SPEC.md` | créé | +29 | 3 216 |
| `multiplatform-cockpit-evolution/LOT-C2B-SPEC.md` | créé | +10 | 1 335 |
| `multiplatform-cockpit-evolution/LOT-C3-SPEC.md` | créé | +15 | 1 925 |
| `multiplatform-cockpit-evolution/MASTER-PLAN.md` | créé | +26 | 3 797 |

### Interface construite — `native/track-content-desktop/resources/ui-v2/dist/`

Produite par `pnpm build` : 135 fichiers, 2 900 894 octets. Par rapport à `main` : 87 fichiers nouveaux, 85 supprimés, 1 modifié.
