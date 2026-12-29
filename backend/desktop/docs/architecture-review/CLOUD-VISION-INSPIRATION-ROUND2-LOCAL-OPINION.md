# Avis local Round 2 — File Cloud, boîte Drive et « Continuer auto »

Audit en lecture seule sur `main @ 1c95a941`, le 29/12/2026 : aucun code modifié, aucun test lancé. Chemins relatifs à `backend/desktop/src/`, sauf mention. `[lu]` = vu dans le code ; `[déduit]` = conclusion non exécutée.

## 0. Verdict Round 2 (Accord / Désaccord / Risques cachés)

**D'accord** sur l'absence de boutons Import/Export, la file centrale, `_vision_inbox` et l'interrupteur explicite.

**Désaccords**

1. **TikTok n'est pas un motif de passage par le chat.** Il manque seulement un fichier. Une fois le MP4 attaché, l'API gratuite le traite.
2. **« Copier tout » en un seul bloc nuit au rapport.** Il faut de petits lots, car le détail par vidéo est la priorité.
3. **La ligne quitte « À copier » dès la copie**, pas au retour du rapport. Sinon, le même prompt peut être copié deux fois entre-temps.
4. **Pas de nouveau champ dans `ReviewPolicy`** : un réglage séparé est plus sûr (section 4).

**Risques absents du brief**

| Risque | Preuve | Effet |
|---|---|---|
| La fuite d'isolation existe à deux endroits | `active_planner/verifier.rs:808` et `active_planner/store_ops.rs:991` `[lu]` | Corriger `verifier.rs` seul laisse passer `skip_step` (`active_planner/store_ops.rs:834,844`) |
| Un plan ne s'écrit que dans la chaîne active | `active_planner/store.rs:263-266` `[lu]` | « Continuer auto » échoue pour un projet d'une autre niche |
| Session Google expirée sans repli : seul un jeton **enregistré** est vérifié, et il expire après 7 jours en mode Testing | `google_drive/auto_sync.rs:39-41,57`, `google_drive/oauth.rs:420` `[lu]` | La boîte peut se couper chaque semaine, même avec Drive Desktop prêt |
| Deux fichiers Drive de même nom s'écrasent dans l'inventaire | clé = chemin, `google_drive/api_v3.rs:613` `[lu]` | Un rapport peut disparaître sans message |

## 1. Zéro Import/Export manuel : boîte Drive _vision_inbox (.json + .zip) & vérifications Cargo/Drive

**Je valide la suppression des boutons.** Le cas bloquant est réel : session API expirée. Le surveillant doit alors essayer lui-même Drive Desktop. Si les deux échouent, la ligne affiche « Drive déconnecté — Reconnecter » et accepte un fichier déposé dessus. Hors panne, rien ne s'affiche. La CLI garde `vision import`.

**Réponses vérifiées**

