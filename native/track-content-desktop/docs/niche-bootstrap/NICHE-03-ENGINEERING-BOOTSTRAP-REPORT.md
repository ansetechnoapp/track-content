# Rapport d'Exécution — Bootstrap Niche #3 : Ingénierie & Mégaprojets — Les Systèmes du Monde

Date : 2026-12-15  
Exécutant : Binaire debug natif `native/track-content-desktop/target/debug/track-content-desktop.exe` (0 modification de code source, sans `pnpm dev`).

---

## 1. Chaîne Créée & Contrôle Portefeuille 3 Chaînes

- **`channelId` :** `ch_6d076c7ed7b44a35be4dfcd688b26542`
- **`name` :** `Ingénierie & Mégaprojets — Les Systèmes du Monde`
- **`slug` :** `ingenierie-megaprojets`
- **`accountId` :** `acc_default` (non verrouillé)
- **Statut `sync-dna` :** exécuté et synchronisé (`styleStatus: "ready"`, `styleVersion: 1`, `hasCompiledTemplate: true`, `templateStepCount: 18`)
- **Retour sur Niche #1 :** confirmé (`ch_0f59776a24104fa592f449b650392ae9`, `Business & Tech — Enquêtes & Stratégies`).

### Tableau Comparatif des 3 Chaînes Étanches
| Niche | `channelId` | `defaultWorldId` | Créateurs | Skills | Sujets Plan Chaîne | Projet Pilote |
| :--- | :--- | :--- | :-: | :-: | :-: | :--- |
| **#1 Business & Tech** | `ch_0f59776a24104fa592f449b650392ae9` | `noir_investigation` | 6 | 7 | — | EP01 ASML (`00000017`) |
| **#2 Cyber-Enquêtes** | `ch_497012770e2e45868cc1f3b02a1e0512` | `tech_neon` | 6 | 7 | 3 (4 piliers) | EP01 Stuxnet (`00000018`) |
| **#3 Ingénierie & Mégaprojets** | `ch_6d076c7ed7b44a35be4dfcd688b26542` | `doc_old_paper` | 5 | 7 | 3 (4 piliers) | EP01 Câbles sous-marins (`00000019`) |

---

## 2. Import des 6 Chaînes de Référence (`niche-forge channels import-batch`)

`readyForMultiCreatorSynthesis: true` (`addedCount: 5`, `failedCount: 1`, `synced: true`, `syncWarnings: []`).

| # | `input` | `status` | `creatorId` | `title` | Warnings / Erreur |
| :-: | :--- | :--- | :--- | :--- | :--- |
| 1 | `https://www.youtube.com/@RealEngineering` | `added` | `cr_9718e575b57044c4b3513024bf33939f` | Real Engineering | Aucun |
| 2 | `https://www.youtube.com/@TheB1M` | `added` | `cr_9694126d012443afa657f51592d29587` | The B1M | Aucun |
| 3 | `https://www.youtube.com/@MustardChannel` | `added` | `cr_5a07b037e3924218af45f6286af01ff0` | Mustard | Aucun |
| 4 | `https://www.youtube.com/@RealLifeLore` | `added` | `cr_e03ab1a1faf4461e87062641f125e210` | RealLifeLore | Aucun |
| 5 | `https://www.youtube.com/@Lesics` | `failed` | `null` | `null` | `La page YouTube @Lesics a répondu avec le statut 404.` |
| 6 | `https://www.youtube.com/@MonsieurBidouille` | `added` | `cr_1578c60f4204457fb3d21e2476a20af6` | Monsieur Bidouille | Aucun |

---

## 3. Style Personnalisé (`niche_style_profiles`)

- **`profileId` :** `sty_91c6b711c66a461e8a9015948b6f9178`
- **`version` :** `1`
- **`status` :** `ready`
- **`defaultWorldId` :** `doc_old_paper` (strictement distinct de `noir_investigation` et `tech_neon`)
- **Créateurs source retenus :** les 5 créateurs synchronisés ci-dessus avec `adoptedStrengths` distinctes.
- **Repères chiffrés :**
  - `hookFormula.targetDurationSec`: `20`
  - `pacingRules.targetCutIntervalSec`: `3.8`, `maxStaticSpanSec`: `4.0`, `maxSilenceMs`: `450`, `chapterBeatIntervalSec`: `95`
  - `visualGrammar`: `motionRatioPct: 40`, `brollRatioPct: 35`, `stage25dRatioPct: 25`
  - `audioSignature`: `targetLufs: -14.0`, `musicDuckingDb: -15.0`, `sfxDensity: "medium"`
  - `narrativeArc.rehookCadenceSec`: `80`
  - `thumbnailFormula.maxWords`: `4`
