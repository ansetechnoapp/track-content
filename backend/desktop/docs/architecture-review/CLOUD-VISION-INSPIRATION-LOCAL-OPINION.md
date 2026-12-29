# Avis local — Visionnage vidéo Cloud, inspiration et pont Google Drive

- **Date :** 2026-12-29. **Base :** `main` @ `1c95a941`, lecture seule : ni code modifié, ni build, ni test, ni commit.
- **Preuves :** `[lu]` dans le code ; `[déduit]`, non exécuté ; `[mesuré]` ou constaté sur ce poste ; `[calculé]` ; `[doc]` page officielle lue ce jour, liens à la fin.
- **Chemins :** relatifs à `backend/desktop/src/` ; `ui/` = `frontend/desktop-ui/src/`.

## 0. Verdict global franc (Accord / Désaccord / Angles morts du Cloud)

**Feu vert sur l'objectif et le contrat structuré. Désaccord sur le canal : « Copier le micro-prompt » n'est pas une automatisation.** Le logiciel doit lancer le visionnage lui-même, contrôler le rapport, redemander seul ce qui manque, et garder le chat en dernier secours.

Le plus grand manque du brief est la qualité du rapport de chaque vidéo : il vérifie le schéma, jamais le contenu. Un rapport creux au bon format serait importé, et l'agent local travaillerait sur du vide. Réponse aux §1.3 et §1.4, à construire en premier.

**Accord.** Mission construite par Rust ; trois temps ; au moins 3 créateurs, aucun clonage ; contrôles locaux gratuits avant l'envoi ; module séparé de `editing_bridge.rs`.

**Désaccord.**
- *Résoudre seul une carte de décision* : cela peut ouvrir une porte humaine (§4.3).
- *Un seul schéma pour tout* : préférer une enveloppe commune, un corps par type de mission et des parties par tranche. L'API peut refuser un schéma trop grand ou trop imbriqué `[doc]`.
- *Score d'originalité* : un nombre donné par un modèle n'est pas une mesure. Demander les mécanismes empruntés, leur source et ce qui change.
- *Références limitées au Hook et à 2 séquences* : on rate les relances du milieu. Grâce au cache, la vidéo entière n'est étudiée qu'une fois.

**Angles morts.**
1. Aucune synchronisation Drive ne tourne toute seule (§2.1), et `fast_preview.rs` ne dessine ni textes ni graphismes (§2.4).
2. L'écran affiche déjà « Auto-audit silencieux Hook 0–30 s actif » (`ui/components/planner/PlannerReviewPolicyBar.svelte:201`), mais aucun code n'exécute cet audit : le réglage est forcé à vrai (`niche_forge/store_skills.rs:938,1010`), jamais lu `[lu]`.
3. Le défaut `prefer_faceless` existe aussi dans `active_planner/verifier.rs:717` `[lu]`, et « Capturer A/B » échoue avec une référence YouTube (§4.2).
4. Le brief ne nomme pas le produit Cloud et ne prouve pas qu'il sait regarder une vidéo.

**Trois réponses attendues du Cloud avant V3.** (a) Quel produit es-tu ? (b) As-tu pu regarder, image et son, un des 5 MP4 déjà posés dans `videos_images/` sur le pont ? Cite trois moments précis avec leur timecode. (c) Peux-tu démarrer seul, par exemple à heure fixe ?

## 1. Arbitrage du canal : Prompt agent local vs Mission Drive 1-clic vs API Gemini Free Tier

### 1.1 Réponse : option C, un lanceur local et trois moteurs

L'agent local ne rédige pas de prompt : confirmé. Une commande idempotente, `vision ensure`, crée la mission si elle manque, sinon rend son état. Les moteurs sont essayés dans l'ordre, avec le même contrat et le même contrôle.