- **`zip` : déjà présent.** Version 9.0.0, `deflate` seul (`backend/desktop/Cargo.toml:39`), dans le binaire Windows (`Cargo.toml:113`) et dans `tc-studio` (`crates/tc-studio/Cargo.toml:22`).
- **Extraction sûre : modèle existant** dans `sites/browser_extensions.rs:742-790` (nombre d'entrées, liens symboliques, `enclosed_name`, taille réellement décompressée). En tirer un utilitaire commun, sans copie. Limites : 50 entrées, 5 Mo par JSON, 50 Mo au total, `.json` seulement, chemins de l'archive jamais utilisés.
- **Nom `_vision_inbox` : accepté** par `validate_folder_name` (`google_drive/desktop_folder.rs:262-275`). Côté API, le dossier est cherché par nom sous la racine (`api_v3.rs:213-251`).
- **Droits : suffisants.** L'accès Drive complet (`oauth.rs:25`) rend visibles les fichiers créés par Gemini Web.
- **Fichier à la racine de la boîte : illisible aujourd'hui.** Les deux moteurs l'écartent (`desktop_folder.rs:339`, `api_v3.rs:571`).

**Une méthode suffit, si elle ne s'appuie pas sur `read_file`.** Côté API, `read_file` ne lit que le dernier inventaire (`api_v3.rs:1074-1084`), sans les fichiers écartés. Je préfère deux méthodes, sans toucher à `list_project_files` :

```rust
fn list_inbox(&self, folder: &str) -> Result<Vec<InboxEntry>, String>; // id, name, size, sha256, modified_ms
fn read_inbox(&self, folder: &str, id: &str) -> Result<Vec<u8>, String>; // id Drive, ou nom côté Desktop
```

L'identifiant règle aussi les doublons de nom ; `list_children` (`api_v3.rs:352-368`) le fournit déjà, avec l'empreinte.

**Règles du surveillant**

- Actif tant qu'une mission copiée n'a pas de rapport accepté, toutes les 20 à 30 s, dans l'application seule.
- Drive Desktop : taille et date identiques sur deux passages, puis JSON ou ZIP lisible. API : l'empreinte annoncée doit égaler celle des octets reçus.
- Unicité SQL sur l'empreinte : un fichier relu ne produit rien.
- **Le projet vient de la ligne `missionId` en base, jamais du `projectFolderId` écrit dans le JSON.** Une différence entraîne un rejet visible.
- Ne rien effacer sur Drive : le trait n'a pas de suppression (`google_drive/backend.rs:16-41`), un registre suffit.

**Format conseillé : un `.json` par vidéo, déposé dès qu'il est prêt.** Un ZIP final perd tout si le chat s'arrête avant la fin ; il reste accepté. Un Google Doc n'est lisible que par l'API (`desktop_folder.rs:13`).

**À prouver avant V3** : un vrai dépôt `.json`, puis `.zip`, par Gemini Web dans ce dossier. Non testé à ce jour.

## 2. File de Missions Cloud multi-projets, « Tout copier » & médias Drive à côté du prompt

**Stockage : table SQLite `vision_missions` dans la base globale**, avec compte, chaîne et projet sur chaque ligne, comme `radar_videos` (`creators_radar/store.rs:173-201`). Un dossier de fichiers ne permet pas de réserver une mission sans course. Prompts et rapports restent dans `project/<id>/production/vision/<missionId>/`.

**Mise à jour instantanée** : la base fait foi, l'événement dit seulement « relis ». L'application diffuse `vision.queue.changed` ; la CLI passe par `notify_event` (`crates/tc-core/src/events/cli_notify.rs`), qui ignore sans erreur les messages de plus de 64 Ko. Envoyer donc des identifiants, jamais le prompt.

**La file lit toutes les niches, mais l'application au plan reste limitée.** Un rapport peut toujours être classé. Modifier le plan ou une décision exige la chaîne active (`active_planner/store.rs:263-266`, `autopilot/store_decisions.rs:355-377`). Pour les autres niches : « Rapport prêt, appliqué à l'ouverture de la niche ». Ne jamais changer la chaîne active en arrière-plan : les agents la partagent.

**Taille des lots `[jugement, à mesurer]`**

| Contenu | Par message | Raison |
|---|---|---|
| Liens YouTube | 3 missions, 30 min cumulées | Au-delà, la réponse se partage entre trop de vidéos |
| Vidéo d'au moins 8 min à surpasser | 1 mission | Hook et tranches complètes |
| MP4 joints | 1 mission | Gemini sans abonnement : 5 min de vidéo au total et 10 fichiers ([aide Google](https://support.google.com/gemini/answer/14903178)) |

« Copier tout (9) » devient **« Copier le lot 1/3 »**, puis le bouton propose le lot 2. Un lot = une nouvelle conversation, sans mélange entre vidéos. Un MP4 de 8 min dépasse la limite gratuite : Rust prépare des parties de moins de 5 min, avec leur décalage de temps écrit dans le prompt.

**Contenu copié** : le prompt complet, pas un simple lien Drive que le chat pourrait mal lire. Les textes longs vont dans un fichier joint.

**Médias : le disque d'abord.** Sur ce PC, l'envoi préalable vers Drive n'apporte rien à une pièce jointe manuelle.

- Rust place tout dans `production/vision/<missionId>/a_joindre/`, avec des noms ordonnés : `1_hook_30s_360p.mp4`, `2_video_partie1_360p.mp4`.
- La ligne affiche nom, durée, taille, puis **« Ouvrir le dossier »**. L'utilisateur glisse les fichiers dans le chat.
- Commande à créer, limitée aux dossiers de mission ; précédent : `editing_studio/workspace/composition_editor/clip_clipboard.rs:912-914`.
- **« Ouvrir dans Drive »** reste en second choix. `write_file` accepte déjà `_vision_outbox`, mais l'ouverture ne vise qu'un dossier de projet (`ui_bridge/drive.rs:334`).

## 3. Références YouTube vs TikTok (vérification creators_radar)

**État du code `[lu]`**

- TikTok est une référence « à regarder » : ni vues, ni durée (`creators_radar/store_tiktok.rs:1-4`), enregistrée avec `is_short=1`.
- oEmbed peut donner titre, auteur et miniature, jamais la vidéo (`tiktok_oembed.rs:3-5`).
- Aucun champ ne relie une vidéo du radar à un fichier local.
- **Piège** : le pack de références exclut tout `is_short` (`reference_pack.rs:202`). Un TikTok épinglé n'alimentera donc jamais seul une mission.

**Traitement proposé**

| Source | API gratuite | Chat | État initial |
|---|---|---|---|
| YouTube public | URL directe | URL directe | `queued` |
| YouTube privé, supprimé ou refusé | Fichier local | Fichier joint | `needs_media` |
| TikTok sans fichier | Impossible | Impossible | `needs_media`, badge **« MP4 local requis »** |
| TikTok avec fichier, ou vidéo locale | Fichier envoyé | Fichier joint | `queued` |

1. L'association URL ↔ fichier vit dans `vision_mission_assets`, pas dans le radar : un MP4 sert ainsi à plusieurs missions.
2. Bouton « Associer un MP4 » : médias déjà importés d'abord, puis disque. L'utilisateur confirme, car un nom ne prouve pas la correspondance.
3. Une récupération par yt-dlp est envisageable : l'outil accepte une source quelconque (`tools/scene_media_processor.py:254-279`). **Je ne l'ai pas essayée sur TikTok.** Un seul essai, puis le badge ; jamais une condition de réussite.
4. Le rapport TikTok ajoute : cadrage vertical, zones masquées, première seconde, boucle de fin. Son rythme ne vaut pas pour un documentaire.

## 4. Interrupteur « Continuer auto » & isolation verifier.rs / review_policy.rs

**Je valide le principe : si l'humain l'autorise, ce n'est plus une validation usurpée.** L'interrupteur dit au plan de ne pas attendre ; il ne fabrique jamais une réponse humaine.

**Le défaut actuel dépasse la vision `[déduit]`.** Sans carte liée, une étape accepte toute décision résolue de la même phase. Les étapes 15, 16 et 17 partagent `benchmark_audit` (`niche_forge/compiler.rs`). Une carte résolue pour l'étape 15 peut donc ouvrir la revue humaine 16.

**Correction** : une fonction commune aux deux endroits. Une carte non liée ne compte que si :

- son titre contient la clé de l'étape ; ou
- sa phase **et** son type correspondent à `step.decision_kind`.

Une carte `provide_asset` ne pourra plus ouvrir une porte `review_segment`. Tests : clôture, saut d'étape, ancien plan.

**Où brancher : réglage séparé `vision_policy_v1`**, dans `app_settings` comme `storyboard.pause_mode.<projet>` (`review_policy.rs:273`). Priorité : mission, puis projet, puis global. `ReviewPolicy` refuse les champs inconnus (`niche_forge/store_skills.rs:933`) et une lecture ratée revient sans message aux valeurs par défaut (`review_policy.rs:10-16`). Un ancien exécutable perdrait donc toute la politique `[déduit]`.

**Ce que « Oui » autorise**

| Situation | Non (défaut) | Oui |
|---|---|---|
| `partial`, `rejected`, JSON illisible | Complément demandé, puis attente | Identique : jamais de suite |
| `accepted`, aucun P0/P1 | Attente | Mission close, l'agent continue |
| `accepted`, P0/P1 | Attente | Une étape groupée de corrections, puis nouveau contrôle |
| P0 encore présent après 2 cycles | Attente | **Attente** |
| Avis du modèle contredit par une mesure locale | Attente | Point écarté et signalé |
| Export final | Règle existante | Inchangé (`review_policy.rs:138-140`) |

**Étape 16 : second réglage distinct**, « La revue Cloud remplace ma revue des segments », sur Non par défaut. Aujourd'hui, la porte est toujours posée (`review_policy.rs:124-125`). Sur Oui, le plan retire cette porte avec une trace (réglage, date, empreinte du rapport). Il ne résout aucune carte.

**`niche_style` et `niche_skill` : jamais écrits par cet interrupteur.** Une erreur toucherait toutes les vidéos suivantes. Ce sont des propositions groupées, validées en un clic, qui ne passent pas par la promotion immédiate de `review_batch.rs:294`. Un skill limité au projet peut être écrit sur Oui.

## 5. Automate d'états Moteur 1 <-> Moteur 2 (anti race-condition)

| État | Sens | Sorties |
|---|---|---|
| `needs_media` | Fichier manquant | `queued` |
| `queued` | Prête pour l'API | `running_api`, `ready_chat` |
| `running_api` | Réservée par l'API, bail de 10 min renouvelé | `validating`, `ready_chat` (429), `queued` (panne) |
| `ready_chat` | Visible dans **« À copier »** | `in_chat`, `running_api` |
| `in_chat` | Copiée, réservée 24 h au chat | `validating`, `ready_chat` |
| `validating` | Contrôle qualité | `accepted`, `partial`, `rejected` |
| `partial` / `rejected` | Micro-prompt ciblé, 2 essais au plus | `queued`, `ready_chat`, `waiting_human` |
| `accepted` | Rapport classé | `applied`, `waiting_human` |
| `waiting_human` | Interrupteur sur Non, ou limite atteinte | `applied`, `cancelled` |
| `applied`, `cancelled` | Fin | — |

**Règles contre la course**

1. **Réservation en une seule requête** : `UPDATE … SET state='in_chat', attempt=attempt+1 WHERE mission_id=? AND state='ready_chat'`. Précédent : `autopilot/store_decisions.rs:269`.
2. **Copier réserve d'abord, puis remplit le presse-papiers.** Si la copie échoue, la réservation est rendue. Un lot = une transaction.
3. **Quota revenu** : l'API reprend `queued` et `ready_chat`, jamais `in_chat`. L'utilisateur garde « Rendre à l'API » et « Recopier ».
4. **File affichée à l'écran** : l'API attend 2 min avant de reprendre une ligne `ready_chat`.
5. **Après 24 h sans retour**, la ligne revient avec la mention « déjà copiée hier ».
6. **Rapport en retard** : `missionId`, tentative et empreinte de la vidéo sont contrôlés. Si un rapport est déjà accepté, le nouveau est archivé `superseded`. Il n'écrase rien.
7. **Application unique** : clé `(missionId, reportSha256)`.
8. **Vidéo remontée entre-temps** : l'empreinte diffère, le rapport est archivé sans être appliqué.

## 6. Plan V0 -> V5 consolidé (prêt pour MASTER-PLAN.md) & Anti-priorités Round 2

| Lot | Contenu ajouté ou déplacé | Taille | Preuve de fin |
|---|---|---|---|
| **V0** Vérité et isolation | Correctifs du Round 1 ; porte humaine corrigée aux **deux** endroits | S | Une carte d'une autre étape n'ouvre plus la 16, en clôture comme en saut |
| **V1** Contrat et état | Rapport en tranches, validateur ; tables missions, pièces et tentatives ; automate | M | Deux réservations simultanées : une seule gagne ; rapport creux refusé |
| **V2** API gratuite | YouTube, MP4 local et TikTok avec fichier ; quota ; prévisualisation légère | M | 3 vraies vidéos, une par source, acceptées sans clic |
| **V3a** File Cloud | Liste multi-niches, copie par lots, dossier `a_joindre`, badge TikTok, dépôt de secours | M | Une mission copiée disparaît aussitôt de « À copier » |
| **V3b** Retour Drive | `list_inbox`/`read_inbox`, `.json` puis `.zip`, surveillant | M | Aller-retour réel avec Gemini Web, sur l'API puis Drive Desktop |
| **V4** Continuer auto | `vision_policy_v1`, réglage séparé pour l'étape 16, application différée hors niche active | M | Chaque ligne du tableau de la section 4 testée, Oui et Non |
| **V5** Skill et cache | Skill unique, références réutilisées par niche, documentation | S | Nouvelle session d'agent réussie sans aide |

Avec le dépôt de secours, V3a est utile seul. V4 dépend de V0.

**Anti-priorités**

- Envoi automatique de chaque MP4 sur Drive : rien ne le vide.
- Pilotage automatique de Gemini Web : l'API gratuite rend déjà ce service.
- Résolution d'une carte humaine par un rapport, même sur Oui.
- Téléchargeur TikTok obligatoire.

**Décisions attendues de l'utilisateur**

1. Lots de 3 liens YouTube au plus, ou une seule vidéo par message pour un détail maximal ? Je conseille **une seule pour une vidéo à surpasser, 3 pour de simples références**.
2. Le second réglage de l'étape 16 : le livrer en V4, ou attendre quelques rapports réels ? Je conseille **de le livrer sur Non**.
3. L'application Google Cloud est-elle encore en mode Testing ? Si oui, garder Drive Desktop configuré, ou accepter une reconnexion chaque semaine.