- **`avoidRules` (6 garde-fous) :**
  1. `Sources techniques primaires obligatoires (AIE, opérateurs réseaux, études d'ingénierie, données constructeurs) ; vérifier chaque unité (MW, GW, km, milliards).`
  2. `Produire tous les schémas, coupes et cartes en interne ; ne jamais recopier de visuels explicatifs d'une autre chaîne YouTube.`
  3. `Aucun plan visuel statique supérieur à 4,0 s ; zéro diaporama d'images fixes.`
  4. `Aucun sensationnalisme pseudo-scientifique ni promesse futuriste non étayée.`
  5. `Ne jamais copier la structure, la voix ou l'habillage d'un seul créateur source.`
  6. `Activer systématiquement le contrôle de déclaration contenu synthétique YouTube en cas de voix de synthèse ou de visuels générés par IA.`

---

## 4. Niche Skill Pack (7 Skills Actifs)

| # | `phase` | `slug` | `priority` | `extendsGlobalSkills` | Règles | `autoChecks` |
| :-: | :--- | :--- | :-: | :--- | :-: | :--- |
| 1 | `ideation` | `eng-scale-sources` | 90 | `broll_insert` | 3 | `non_empty_artifact` |
| 2 | `script` | `eng-paradox-hook-4acts` | 90 | `audio_expressive_tags`, `punch_in_zoom` | 3 | `non_empty_artifact`, `min_word_count` (`>= 1500`) |
| 3 | `audio` | `eng-voice-clarity-lufs` | 85 | `gemini_tts_voice`, `audio_normalization_lufs`, `audio_ducking_auto` | 3 | `composition_exists`, `min_audio_clip_count` (`>= 1`), `target_lufs_range` (`[-14.5, -13.5]`) |
| 4 | `visuals` | `eng-blueprints-maps-shotlist` | 85 | `broll_insert`, `split_screen_ab` | 3 | `non_empty_artifact` |
| 5 | `assembly` | `eng-stage-blueprint-pacing` | 95 | `jump_cut_silence`, `punch_in_zoom`, `match_cut_transition` | 3 | `max_static_span_sec` (`<= 4.0`), `zero_clip_overlap`, `has_world_applied`, `min_clip_count` (`>= 14`) |
| 6 | `benchmark_audit` | `eng-units-and-pacing-audit` | 80 | `audio_normalization_lufs`, `jump_cut_silence` | 3 | `max_static_span_sec` (`<= 4.0`), `zero_clip_overlap` |
| 7 | `delivery` | `eng-scale-thumb-packaging` | 80 | `punch_in_zoom` | 3 | `non_empty_artifact` |

---

## 5. Gabarit Compilé (`niche_plan_templates`)

- **Étapes totales :** `18` (`completedSteps: 0`)
- **Jalons humains :** `4`

---

## 6. Plan Chaîne (`channel-plan board`)

### 4 Piliers
| `pillarId` | `slug` | `targetSharePct` | `priority` |
| :--- | :--- | :-: | :-: |
| `cpl_455a9a7a02604f4d8909f03a9158a12e` | `reseaux-invisibles` | 35 % | 95 |
| `cpl_25921207ae8e47cfa42ca509341c6f16` | `energie-puissance` | 30 % | 90 |
| `cpl_ae1c80dcd4e24438bcb229e3a1f04186` | `megaprojets-extremes` | 20 % | 85 |
| `cpl_d2ab3f66e4d740a1af880f17597b5951` | `machines-records` | 15 % | 80 |

### 3 Sujets
| `itemId` | `title` | `status` | `priority` |
| :--- | :--- | :--- | :-: |
| `cpi_90b07ec031df477cafa330451ec311e2` | Les câbles sous-marins : L'artère de 1,4 million de km dont dépend tout Internet | `in_production` | 95 |
| `cpi_7eed3982d56a4c2da344eb3106eec4a3` | Pourquoi les data centers IA obligent à réinventer tout le réseau électrique | `proposed` | 90 |
| `cpi_0e4f7826ed8041ce9ce9022a2a82b14a` | Le tunnel de Fehmarn : Comment on coule une autoroute de 18 km sous la mer | `proposed` | 85 |

---

## 7. Plan Projet Épisode #1 (*Câbles sous-marins*)

- **`projectId` :** `projet-e05858f6-d400-4223-a048-acde7c298b17` (`folderId: 00000019`)
- **`planId` :** `plan_285079409c4f4e87aefd6c2986e17a77`
- **Étapes instanciées :** `18` (`0 / 18` done)
- **`topic-seed` vérifié :** `pskl_d140ca90db7249ba9275c7a6d6a13ba6` (`origin: "topic_seed"`, `slug: "topic-seed"`)
- **Taille exacte de `active-planner next` :** `3 992` octets (`<= 6 000` octets)

---

## 8. Note Capability Lab

Prochain test recommandé dans le Banc de Test Capacités : **coupe éclatée / comparaison d'échelle 10–15 s** (couches d'un câble optique sous-marin).

---

## 9. Contrôle Propreté

- Dossier temporaire `$env:TEMP\tc-niche03-bootstrap\` supprimé intégralement (`Test-Path` = `False`).
- `git status --short` : 0 fichier source modifié sous `native/track-content-desktop/src/` ou `resources/`.
