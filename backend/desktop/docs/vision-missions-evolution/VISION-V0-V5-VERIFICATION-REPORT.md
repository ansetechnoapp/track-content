# Vision V0 à V5 : bilan de vérification et de correction

Date : 29/12/2026. Base : `1c95a941`, branche `main`, un essai réel court avec Gemini (partie 6).

## 1. Résultat

**La porte de maintenance est à 6/6 PASS, FAIL 0, WARN 0, sur le code définitif.** `maintenance-gate-report.md` est daté du 29/12/2026 à 19:12.

Les 10 points demandés sont corrigés et testés. Une mission ne se ferme plus que lorsque chaque vidéo est décrite en entier : Hook seconde par seconde, puis vidéo entière ou tranches de 4 minutes.

## 2. Portes de maintenance

| Porte | État | Détail |
|---|---|---|
| 1. Hygiène | PASS | aucun reste |
| 2. Modularité | PASS | Rust > 200 Ko : 0 ; interface > 45 Ko : 0 |
| 3. Compilation | PASS | 0 erreur |
| 4. Clippy `-D warnings` | PASS | 0 avertissement |
| 5. Tests | PASS | 2 731 réussis, 0 échec, 5 ignorés |
| 6. Interface | PASS | 0 erreur svelte-check ; JS d’entrée 91,5 Ko (limite 205 Ko) |

- Il y a 18 tests de plus qu’avant les correctifs (2 713). Ils couvrent les correctifs, surtout dans `src/vision_missions/tests_completion.rs`.
- `svelte-check` garde 3 avertissements d’accessibilité, sans effet sur la porte, dans des fichiers que ce lot ne touche pas.
- Binaire : `backend/desktop/target/debug/track-content-desktop.exe`, 96 882 688 octets, reconstruit à 19:15 avec la reprise sur 503. Ton logiciel était ouvert pendant la dernière passe : elle a été compilée dans un dossier séparé, supprimé ensuite.

## 3. Les 10 points

| Point | Avant | Maintenant |
|---|---|---|
| 1. Plusieurs vidéos, plusieurs tranches | le premier rapport fermait la mission | `accepted` seulement quand `validate_assembled_report` valide chaque vidéo, avec sa propre durée ; codes de contrôle exigés pour nos vidéos seulement ; `report.json` et `report.md` par vidéo |
| 2. API | première vidéo, un seul appel | toutes les vidéos incomplètes : `01-hook` à 5 images/s, puis `00-global` ou tranches de 240 s à 2 images/s ; sur 429, passage à « À copier » en gardant les tranches reçues |
| 3. « Appliquer » | jamais possible avec les réglages par défaut | `manual_approval` accepte `accepted` et `waiting_human` ; si l’étape ne peut pas être ajoutée au plan, la mission reste en attente avec la raison |
| 4. Consigne et schéma | champs et valeurs non décrits | tout est décrit, avec un exemple produit par les types Rust eux-mêmes ; `fabrication` accepte les synonymes courants |
| 5. Aperçu et `a_joindre/` | FFmpeg livré jamais trouvé, anciens fichiers gardés | FFmpeg du logiciel, police Windows nommée, fichiers remis à jour, morceaux de moins de 5 min joints à la place de la vidéo entière |
| 6. `_vision_inbox` | fichier noté avant d’être lu | JSON lu d’abord ; 5 essais, puis `ingested` ou `malformed` |
| 7. Quota 429 | limite par minute prise pour la journée | blocage du jour seulement si la réponse parle d’une limite journalière |
| 8. Sécurité et écran | accord possible sans l’utilisateur | verrou PIN sur `vision.apply` et `vision.policy.set` ; mots de l’utilisateur exigés en CLI ; choix de la vidéo et onglets dans le Verdict ; « Copier le lot » limité aux missions affichées |
| 9. Hygiène | commentaires perdus, 500 lignes d’espacement | tous les commentaires replacés ; `PopoverHost.svelte` : 10 lignes ajoutées, 4 retirées |
| 10. Revalidation | rapport de porte daté d’avant | voir partie 2 |

## 4. Corrigé en plus, sur le même parcours

Ces défauts auraient bloqué l’usage réel des 10 points :

