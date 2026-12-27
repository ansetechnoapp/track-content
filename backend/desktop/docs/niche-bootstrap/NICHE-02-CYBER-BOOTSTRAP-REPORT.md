# Rapport d'Exécution — Bootstrap Niche #2 : Cyber-Enquêtes & Défense Numérique

Date : 2026-12-15  
Exécutant : Binaire debug natif `native/track-content-desktop/target/debug/track-content-desktop.exe` (0 modification de code source, sans `pnpm dev`).

---

## 1. Chaîne Créée & Active

- **`channelId` :** `ch_497012770e2e45868cc1f3b02a1e0512`
- **`name` :** `Cyber-Enquêtes & Défense Numérique`
- **`slug` :** `cyber-enquetes-defense`
- **`accountId` :** `acc_default` (non verrouillé)
- **Statut `sync-dna` :** exécuté et synchronisé (`styleStatus: "ready"`, `styleVersion: 1`, `hasCompiledTemplate: true`, `templateStepCount: 18`)
- **Protection Niche #1 :** confirmée intacte (`ch_0f59776a24104fa592f449b650392ae9`, `Business & Tech — Enquêtes & Stratégies`, `projectCount: 1`, projet EP01 ASML `00000017` inchangé).

---

## 2. Import des 6 Chaînes de Référence (`niche-forge channels import-batch`)

`readyForMultiCreatorSynthesis: true` (`addedCount: 6`, `failedCount: 0`, `synced: true`, `syncWarnings: []`).

| # | `input` | `status` | `creatorId` | `title` | Warnings |
| :-: | :--- | :--- | :--- | :--- | :--- |
| 1 | `https://www.youtube.com/@Micode` | `added` | `cr_cdb6f24a923a4df3898976957aeea841` | Micode | Aucun |
| 2 | `https://www.youtube.com/@BarelySociable` | `added` | `cr_05a930f3d42741fe96008c6ef13b3f48` | Barely Sociable | Aucun |
| 3 | `https://www.youtube.com/@JackRhysider` | `added` | `cr_39848233002f4657a52f197ef10e6eeb` | Jack Rhysider | Aucun |
| 4 | `https://www.youtube.com/@Fireship` | `added` | `cr_4619a960096246c19dc293a05ae64f18` | Fireship | Aucun |
| 5 | `https://www.youtube.com/@Computerphile` | `added` | `cr_3b438dafb6d1404ca8f8cfa109ec7d7d` | Computerphile | Aucun |
| 6 | `https://www.youtube.com/@MentalOutlaw` | `added` | `cr_27d00706fb674183821b87bc897125b7` | Mental Outlaw | Aucun |

---

## 3. Style Personnalisé (`niche_style_profiles`)