| Ordre | Moteur | Gestes | Preuves |
|---|---|---|---|
| 1 | `gemini_api_free` : appel direct par Rust | 0, après un accord unique | Accepte un MP4 ou une URL YouTube publique `[doc]`. Aucun appel vidéo dans le dépôt `[lu]` |
| 2 | `drive_drop` : un agent Cloud lit la mission et dépose ses fichiers | 0 ou 1 | L'Auto-Bridge lui fait déjà écrire des fichiers bruts sur Drive `[lu]`. Regarder un MP4 : non prouvé |
| 3 | `manual` : micro-prompt à copier, rapport à déposer | 3 ou plus | Secours |

Sans clé, réseau ou quota, la mission passe en `deferred` et reprend seule. La production continue et l'état reste visible.

- **Contre A.** Si l'agent Cloud est l'application Gemini, cela ne marche pas : elle n'ouvre pas les vidéos de Drive, n'exporte que vers Docs, Sheets ou Colab, et accepte 5 minutes de vidéo au total sans abonnement `[doc]`.
- **Contre B.** Elle garde le chat manuel pour les deux passes les plus longues, alors que l'API accepte des vidéos entières `[doc]`.

### 1.2 Limites réelles de l'API gratuite

- **`editing_studio/frame_studio/cloud.rs` ne suffit pas** `[lu]` : une image PNG (L71), 20 s d'attente (L78), ni schéma, ni reprise, ni quota. `BILLING_REQUIRED_BLOCKED` n'y protège que les images payantes (L100-118). Reprendre `editing_studio/cloud_stt/quota.rs` : liste fermée de modèles (L35-57), compteur, pause. Son jour est UTC (L191) ; le quota Google repart à minuit, heure du Pacifique `[doc]`.
- **Poids :** requête de moins de 20 Mo, soit environ 14 Mo de MP4 en base64 `[calculé]`. Au-delà, File API, 2 Go par fichier `[doc]`.
- **Jetons** `[calculé]` : 8 min à 1 image/s = 48 000 à 144 000 selon la définition ; Hook à 5 images/s = 40 000. Un épisode de 8 min demande 9 appels : 1 global, 1 Hook, 6 tranches, 1 synthèse.
- **Quota :** aucun chiffre gratuit publié pour Flash, il se lit dans AI Studio ; pour YouTube, 8 h de vidéo par jour, en préversion `[doc]`. N'écrire aucun chiffre en dur : réagir aux refus 429.
- **Confidentialité :** en gratuit, Google utilise les contenus pour améliorer ses produits `[doc]`, y compris un épisode non publié : demander un accord unique et clair.

### 1.3 Le contrat : un rapport très détaillé pour chaque vidéo

Un dossier par vidéo, écrit par parties : `reports/<missionId>/<videoRef>/00-global.json`, `01-hook.json`, `tranche-0060-0120.json`…, `99-synthese.json`. Une partie ratée se redemande seule. Rust assemble `report.json` et en tire lui-même `report.md` : une seule source.

Passes : (0) faits locaux ; (1) vue d'ensemble à 1 image/s ; (2) Hook à 5 images/s ; (3) tranches de 60 à 90 s, revues à 10-12 images/s aux passages douteux ; (4) synthèse en texte seul.

| Bloc | Contenu obligatoire |
|---|---|
| Visionnage | modèle, plages vues, images/s, audio entendu ou non, codes de contrôle lus |
| Récit | promesse, actes, description continue du début à la fin |
| Hook 0–30 s | une entrée par seconde : image, texte, voix, son, question ouverte |
| Plans | début, fin, fabrication (filmé, IA, code, 3D, capture, archive), cadrage, sujet, caméra, animation (entrée, durée, sortie), texte à l'écran mot pour mot, transition, sons, rôle |
| Son | débit et silences de la voix, entrées et sorties de musique, SFX horodatés ; niveaux mesurés en local |
| Style | polices, palette, densité, point focal |
| Rétention | boucles ouvertes et fermées, relances, moments faibles horodatés |
| Si référence | mécanisme à emprunter, pourquoi il retient, faiblesse à dépasser, équivalent local |
| Si notre vidéo | corrections : plage, gravité P0 à P2, constat, raison, changement exact, outil local, critère de réussite |
| Inconnues | ce qui n'a pas été vu ou entendu, et pourquoi |