- **Bouton « Vérifier _vision_inbox » :** avec Drive Desktop, il ne lisait jamais rien, car il faut deux passages identiques et chaque clic repartait de zéro. Il fait maintenant les deux.
- **Missions incomplètes ou refusées :** elles n’avaient plus aucun bouton. On peut relancer l’API ou copier le complément ; la consigne ne demande alors que les tranches manquantes.
- **Vidéos verticales :** l’aperçu faisait 202 px de large au lieu de 360.
- **Aperçu d’un montage modifié :** le nouveau rendu écrasait le fichier d’une mission en attente, dont les codes ne correspondaient plus. Il y a maintenant un fichier par version.
- **Longues vidéos :** le filtre FFmpeg dépassait la longueur de commande acceptée par Windows. Il passe alors par un fichier.
- **Deux tranches reçues en même temps :** l’enregistrement se fait sous un verrou, pour qu’aucune ne soit oubliée.
- **Lecture par l’API :** elle tourne en arrière-plan ; l’écran suit l’avancement.
- **`report.md` et `vision show` :** ils contiennent maintenant le son, le style, la rétention, les notes verticales et le détail des plans.

## 5. Choix à connaître

- `vision apply <id>` sans accord suit la politique. Pour appliquer une mission en attente, un agent doit fournir `--user-authorization "<tes mots>"`. Même règle avec `desktop rpc vision.apply`.
- Un rapport d’une autre niche est gardé, mais pas appliqué tout seul : il faut ouvrir la niche, puis cliquer sur « Appliquer ».
- « La revue Cloud remplace l’étape 16 » reste une préférence sans effet. L’infobulle le dit. Un vrai remplacement demanderait de modifier le plan actif.

## 6. Essais

Tous sur une base isolée, avec des rapports fabriqués.

### CLI

| Essai | Résultat |
|---|---|
| activer l’accord API ou la suite auto sans tes mots | refusé |
| `apply` simple, réglages par défaut | mission en attente de ton accord |
| `apply` avec accord, projet sans plan | rien d’appliqué, raison affichée, mission toujours en attente |
| mission de 3 vidéos, dont une de 5 min : 7 tranches | reste ouverte jusqu’à la septième, puis `accepted` ; 3 dossiers avec `report.json` et `report.md` |
| `apply` avec accord sur cette mission | `applied` |
| `run` sans accord API | passe à « À copier », rien n’est envoyé |
| copie d’une mission commencée | la consigne ne demande que les tranches manquantes |
| `vision list`, `vision policy get`, `agent schema show vision-mission-ensure-request.v1` | code 0 |

L’ajout réussi de l’étape dans un vrai plan n’a été testé qu’avec un plan simulé, dont la demande est relue par le lecteur du plan actif.

### Écran

Logiciel ouvert dans un bac à sable, puis supprimé. File Cloud, « Appliquer », choix de la vidéo et onglets du Verdict répondent, sans erreur dans la page. Deux défauts vus à l’écran ont été corrigés : le Verdict s’ouvrait hors de vue en bas de la file, et la liste des vidéos était illisible. L’écran a été essayé dans Gouvernance, pas dans le Studio ni dans la Toile.

### FFmpeg

La bande de contrôle est gravée avec le FFmpeg du logiciel, en horizontal et en vertical, y compris avec 40 minutes de codes. Un test automatique le vérifie.

### Essai réel Gemini (29/12/2026, avec ton accord)

Vidéo YouTube publique de 19 s (« Me at the zoo »), modèle `gemini-3.8-flash`, API gratuite, base isolée. Rien de tes projets n’a été envoyé.

| Essai | Résultat |
|---|---|
| 1 et 2 | refus de Google (503, modèle surchargé), puis erreur réseau : mission dans « À copier », rien de perdu |
| 3 | rapport accepté : `stamp_identity`, `validate_report_part` et `validate_assembled_report` passent ; `report.json` et `report.md` écrits |

Le rapport reçu décrit 19 secondes une par une, avec les paroles exactes du début. Au troisième essai, la passe `01-hook` à 5 images/s n’a pas abouti ; la passe globale à 2 images/s a suffi à compléter le rapport. **La passe Hook n’est donc pas encore validée sur une vraie réponse.**

Ajustement tiré de l’essai : sur un 500 ou un 503, la même passe est redemandée après 10 s puis 30 s. Un 429 n’est jamais repris. Un test le vérifie sans réseau.

## 7. Non vérifié