- **`profileId` :** `sty_d490f69219f14e25bc26b89b51e98003`
- **`version` :** `1`
- **`status` :** `ready`
- **`defaultWorldId` :** `tech_neon` (strictement distinct de `noir_investigation` utilisé par Niche #1)
- **Créateurs source retenus :** les 6 créateurs ci-dessus avec `adoptedStrengths` distinctes.
- **Repères chiffrés :**
  - `hookFormula.targetDurationSec`: `15`
  - `pacingRules.targetCutIntervalSec`: `3.0`, `maxStaticSpanSec`: `3.5`, `maxSilenceMs`: `350`, `chapterBeatIntervalSec`: `80`
  - `visualGrammar`: `motionRatioPct: 40`, `brollRatioPct: 35`, `stage25dRatioPct: 25`
  - `audioSignature`: `targetLufs: -14.0`, `musicDuckingDb: -17.0`, `sfxDensity: "high"`
  - `narrativeArc.rehookCadenceSec`: `65`
  - `thumbnailFormula.maxWords`: `3`
- **`avoidRules` (6 garde-fous) :**
  1. `100 % défensif et analytique : jamais de tutoriel de piratage, de commande d'exploit reproductible ni de lien vers un outil malveillant.`
  2. `S'appuyer exclusivement sur des rapports publics vérifiables (ANSSI, CISA, CERT, DOJ, post-mortems officiels) ; aucune donnée privée non publique.`
  3. `Aucun plan visuel statique supérieur à 3,5 s ; zéro diaporama d'images fixes.`
  4. `Aucun extrait tiers non transformé ni lecture mot à mot d'un article.`
  5. `Ne jamais copier la structure, la voix ou l'habillage d'un seul créateur source.`
  6. `Activer systématiquement le contrôle de déclaration contenu synthétique YouTube en cas de voix de synthèse ou de visuels générés par IA.`

---

## 4. Niche Skill Pack (7 Skills Actifs)

| # | `phase` | `slug` | `priority` | `extendsGlobalSkills` | Règles | `autoChecks` |
| :-: | :--- | :--- | :-: | :--- | :-: | :--- |
| 1 | `ideation` | `cyber-angle-compliance` | 90 | `broll_insert` | 3 | `non_empty_artifact` |
| 2 | `script` | `cyber-hook15-chronology` | 90 | `audio_expressive_tags`, `punch_in_zoom` | 3 | `non_empty_artifact`, `min_word_count` (`>= 1350`) |
| 3 | `audio` | `cyber-voice-tension-lufs` | 85 | `gemini_tts_voice`, `audio_normalization_lufs`, `audio_ducking_auto` | 3 | `composition_exists`, `min_audio_clip_count` (`>= 1`), `target_lufs_range` (`[-14.5, -13.5]`) |
| 4 | `visuals` | `cyber-diagrams-ui-shotlist` | 85 | `broll_insert`, `split_screen_ab` | 3 | `non_empty_artifact` |
| 5 | `assembly` | `cyber-stage-pacing-35` | 95 | `jump_cut_silence`, `punch_in_zoom`, `match_cut_transition` | 3 | `max_static_span_sec` (`<= 3.5`), `zero_clip_overlap`, `has_world_applied`, `min_clip_count` (`>= 15`) |
| 6 | `benchmark_audit` | `cyber-policy-pacing-audit` | 80 | `audio_normalization_lufs`, `jump_cut_silence` | 3 | `max_static_span_sec` (`<= 3.5`), `zero_clip_overlap` |
| 7 | `delivery` | `cyber-thumb-3words-packaging` | 80 | `punch_in_zoom` | 3 | `non_empty_artifact` |

---

## 5. Gabarit Compilé (`niche_plan_templates`)

- **`templateId` :** `tpl_124765e4d8b248458a27c6199503a88a`
- **`version` :** `1`
- **Étapes totales :** `18` (`completedSteps: 0`)
- **Jalons humains :** `4` (`idea_angle_selection`, `human_segment_review`, `thumbnail_variants_creation`, `final_export_and_archive`)

---

## 6. Plan Chaîne (`channel-plan board`)

### 4 Piliers
| `pillarId` | `slug` | `targetSharePct` | `priority` |
| :--- | :--- | :-: | :-: |
| `cpl_a10e1828e54e42d6846393cdab3cae76` | `anatomie-cyberattaques` | 35 % | 95 |
| `cpl_b8e6d40f13684be7bc9e5730284cf72d` | `arnaques-ingenierie-sociale` | 30 % | 90 |
| `cpl_2ab0ab72ef7e4d7585f5704a152021ce` | `failles-infrastructures` | 20 % | 85 |
| `cpl_299e94ad1e704ce0877da704cd61dfb4` | `vie-privee-defense` | 15 % | 80 |

### 3 Sujets
| `itemId` | `title` | `status` | `priority` |
| :--- | :--- | :--- | :-: |
| `cpi_360d6137f71a44d8a9de266f93fc3453` | Stuxnet : L'arme numérique qui a franchi un mur sans Internet | `in_production` | 95 |
| `cpi_40508ee4ed2349f4b1a28121cfa040db` | Comment un simple appel cloné par IA a détourné 25 millions en 10 minutes | `proposed` | 90 |
| `cpi_f5a6be93e3b943f892da1b9a2ac1a315` | La panne CrowdStrike : Comment un fichier de 40 Ko a paralysé la planète | `proposed` | 85 |

---

## 7. Plan Projet Épisode #1 (*Stuxnet*)

- **`projectId` :** `projet-e791b6da-d0f4-4677-b8a7-f424e6417768` (`folderId: 00000018`)
- **`planId` :** `plan_f0678a5c7f0a4b88a4b0fa4915c05b12`
- **Étapes instanciées :** `18` (`0 / 18` done)
- **`topic-seed` vérifié :** `pskl_b9ef7d09783d46b4b487616c2ac23eb3` (`origin: "topic_seed"`, `slug: "topic-seed"`)
- **Taille exacte de `active-planner next` :** `3 955` octets (`<= 6 000` octets)

---

## 8. Note Capability Lab

Prochain test recommandé dans le Banc de Test Capacités : **schéma d'attaque réseau animé 10–15 s** (saut air-gap IT → PLC).

---

## 9. Contrôle Propreté

- Dossier temporaire `$env:TEMP\tc-niche02-bootstrap\` supprimé intégralement (`Test-Path` = `False`).
- `git status --short` : 0 fichier source modifié sous `native/track-content-desktop/src/` ou `resources/` (`M project/Index.md`, `?? project/00000018/`).