Exemple fictif :

```json
{"id":"p014","startMs":41200,"endMs":44850,"fabrication":"code","onScreenText":["42 %"],
 "motion":"carte glissée depuis la gauche en 400 ms, puis fixe 2,9 s","sound":["souffle à 41,3 s"],
 "role":"preuve chiffrée","evidence":"seen",
 "finding":{"severity":"P1","why":"image fixe pendant que la voix énumère trois termes",
  "change":"faire entrer un chiffre par terme","tool":"kinetic_stat_hero",
  "acceptance":"aucune image fixe de plus de 1,5 s entre 41 et 45 s"}}
```

`tool` vient d'une liste fermée produite par Rust (composants LiveScene, commandes CLI, skills) : le Cloud ne peut pas inventer un outil.

### 1.4 Le contrôle qui refuse un rapport pauvre

**Preuve de visionnage.** Rust ajoute sous l'image une bande de 24 px avec le timecode et un code aléatoire qui change toutes les 10 s. Le rapport doit citer ces codes ; un code manquant désigne la partie non regardée. Avec le FFmpeg du logiciel, elle reste lisible en 360p `[mesuré]`. Sans elle, un modèle peut inventer un rapport crédible, car les textes du montage partent déjà sur Drive (`timeline-snapshot.json`).

| Contrôle | Seuil de départ, à régler sur 3 à 5 vraies vidéos |
|---|---|
| Couverture | ≥ 95 % de la durée, aucun trou de plus de 3 s (1 s dans le Hook) |
| Plans | limites des clips de la composition retrouvées à ± 1 s |
| Textes et voix | mots attendus retrouvés au bon moment |
| Remplissage | descriptions répétées ou génériques refusées |
| Honnêteté | `unknown` accepté s'il est justifié, ≤ 20 % |
| Corrections | plage, changement, outil de la liste et critère présents |

Ne pas s'appuyer sur la détection de coupes de FFmpeg : au seuil du logiciel (`editing_studio/scene_detection.rs:5`), elle ne voit rien dans les 21 premières secondes du pilote animé `[mesuré]`. Pour une référence YouTube, sans bande, comparer à la transcription (`tools/web_research_py.py`, `yt-transcript`).

États : `accepted`, `partial`, `rejected`. Un rapport partiel déclenche seul un complément limité aux plages manquantes, deux fois au plus ; ensuite le logiciel prévient. Il n'est jamais accepté en silence.

**Usage par l'agent local.** `vision show --video <ref> --section hook|plans|son|corrections --from --to` : il lit la partie utile, jamais tout le rapport. Après correction, seules les plages modifiées sont revues, deux fois au plus ; chaque P0 ou P1 finit `closed` ou `still_open`.

## 2. Architecture Google Drive (Projet + Niche), détection auto & export aperçu 360p

### 2.1 `auto_sync` aujourd'hui : à la demande seulement

- Le cycle automatique n'existe plus que pour les tests (`google_drive/auto_sync.rs:202-203`). Tout part d'un geste : `drive.sync_now` (`ui_bridge/drive.rs:311`) ou la CLI `google-drive`. `worker.rs` ne contient rien sur Drive `[lu]`.
- La boucle vivait dans l'ancienne fenêtre (`google_drive_ui.rs:749`), supprimée le 10 décembre par `6280e730`. Sur ce poste, le seul reçu date du 5 décembre (projet 00000016) et `propositions/` n'existe nulle part `[mesuré]`.
- L'interface annonce pourtant une « Synchronisation automatique en arrière-plan » (`SettingsDriveTab.svelte:173`). L'interrupteur du menu envoie `auto_sync` (`PopoverHost.svelte:385`), mais le pont attend `autoSyncEnabled` (`ui_bridge/drive.rs:143`).