- passe `01-hook`, envoi d’un fichier MP4 et vidéo de plus de 4 minutes avec le vrai Gemini ;
- lecture réelle de `_vision_inbox` sur Google Drive ;
- aperçu 360p d’un vrai montage : seule la bande de contrôle a été gravée avec FFmpeg, sur une image de test.

## 8. Limites connues

- L’heure du Pacifique est fixée à UTC-8 dans `quota.rs` : le quota se remet à zéro avec une heure d’écart en été.
- `pnpm run desktop:rpc-catalog` modifie encore les paramètres d’autres méthodes : ne pas le lancer sans relire son résultat. Les protections des 618 méthodes sont identiques dans le catalogue et le générateur.

## 9. Contraintes

- `Cargo.toml`, `Cargo.lock`, les deux `package.json` et les deux `pnpm-lock.yaml` : empreintes inchangées.
- Commit sur `main` après l’essai réel, sans envoi (`push`).
- `frontend/desktop-ui/dist` est reconstruit : 85 anciens fichiers supprimés, 88 nouveaux, à commiter ensemble.
- La fiche `cloud_vision_inspiration_audit` est à jour et exportée dans `.agents/skills`. Cet export ouvre ta vraie base, comme d’habitude.

## 10. Tailles des fichiers

### Nouveaux fichiers

| Fichier | Octets |
|---|---:|
| `.agents/skills/tc-domain-pipeline-and-audit/references/cloud_vision_inspiration_audit.md` | 5 251 |
| `backend/desktop/docs/architecture-review/CLOUD-VISION-INSPIRATION-CLOUD-BRIEF.md` | 20 183 |
| `backend/desktop/docs/architecture-review/CLOUD-VISION-INSPIRATION-LOCAL-OPINION.md` | 23 980 |
| `backend/desktop/docs/architecture-review/CLOUD-VISION-INSPIRATION-ROUND2-CLOUD-BRIEF.md` | 14 364 |
| `backend/desktop/docs/architecture-review/CLOUD-VISION-INSPIRATION-ROUND2-LOCAL-OPINION.md` | 15 999 |
| `backend/desktop/docs/vision-missions-evolution/MASTER-PLAN.md` | 3 394 |
| `backend/desktop/resources/editing-studio/workflow-skills/cloud_vision_inspiration_audit.json` | 1 552 |
| `backend/desktop/resources/editing-studio/workflow-skills/cloud_vision_inspiration_audit.md` | 3 526 |
| `backend/desktop/schemas/vision-mission-ensure-request.v1.schema.json` | 2 698 |
| `backend/desktop/schemas/vision-report-part.v1.schema.json` | 10 949 |
| `backend/desktop/src/agent_cli/vision.rs` | 12 050 |
| `backend/desktop/src/agent_registry/catalog_cli_vision.rs` | 11 614 |
| `backend/desktop/src/ui_bridge/vision.rs` | 24 598 |
| `backend/desktop/src/vision_missions/assembly.rs` | 21 951 |
| `backend/desktop/src/vision_missions/batch_queue.rs` | 11 166 |
| `backend/desktop/src/vision_missions/contract.rs` | 18 789 |
| `backend/desktop/src/vision_missions/engine_gemini.rs` | 19 766 |
| `backend/desktop/src/vision_missions/facts.rs` | 8 244 |
| `backend/desktop/src/vision_missions/inbox_watcher.rs` | 20 755 |
| `backend/desktop/src/vision_missions/inbox_zip.rs` | 3 433 |
| `backend/desktop/src/vision_missions/mod.rs` | 3 459 |
| `backend/desktop/src/vision_missions/niche_cache.rs` | 7 052 |
| `backend/desktop/src/vision_missions/policy.rs` | 6 870 |
| `backend/desktop/src/vision_missions/preview.rs` | 11 815 |
| `backend/desktop/src/vision_missions/quota.rs` | 5 701 |
| `backend/desktop/src/vision_missions/rubric.rs` | 16 796 |
| `backend/desktop/src/vision_missions/runner.rs` | 18 505 |
| `backend/desktop/src/vision_missions/store.rs` | 43 594 |
| `backend/desktop/src/vision_missions/tests.rs` | 15 043 |
| `backend/desktop/src/vision_missions/tests_completion.rs` | 23 690 |
| `backend/desktop/src/vision_missions/tests_wave2.rs` | 7 498 |
| `backend/desktop/src/vision_missions/validate.rs` | 20 447 |
| `frontend/desktop-ui/src/components/vision/VisionMissionQueuePanel.svelte` | 17 133 |
| `frontend/desktop-ui/src/components/vision/VisionVerdict.svelte` | 9 425 |
| `frontend/desktop-ui/src/lib/visionMissions.svelte.ts` | 14 577 |