### 2.2 Détection ciblée, sans synchronisation complète

La synchronisation à trois voies calcule l'empreinte de chaque fichier du projet (`google_drive/desktop_folder.rs:348`) : trop lourd pour guetter un rapport. Seul le moteur 2 a besoin de Drive :

- Un fil dans `UiBridgeServer` (`ui_bridge/mod.rs:122-157`), en lecture seule, limité au dossier `vision/reports`, actif seulement si une mission attend.
- Dossier Drive Desktop : toutes les 2 s (l'Auto-Bridge tourne déjà à 1,5 s, `scripts/bridge-watch.ps1:5`). API v3 : 60 s, puis de plus en plus espacé.
- Fichier accepté si sa taille est stable sur deux lectures, son JSON lisible et son SHA-256 inconnu. Après 5 essais, état `malformed` affiché, au lieu du silence actuel pour les propositions (`google_drive/editing_bridge.rs:463`).
- `vision ensure --wait` fait le même travail quand la fenêtre est fermée.

### 2.3 Espace Projet et espace Niche

- **Projet :** `project/<folderId>/gemini_bridge/vision/{requests,reports}/`, déjà couvert par `google_drive/scope.rs:491-497`.
- **Niche :** ne pas toucher à `discover_for_folder` (`google_drive/scope.rs:62`). `_niches/<id>/` est impossible : `validate_folder_name` refuse `/` (`desktop_folder.rs:262`). Prendre un nom plat, `_niche_<channelId>`, par le trait `DriveSyncBackend` (`backend.rs:16-35`), et ranger les fichiers sous `docs/vision/`, car le reste est ignoré (`desktop_folder.rs:339`). En local : dossier de données du logiciel.
- Ajouter au trait une seule méthode : lister un sous-dossier. L'envoi de l'aperçu est un `write_file` ciblé ; inutile d'activer `include_light_previews`.

### 2.4 Aperçu 360p

- **Rejeter `editing_studio/fast_preview.rs`** : il compose vidéos, images et sons (L554, L573, L602), sans textes, graphismes, quiz ni animations, et s'arrête à 120 s (L17) `[lu]`. Garder ses mesures audio (L254).
- **Prendre NativeUnified** par `timeline preview` (`agent_cli/editing_studio/timeline.rs:972,1035`) : toutes les couches, reçu avec révision et SHA-256. Deux limites : 180 s au plus (L30, L1151) et aucun accès depuis l'interface. En extraire un service commun.
- **Ajouter une passe légère pour l'envoi.** Le moteur vise une qualité quasi sans perte à toutes les tailles (`editing_studio/native_export/encoder_probe.rs:33-76`). Le FFmpeg du logiciel n'a pas `libx264` : pas de réglage CRF `[mesuré]`.

| Pilote réel de 30,5 s, réencodé en 360p | Taille `[mesuré]` | 8 min `[calculé]` |
|---|---|---|
| 30 images/s, réglages du moteur (QSV 16) | 2,07 Mo | 33 Mo |
| **Envoi : 15 images/s, QSV 24, son mono 64 kbit/s, bande de contrôle** | **0,69 Mo** | **11 Mo** |

Les « 2 à 4 Mo » du brief sont justes pour 30 s, pas pour 8 min.

**Temps.** Seule mesure du dépôt : 8 min 24 s en 1080p exportées en 298 s à froid (`docs/native-export-unified/ALL-LOTS-FINAL-REPORT.md:17`), soit environ 18 s pour 30 s `[calculé]` ; le 360p reste à mesurer. Passe légère : 8,5 s pour 30,5 s `[mesuré]`.

## 3. Intégration dans le Plan 19 étapes (Niche périodique, Hook 30 s, Audit Final A/B)

Pas de 20e étape : des tests attendent 19 étapes et 6 000 o (`active_planner/review_policy.rs:398,474`). Aucune étape ne regarde le Hook en vidéo ; `hook_draft` ne traite que le texte (`niche_forge/compiler.rs:49`).

| Temps | Place | Départ automatique | Sans moteur |
|---|---|---|---|
| 1. Niche | Arrière-plan ; simple avis à l'étape 01 | Niche créée, 45 jours, 10 épisodes ou nouvel outlier | L'ancienne couche sert, avis affiché |
| 2. Hook | Étape 12, sur le pilote de 30 s fini, avant de monter le reste | Pilote rendu | On continue : `skipped` + raison |
| 3. Final | Lu à l'étape 15, jugé par l'humain à l'étape 16, leçons à l'étape 17 | Étape 14 terminée | L'étape 16 affiche « Non audité » |

- **Temps 1.** L'état `needs_refresh` existe (`niche_forge/mod.rs:26`), mais rien ne le pose tout seul `[lu]` : le calculer.
- **Temps 2.** Donner un vrai code au réglage déjà affiché : `off | auto | require`, `auto` par défaut. `require` ne bloque que si un moteur a répondu. Le pilote doit déjà avoir animations et SFX, sinon l'audit reproche ce qui n'est pas encore fait.
- **Temps 3.** Lancement systématique, blocage jamais. Un audit raté abîme le résultat : l'humain doit le savoir avant de valider l'étape 16.
- **`autoChecks`.** Aucun dans les premiers lots. Ensuite un seul, `vision_audit_state`, qui passe avec `skipped` et sa raison sans moteur, comme l'exemption déjà prévue pour le quiz (`active_planner/verifier/storyboard_checks.rs:46-54`). Éviter `file_exists` (présent ne veut pas dire bon) et `custom_receipt_flag` (déclaré par l'agent, `verifier.rs:552`).
- **Commandes.** Ajouter `vision ensure` et `vision show` aux étapes 01, 12 et 15 (`compiler.rs:206-225`). Un gabarit déjà compilé doit être recompilé.

## 4. Raccordement Vue Comparaison (`prefer_faceless`, UI, Verdict, Review Live) & Boîte de Décisions

### 4.1 `prefer_faceless`

Défaut confirmé : `ui_bridge/studio_comparison.rs:64-71` appelle la version courte, qui passe `false` (`creators_radar/reference_pack.rs:157`). La bonne source est déjà lue deux fois : `visual_grammar.design_tokens.prefer_faceless_references` (`ui_bridge/creators_radar.rs:43`, `agent_cli/creators.rs:65`). En faire une fonction commune pour les quatre appels.

Deux limites : le bonus de +35 (`reference_pack.rs:92`) reste sans effet tant que les créateurs ne sont pas marqués (`creators_radar/store.rs:563`), et le repli peut reprendre un même créateur (L398-414). La mission vérifie donc elle-même « 3 créateurs distincts ».

### 4.2 Comparaison

- `ComparisonExampleTarget` (en fait dans `services/context_share/comparison.rs:13`) garde son SHA-256 obligatoire : la mission désigne une référence YouTube par son `youtubeVideoId`.
- `shareComparison` n'écarte pas les lecteurs YouTube, qui n'ont pas de SHA-256 (`ui/lib/comparison.svelte.ts:441-451`), et le pont refuse une empreinte vide (`studio_comparison.rs:200-204`). À corriger d'abord.
- Le bouton « Verdict » ouvre en fait le Capability Lab (`StudioComparisonView.svelte:247-251`). Le renommer « Banc d'essai » et réserver « Verdict » au résultat de l'audit.

**Différence.** `Capturer A/B` : une image fixe à l'instant T, tout de suite, en local. `✦ Audit vidéo complet` : toute notre vidéo avec le son, en arrière-plan, comparée aux rapports de référence en cache, avec verdict et corrections horodatées.

États affichés : en file, visionnage, complément demandé, accepté, partiel, non audité (raison).

### 4.3 Boîte de Décisions : pas de résolution automatique