### Fichiers modifiés (hors `dist`)

| Fichier | Octets |
|---|---:|
| `.agents/skills/tc-domain-live-scene-and-motion/references/visual_production_director.md` | 8 365 |
| `.agents/skills/tc-domain-packaging-and-niche/references/niche_bootstrap_factory.md` | 6 596 |
| `.agents/skills/tc-domain-pipeline-and-audit/SKILL.md` | 1 260 |
| `.agents/skills/tc-domain-pipeline-and-audit/references/skill_postmortem_evolution.md` | 3 495 |
| `.agents/skills/tc-domain-pipeline-and-audit/references/ypp_retention_anti_slop_audit.md` | 3 866 |
| `backend/desktop/agent-control/rpc-catalog.mjs` | 5 186 |
| `backend/desktop/crates/tc-agent-cli/src/lib.rs` | 1 301 |
| `backend/desktop/crates/tc-studio/src/lib.rs` | 1 817 |
| `backend/desktop/docs/maintenance-gate-report.md` | 2 553 |
| `backend/desktop/resources/editing-studio/visual-skills/visual_production_director.md` | 5 794 |
| `backend/desktop/resources/editing-studio/workflow-skills/niche_bootstrap_factory.md` | 5 357 |
| `backend/desktop/resources/editing-studio/workflow-skills/skill_postmortem_evolution.md` | 2 425 |
| `backend/desktop/resources/editing-studio/workflow-skills/ypp_retention_anti_slop_audit.md` | 2 447 |
| `backend/desktop/schemas/ui-rpc-methods.v1.json` | 60 460 |
| `backend/desktop/src/active_planner/store_ops.rs` | 34 149 |
| `backend/desktop/src/active_planner/verifier.rs` | 39 398 |
| `backend/desktop/src/agent_cli/creators.rs` | 15 940 |
| `backend/desktop/src/agent_cli/mod.rs` | 79 208 |
| `backend/desktop/src/agent_cli/schemas.rs` | 52 353 |
| `backend/desktop/src/agent_registry/mod.rs` | 17 056 |
| `backend/desktop/src/agent_registry/tests.rs` | 28 696 |
| `backend/desktop/src/creators_radar/mod.rs` | 6 941 |
| `backend/desktop/src/creators_radar/reference_pack.rs` | 24 134 |
| `backend/desktop/src/desktop_main.rs` | 13 370 |
| `backend/desktop/src/editing_studio/skills_export.rs` | 21 410 |
| `backend/desktop/src/editing_studio/workflow_delivery_skills.rs` | 7 123 |
| `backend/desktop/src/google_drive/backend.rs` | 2 315 |
| `backend/desktop/src/google_drive/desktop_folder.rs` | 17 724 |
| `backend/desktop/src/niche_forge/compiler.rs` | 28 604 |
| `backend/desktop/src/ui_bridge/creators_radar.rs` | 20 926 |
| `backend/desktop/src/ui_bridge/handlers.rs` | 28 582 |
| `backend/desktop/src/ui_bridge/mod.rs` | 61 648 |
| `backend/desktop/src/ui_bridge/studio_comparison.rs` | 13 777 |
| `backend/desktop/src/workspace_leases/guard.rs` | 8 797 |
| `frontend/desktop-ui/src/components/PopoverHost.svelte` | 29 886 |
| `frontend/desktop-ui/src/components/governance/GovernanceScreen.svelte` | 8 267 |
| `frontend/desktop-ui/src/components/planner/PlannerNicheForgeView.svelte` | 15 737 |
| `frontend/desktop-ui/src/components/planner/PlannerReviewPolicyBar.svelte` | 9 362 |
| `frontend/desktop-ui/src/components/screens/settings/SettingsDriveTab.svelte` | 17 310 |
| `frontend/desktop-ui/src/components/screens/settings/SettingsOverviewTab.svelte` | 9 401 |
| `frontend/desktop-ui/src/components/studio/StudioComparisonView.svelte` | 16 214 |
| `frontend/desktop-ui/src/lib/comparison.svelte.ts` | 14 874 |
| `frontend/desktop-ui/src/lib/state/shellPushHandlers.ts` | 8 960 |