Quand une étape n'a pas de carte liée, `human_decision_check` accepte toute décision résolue de la même phase (`active_planner/verifier.rs:806-813`). L'étape 16 est dans la phase `benchmark_audit` (`compiler.rs:140-141`) : une carte d'audit de cette phase, résolue par le logiciel, validerait la revue à la place de l'humain `[déduit]`.

- **Mission normale :** aucune carte, une ligne dans « Activité & baux agents en cours » (`GovernanceDecisionInbox.svelte:292`).
- **Geste nécessaire** (clé absente, dépôt manuel) : carte non bloquante `provide_asset`. À l'arrivée du rapport, `dismiss_decision` (`autopilot/store_decisions.rs:321`), qui n'ouvre aucune porte, puis un `PushEvent` `vision.report_ready`.
- **Piège :** ces fonctions n'agissent que dans le compte et la chaîne actifs (L355). Le guetteur doit utiliser ceux de la mission.

### 4.4 Routage des constats

| Élément | API existante | Piège `[lu]` | Règle |
|---|---|---|---|
| `timeline_fix` | `create_comment`, `apply_review_batch` | commentaire signé `user` (`editing_studio/store.rs:488,495`) ; une étape ajoutée par correction (`review_batch.rs:247`), 40 au plus (`active_planner/mod.rs:52`) | auteur `cloud_vision` ; P0 et P1 dans une seule étape |
| `project_skill` | `upsert_project_skill` | le lot force `human_decision` (`review_batch.rs:287`), qui prime sur tout | appel direct, origine `agent_discovered` |
| `niche_skill` | `promote_project_skill_to_niche` | promotion immédiate (`review_batch.rs:294`) | après accord humain ou preuve sur 2 épisodes |
| `software_gap` | `create_gap` | aucun contrôle de doublon | chercher un écart identique avant |
| `niche_style_update` | `save_style` | remplace tout le style (`niche_forge/store_skills.rs:668`) | lire, fusionner, proposer à l'humain |

`CommentReviewMeta` (`editing_studio/review_live.rs:77`) porte déjà la fin de plage, le clip visé et la révision. Ne jamais appeler `apply_review_batch` sans liste : il ramasse alors tous les commentaires ouverts (`review_batch.rs:105-129`).

## 5. Stratégie Skills (Inspiration/Surpassement/Anti-slop), SSOT Cloud & budget <= 6 000 o

- **Un seul nouveau skill**, pour l'agent local : `cloud_vision_inspiration_audit` (lancer, lire, appliquer, faire revoir). Quatre feraient doublon avec le routage de `skill_postmortem_evolution` et l'anti-slop de `ypp_retention_anti_slop_audit`.
- **Mises à jour :** ces deux skills, `niche_bootstrap_factory` et `visual_production_director` (retirer `fast-preview`, ligne 63).
- **Règles envoyées au Cloud.** Rust génère la grille depuis les constantes du contrôle et l'embarque dans chaque mission (`mission.md` + `rubricSha256`). Pas de `_studio/CLOUD_VISION_SKILLS.md` partagé : il s'écarterait du code.
- **Matrice de Surpassement :** mécanisme observé (vidéo, timecode), pourquoi il retient, faiblesse, notre version, outil local, critère. Un seul mécanisme distinctif par créateur.
- **À reprendre de `rea-video` :** outils déterministes d'abord, modèle ensuite ; refus de conclure si aucune image n'a été vue. Je n'y ai pas trouvé `seen/inferred/unknown` : gardons-les comme notre propre règle.
- **Budget de 6 000 o.** Quand le paquet grossit, `fit_budget` en retire des règles utiles (`active_planner/mission.rs:250`). Il ne reçoit donc qu'un pointeur, par `artifact_paths` et le résumé de 300 caractères (L245-246).
- **Autres fichiers.** Rien à changer dans `skill_resolver.rs` ni `agent_registry/resolve.rs`, hors catalogue de commandes. Inscrire le skill dans `tc-domain-pipeline-and-audit` (`editing_studio/skills_export.rs:29-39`).

## 6. Tableau décisionnel (Feu vert / À ajuster / À reporter / À rejeter) & Plan par lots + Anti-priorités

| Décision | Points |
|---|---|
| **Feu vert** | Mission écrite par Rust ; rapport détaillé et contrôle automatique (priorité 1) ; API gratuite en premier ; `prefer_faceless` ; un seul skill |
| **À ajuster** | Contrat en parties ; détection Drive ciblée ; Hook non bloquant ; références entières, en cache ; aperçu NativeUnified + passe légère |
| **À reporter** | `drive_drop`, jusqu'à preuve que le Cloud voit une vidéo ; `vision_audit_state` et `require`, après 3 à 5 vrais audits |
| **À rejeter** | Résolution automatique des cartes ; `fast_preview` pour l'audit ; score d'originalité |

| Lot | Taille | Contenu | Preuve de fin |
|---|---|---|---|
| V0 Remise en vérité | S | Interrupteur et texte de synchro, pastille Hook, `prefer_faceless`, partage YouTube, « Verdict », « 18 étapes » | Chaque écran dit ce que le code fait |
| V1 Contrat et contrôle | M | `vision_missions/{contract,facts,rubric,validate,store}.rs`, `agent_cli/vision.rs`, schémas, import manuel | Un faux rapport creux est refusé |
| V2 Moteur gratuit | M | `engine_gemini.rs`, `runner.rs`, quota, service d'aperçu, passe légère, bande | Un vrai Hook audité sans un clic |
| V3 Drive et niche | M | `engine_drive.rs`, guetteur, espace niche, cache des références | Rapport repris après une coupure |
| V4 Interface et routage | M | États, verdict, corrections groupées, secours manuel | 25 constats : une seule étape ajoutée |
| V5 Plan et skills | S | Étapes 01, 12 et 15, mode Hook, skill | Un épisode complet, avec puis sans réseau |

V1 passe avant tout moteur : sans contrôle, automatiser produirait plus vite de mauvais rapports. Les quatre gros fichiers cités par le brief ne grossissent pas : tout va dans `vision_missions/`.

| Risque | Réponse |
|---|---|
| Drive ou réseau coupé | `deferred`, reprise espacée, rien de bloqué |
| JSON abîmé | Seule la partie abîmée est redemandée |
| Vidéo de 15 min | Environ 20 Mo à l'envoi `[calculé]` : File API pour la vue d'ensemble, tranches de 90 s (2 Mo) |
| Conflit ou double import | Noms uniques jamais réécrits ; clé mission + partie + SHA-256 |
| Montage modifié pendant l'audit | Révision gardée dans la mission ; constats anciens « à revérifier » |

**Anti-priorités absolues**
1. Relancer la synchronisation complète en boucle pour guetter un rapport.
2. Laisser un rapport Cloud ouvrir une porte humaine, ou écrire seul un style ou un skill de niche.
3. Ajouter 4 skills, une 20e étape ou un schéma géant.

**Non vérifié.** Appel vidéo Gemini réel, quota gratuit de ce compte, temps de rendu en 360p, vue réelle de l'agent Cloud. Non lus : `retention_audit.rs`, `copyright_audit.rs`, `voice_studio/gemini_client.rs`.

**Sources `[doc]`.** API Gemini : [vidéo](https://ai.google.dev/gemini-api/docs/video-understanding), [tarifs](https://ai.google.dev/gemini-api/docs/pricing), [quotas](https://ai.google.dev/gemini-api/docs/rate-limits), [sortie structurée](https://ai.google.dev/gemini-api/docs/structured-output). Application Gemini : [exports](https://support.google.com/gemini/answer/14184041), [Drive](https://support.google.com/gemini/answer/15229592), [fichiers](https://support.google.com/gemini/answer/14903178). [rea-video](https://github.com/JuneYaooo/rea-video).
