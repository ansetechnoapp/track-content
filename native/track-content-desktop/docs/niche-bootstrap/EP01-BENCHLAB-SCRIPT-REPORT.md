# Compte-rendu — EP01 BenchLab : bascule Duo `bench_duel` (Vague 3), après les étapes 01 → 05 et l'audition solo

Mise à jour : 2026-12-21
Binaire : `native/track-content-desktop/target/debug/track-content-desktop.exe` (daté du 2026-12-21 18:34:11, HEAD `ca3e1b88` daté 18:35:40). Aucun build, aucune commande cargo/pnpm, aucun fichier de code source modifié (voir § 9). Je n'ai pas pu prouver que ce binaire a été compilé depuis `ca3e1b88` : seule l'antériorité d'1 min 30 s sur le commit va dans ce sens.

## 0. Résumé de la Vague 3

| Demande | Résultat |
|---|---|
| Hook Duo, 3–4 répliques, ≤ 48 mots, ≤ 19 s, `voice plan` | **Fait** : 4 répliques, **35 mots parlés**, estimation **18,8 s**, `oralAudit` 100, `warnings: []` |
| Script Duo ≥ 1 400 mots, 4 contrôles Duo sans avertissement | **Fait** : **1 575 mots parlés**, 62 répliques, `warnings: []` (script parlé et fichier brut) |
| Beats recalés sur les répliques Duo | **Fait** : 152 beats, speaker par beat |
| `shot-list.v1.json` réécrit | **Fait** : 152 scènes rédigées scène par scène, schéma validé ; relecture humaine encore due (§ 6) |
| Audition Hook, 3 paires, `generate` séquentiel | **Fait** : 3 sessions `completed`, 0 erreur 429, aucun repli Edge TTS |
| Arrêt avant `full_narration` et avant clôture étape 06 | **Respecté** : étape 06 `active`, non clôturée, aucune narration complète lancée |

**Je n'ai écouté aucune prise.** Aucune appréciation de timbre ou de naturel n'est donnée plus bas.

## 1. Identifiants

| Élément | Valeur |
|---|---|
| Chaîne | BenchLab — Comparatifs Logiciels & Outils IA · `ch_c79df4bc63454c628e44a7ad84c3f297` (confirmée active par `workspace status` avant l'audition) |
| Item P95 | `cpi_eaf3f35672c741d5b6988cabddb38f93` · `in_production` |
| **projectId** | `projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38` (dossier `project/00000020/`) |
| planId | `plan_cd159016d3db4be8b36137a1453ee9ba` (19 étapes) |
| Déclinaison | `duel-face-a-face` · architecture Duo `bench_duel` (Locuteur 1 Analyste, Locuteur 2 Pragmatique) |
| Titre verrouillé | « n8n vs Make vs Zapier : le coût réel à 10 000 unités » |
| Voice Studio | `geminiKeyConfigured: true`, `activeChannelVoiceId: null`, `dailyGeminiRequests` 6 → **9** (3 requêtes) |

## 2. Étapes planner 01 → 05 (clôturées lors de la Vague 1)

Étapes 01 à 05 `done`, étape 06 `voice_generation_or_import` **active, non clôturée**. **Attention** : les étapes 03, 04 et 05 ont été clôturées sur l'ancien Hook solo (52 mots), l'ancien script solo (1 429 mots parlés) et les anciens beats (146). Ces trois fichiers ont été **réécrits ensuite** en Duo ; les reçus planner mentionnent encore les anciennes valeurs, et je ne les ai ni rouverts ni modifiés. Détail des reçus et incidents de la Vague 1 : voir l'historique git du dossier et § 9.

## 3. Sources tarifaires et nature des chiffres (pages officielles, lues le 2026-12-21)

Sources détaillées : `project/00000020/docs/ep01-benchlab-sources-brief.md`. Le script Duo n'emploie que ces chiffres, avec la nature suivante :

| Nature | Chiffres utilisés dans le script |
|---|---|
| **Affiché** | n8n Pro 50 €/mois (annuel, 10K exécutions), plafond « Capped » Starter/Pro sans tarif d'excédent, Business 667 €/mois annuel (auto-hébergé) · Zapier Pro 129 $/mois annuel, 193,50 $ mensuel, Team 169 $ annuel, ×1,25 (annuel) / ×2,5 (mensuel), plafond ×3, annuel à −33 % · Make Pro 16 $/mois, 1,60 $ les 1 000 crédits, badge remise 15 % |
| **Calculé** | Make 10 000 × 1,60 $ / 1 000 = 16 $ · Zapier 129 / 16 ≈ 8,06 (« plus de huit fois ») · scénario 5 étapes : n8n 10 000 exécutions, Zapier 4–5 tâches par exécution soit 40–50 k, Make ≈ 50 k crédits · scénario 2 étapes : n8n 10 000, Zapier 1–2 tâches soit 10–20 k, Make ≈ 20 k crédits |
| **Précaution de méthode** (ni affiché ni calculé) | marge de 10 à 15 % avant un palier |
| **Avis d'usage** (ni chiffre ni source) | « Zapier reste la prise en main la plus simple » (dit par Locuteur 2, et énoncé comme avis) |
| **Non affiché** (dit comme tel) | prix du lot de crédits Make, tarif unitaire d'excédent n8n, prix mensuel n8n, mode de facturation par défaut de Make |

### Changements de contenu par rapport à l'ancien script solo (à valider)

1. **Retiré** : « Les modules de routage ne comptent pas, et les modules de gestion d'erreur non plus » (Make). Mon propre sources-brief (§ 4, limite de Make) écrit l'inverse (« crédits consommés par les routeurs et outils »). Le script dit maintenant : « d'après ma lecture, routeurs et outils consomment aussi des crédits ». **Je n'ai pas relu la page Make aujourd'hui** : la formulation vient du sources-brief, non d'un nouveau contrôle.
2. **Retiré** : « Au-delà, le flux s'arrête jusqu'au cycle suivant » (Zapier) : absent du sources-brief.
3. **Chiffre calculé modifié** : scénario à 2 étapes chez Zapier. L'ancien script disait « deux tâches par exécution, soit vingt mille tâches », ce qui contredisait « le déclencheur ne compte pas » utilisé pour le cas à 5 étapes. Le Duo dit « une à deux tâches, soit dix à vingt mille ». Make reste à ≈ 20 000 crédits (2 modules).
4. **Non repris** : Core 9 $, Teams 29 $ (Make), Starter 20 € (n8n).
5. « Make affiche le prix d'entrée le plus bas des trois » compare 16 $ à 50 € et 129 $ sans conversion de devise, comme dans l'ancien script.

## 4. Hook et script Duo : sorties `editing-studio audio voice plan`

Requêtes : `provider: gemini`, `model: gemini-3.8-flash-tts`, `mode: duo`. Texte = lignes `Locuteur N:` uniquement (voir « Point d'attention » ci-dessous). Sorties complètes conservées dans le dossier temporaire de la session.

| Texte | Mots parlés (mon décompte) | `wordCount` du plan | `charCount` | `estimatedDurationSec` | Chunks | `oralAudit` |
|---|---|---|---|---|---|---|
| **Hook** (`purpose: audition`) | **35** (15 / 3 / 11 / 6 par réplique) | 46 | 291 | **18,8** | 1 | score 100, `warnings: []` |
| **Script, lignes parlées** (`purpose: full_narration`) | **1 575** | 1 759 | 10 104 | **651,9** | 10 | score 100, `longSentenceCount` 0, `warnings: []` |
| **Fichier script brut** (titres inclus, `full_narration`) | 1 575 + titres | 1 795 | 10 288 | 663,7 | 10 | score 100, `longSentenceCount` 0, `warnings: []` |

**Point d'attention (comptage du plan).** Le plan compte les préfixes `Locuteur N:` dans `wordCount` et dans `charCount` ; l'estimation de durée est `charCount / 15,5` (`voice_studio/mod.rs`). Pour tenir ≤ 19 s sur 4 répliques, le Hook devait donc faire ≤ 294 caractères préfixes compris, soit environ 35 mots parlés. C'est la contrainte des 19 s, pas celle des 48 mots, qui a borné le texte. Brouillons successifs du Hook : 57 mots/23,9 s → 52/20,9 s → 50/20,2 s → 47/19,2 s → **46/18,8 s** (retenu).

**Décompte des mots parlés** : calculé par un petit script Python reproduisant `spoken_word_count` (jetons contenant au moins un caractère alphanumérique, préfixes exclus). Le plan ne publie pas ce nombre ; la cohérence est confirmée par l'absence d'avertissement Duo, pas par une lecture directe.

### Les 4 contrôles Duo (script parlé, 62 répliques)

| Contrôle | Seuil | Mesure | Avertissement |
|---|---|---|---|
| Tour trop long | > 75 mots | plus long tour : **53 mots** ; 0 tour > 75 | aucun |
| Tic béni-oui-oui | « excellente question », « tout à fait », « c'est fascinant », « absolument » | **0** occurrence | aucun |
| Ping-pong monotone | ≥ 5 tours consécutifs à ≤ 5 mots d'écart | plus longue série : **3** | aucun |
| Déséquilibre | > 85/15 | **Locuteur 1 940 mots (59,7 %) / Locuteur 2 635 mots (40,3 %)** | aucun |

Rebond lexical : **aucun contrôle automatique n'existe côté Rust**. Mon propre test (radical de 5 lettres ou nombre commun entre deux répliques consécutives, mots-outils exclus) laisse **4 paires sur 61 sans rebond** : réplique 3 → 4 (« Vérifions ce que chaque chiffre compte », rebond conceptuel sur « chiffres »), 19 → 20, 29 → 30 et 54 → 55. J'ai corrigé 12 enchaînements faibles pendant cette vague (de 13 paires à 4) ; ces 4 restantes sont assumées ou à retoucher par l'humain.

**Asymétrie** : 31 répliques de Locuteur 2, dont **10 ≤ 14 mots** ; Locuteur 1 : 31 répliques de 11 à 53 mots, médiane 29. La consigne « brèves 4–12 mots » n'est tenue que par une partie des répliques de Locuteur 2 (je n'ai pas compté le seuil exact de 12). Plusieurs paires adjacentes restent proches (écart ≤ 5 mots), sans dépasser 3 de suite.

**Point d'attention (fichier brut).** Dans `ep01-benchlab-script.md`, les lignes non étiquetées (titre `#`, intitulés `## Acte N — …`) sont rattachées à la réplique précédente par le parseur et **seraient lues à voix haute** par un `generate` sur le fichier brut. Pour `full_narration`, il faut passer uniquement les lignes `Locuteur N:` (la requête de plan « lignes parlées » ci-dessus). Je n'ai pas lancé de narration. **Historique** : un premier état du script (1 536 mots) avait été validé, puis 12 répliques ont été retouchées pour le rebond lexical et une phrase de 36 mots scindée ; les chiffres de ce rapport sont ceux du texte final, relancés après la dernière retouche.

Durée : le plan annonce 651,9 s (caractères) ; les beats donnent 674,0 s (140 mots/min, bornes 2,0–6,5 s). Ce sont deux estimations ; la durée réelle viendra de la narration complète.

## 5. Audition Duo du Hook (`purpose: audition`, 3 appels séquentiels espacés de ≥ 6 s)

Réglages communs : `provider: gemini`, `model: gemini-3.8-flash-tts`, `mode: duo`, `style: ""`, `masteringProfile: podcast_close`, `normalizeLufs: true`, `userAuthorization: permission-explicite`, texte identique (4 répliques du Hook). Locuteur 1 = `voiceId`, Locuteur 2 = `secondaryVoiceId`. Sessions relues avec `voice sessions` : `status: completed`, `mode: duo`, non épinglées, `insertedCount: 0`.

| Paire | sessionId | Locuteur 1 / Locuteur 2 | Durée réelle (WAV mesuré = session) | LUFS (mesuré) | True peak |
|---|---|---|---|---|---|
| **A** | `vs_79b84f4276ab46e5a76c02c973ecddbb` | Charon / Puck | **15,91 s** | **−14,75** | −1,5 dBTP |
| **B** | `vs_1b0b656c5bac4930943bc4b7a69c354f` | Kore / Fenrir | **17,49 s** | **−14,37** | −1,5 dBTP |
| **C** | `vs_7e7762a6c3d24d9d9dfc95907b7ad3ca` | Charon / Leda | **15,54 s** | **−14,61** | −1,5 dBTP |

- Durées : 15,54 à 17,49 s, donc sous les 19 s dans les trois cas, et sous l'estimation de 18,8 s du plan.
- Cible LUFS −14 ± 0,5 : **seule la paire B (−14,37) est dans la tolérance**. A (−14,75) et C (−14,61) la dépassent de 0,25 et 0,11 LUFS. La normalisation était demandée ; je ne sais pas pourquoi elle ne converge pas exactement.
- True peak : −1,5 dBTP sur les trois prises (et sur les prises d'avant) : valeur identique, probablement le plafond du limiteur ; non vérifié.
- Fichiers : `C:\Users\kevin\.track-content\TrackContent\Desktop\editing-studio\voice-studio-work\<sessionId>\final_voice.wav`.
- Quota : aucune erreur HTTP 429, aucune clé absente, aucun repli Edge TTS. `dailyGeminiRequests` : 6 → 9.
- `voice sessions --project-id` renvoie 5 sessions pour ce projet : les 3 auditions Duo ci-dessus, plus 2 auditions Gemini solo plus anciennes (Achernar, Sadaltager, 17:25, lot `vb_39e864f…`). Je n'ai **pas** retrouvé de session Edge TTS dans cette liste ; je ne peux donc pas confirmer ce que les rapports précédents disaient des auditions Edge.
- **À faire par un humain** : écouter A, B et C, choisir la paire, éventuellement la verrouiller (`set-default`, non fait). Rien n'est inséré dans une composition.

## 6. Beats et shot-list

### `ep01-benchlab-beats.json`
- **152 beats**, 1 575 mots (Locuteur 1 : 940 / Locuteur 2 : 635), estimation 674,0 s (140 mots/min, chaque beat borné à 2,0–6,5 s). Anciens beats solo : 146, 1 429 mots, 637,7 s (copie conservée dans le dossier temporaire de la session, hors dépôt).
- Champs ajoutés : `speaker`, `turnIndex`, `mode: duo`, `architecture: bench_duel`, `speakerWords`. Découpage par proposition à ≤ 14 mots, jamais à cheval sur deux répliques.

### `shot-list.v1.json`
- Contrat : `visual-shot-list.v1` (`schemaVersion: 1`), `domainArchetype: product_review_comparison`, `aspectRatio: 16:9`, **`styleVariationId: duel-face-a-face`**. L'identifiant `shot-list.v1` désigne le nom du fichier, pas un schéma du registre.
- **152 scènes**, 0 → 674,03 s, contiguës (vérifié : aucun trou, aucun chevauchement), une scène par beat, 152 justifications distinctes (≤ 130 caractères).
- **Validation exécutée** : `jsonschema` (Draft 2020-12) contre `schemas/visual-shot-list.v1.schema.json` : **OK**. Les deux contrôles Rust (`shot_list_format_diversity`, `shot_list_zero_cost_discipline`) **n'ont pas été exécutés** (étape 09 inactive) ; je les ai recalculés : 9 formats distincts (≥ 3), **2 formats identiques consécutifs au maximum** (≤ 2), **0 scène `ai_generative`** (≤ 25 %), aucune intention dans les `avoidForIntents` d'un format.
- **Discipline 0 €** : tous les formats sont `free_zero_eur`. Méthodes : 142 `template_svg_html`, 10 `video_broll`.
- **Formats** : `bento_grid_focus` 29 · `kinetic_typography_pure` 26 · `spec_table_scorecard` 23 · `kpi_counter_card` 20 · `animated_chart_graph` 15 · `process_flow_diagram` 14 · `split_screen_ab` 13 · `screencast_ui_zoom` 10 · `scrolling_timeline` 2 (total 152).
- **`transitionOut`** sur les 152 scènes : 141 `hard_cut`, 7 `face_a_face_flip`, 4 `chapter_wipe` (dernière scène de chaque acte 1 à 4).
- **Intentions** : compare_evaluate 45 · explain_mechanism 44 · prove_fact_source 27 · show_data_metric 26 · transition_cta_chapter 6 · hook_attention 4.
- **Premier visuel à 0,0 s** (S001) : le chiffre 10 000 et la date (cible ≤ 1,5 s ; premier `timingCue` à `offsetMs: 0`).

**Comment ces scènes ont été produites** : pour chacune des scènes (148 d'abord, puis 16 réécrites à la main quand j'ai retouché le script), j'ai choisi à la main le format, l'intention, les `timingCues` (mot d'ancrage, action, élément) et la justification, en lisant la réplique. L'ancienne version déduisait le format de mots-clés ; ce n'est plus le cas. Deux étapes restent automatiques :
- la conversion « mot d'ancrage → `offsetMs` » (rang du mot × durée moyenne par mot du beat) ;
- **49 cues `slow_push_in`** ajoutés par script quand une scène restait fixe plus de 3,5 s (règle de la chaîne). Ils sont mécaniques et à relire.

**`timingCues`** : 356 au total = **61 `swap_speaker_chip`** (un à `offsetMs: 0` à chaque changement de locuteur, dont les **31 prises de parole de Locuteur 2**, la pastille « Pragmatique » s'allume) + 246 cues de contenu ancrés sur un mot + 49 `slow_push_in`.

**Écarts connus**
- `split_screen_ab` est déclaré `template_svg_html` (deux cartes SVG A/B) alors que le registre le déclare `video_broll`. Écart voulu (0 € et sans média externe), **à valider par le Directeur Visuel**.
- 8 scènes sortent de la durée recommandée du registre `visual-formats` : S001 (6,43 s pour max 5,5), S127 (5,57 s pour max 5,5), S017, S040, S092, S107 (`spec_table_scorecard`, 3,43 s pour min 3,5) et S084, S113 (`process_flow_diagram`, 3,43 s pour min 3,5). Les autres écarts ont été corrigés en changeant de format.
- **10 scènes `screencast_ui_zoom` n'ont pas de capture** : S007, S012, S026, S027, S039, S042, S056, S058, S060, S116. Il faut filmer les pages officielles datées du 21.12.2026. Rien n'est fabriqué.
- Les contenus illustratifs (barres, tuiles) n'emploient que les chiffres du § 3, toujours étiquetés affiché / calculé. Aucun faux témoignage : la scène de commentaires de fin ne montre aucun témoignage (je n'ai pas relu la scène un à un pour cette phrase : à contrôler à la relecture).
- Relecture par le Directeur Visuel humain et clôture de l'étape 09 : **non faites**.

## 7. Points restant ouverts

1. **Écoute humaine** des paires A, B, C et choix de la paire. Étape 06 non clôturée.
2. **LUFS** : A et C hors tolérance −14 ± 0,5 ; à traiter au moment de `full_narration`.
3. **Validation éditoriale** des 5 changements du § 3 (surtout la règle des routeurs Make, non revérifiée sur la page).
4. **`full_narration`** : 10 chunks Gemini estimés (≈ 10 requêtes ; 9 déjà consommées aujourd'hui sur le quota journalier, à vérifier avant de lancer). À lancer seulement après validation de l'audition, avec les lignes `Locuteur N:` seules.
5. **Reçus planner 03/04/05** sur d'anciennes valeurs : à décider (réouverture, ou note).
6. **Captures réelles** (10 scènes) et **relecture du shot-list**.
7. **hookSeed de l'item** : toujours « 190 EUR contre 0 à 20 EUR », contredit par les pages officielles ; non modifié.
8. **Test chronométré** annoncé par le sujet : non réalisé ; le script présente les chiffres comme calculés.

## 8. Fichiers modifiés par cette vague

| Fichier | Action |
|---|---|
| `project/00000020/docs/ep01-benchlab-hook.md` | réécrit (Hook Duo) |
| `project/00000020/docs/ep01-benchlab-script.md` | réécrit (script Duo) |
| `project/00000020/docs/ep01-benchlab-beats.json` | régénéré (152 beats) |
| `project/00000020/docs/shot-list.v1.json` | réécrit (152 scènes) |
| `native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-SCRIPT-REPORT.md` | ce rapport |

Données Voice Studio : 3 nouvelles sessions `completed` dans `voice-studio-work/` (hors dépôt). Aucune autre commande d'écriture (pas de `set-default`, `pin`, `insert-*`, ni `active-planner`).

## 9. Intégrité (vérifications réelles)

`git status --short`, exécuté à la racine du dépôt après les écritures et les trois générations (sortie exacte) :

```text
 M project/Index.md
?? .agents/skills/tc-audio-ducking-auto/
?? .agents/skills/tc-audio-expressive-tags/
?? .agents/skills/tc-audio-normalization-lufs/
?? .agents/skills/tc-audio-sfx-placement/
?? .agents/skills/tc-audio-silence-cleaner/
?? .agents/skills/tc-auto-captions-transcript-edit/
?? .agents/skills/tc-broll-insert/
?? .agents/skills/tc-duo-dialogue-script/
?? .agents/skills/tc-frame-design-parallax-studio/
?? .agents/skills/tc-gemini-tts-voice/
?? .agents/skills/tc-human-voice-direction/
?? .agents/skills/tc-jump-cut-silence/
?? .agents/skills/tc-match-cut-transition/
?? .agents/skills/tc-niche-bootstrap-factory/
?? .agents/skills/tc-organic-affiliate-sponsor-slot/
?? .agents/skills/tc-punch-in-zoom/
?? .agents/skills/tc-script-to-video-pipeline/
?? .agents/skills/tc-search-internet-archive/
?? .agents/skills/tc-search-open-museums-science/
?? .agents/skills/tc-search-stock-video-public/
?? .agents/skills/tc-search-svg-vectors-icons/
?? .agents/skills/tc-search-web-factcheck-press/
?? .agents/skills/tc-search-wikimedia-archives/
?? .agents/skills/tc-search-youtube-transcripts-clips/
?? .agents/skills/tc-skill-postmortem-evolution/
?? .agents/skills/tc-speed-ramp-freeze/
?? .agents/skills/tc-split-screen-ab/
?? .agents/skills/tc-split-screen-title/
?? .agents/skills/tc-stage-director-25d-worlds/
?? .agents/skills/tc-studio-catalog-subprojects-intellisearch/
?? .agents/skills/tc-subject-mask-behind-reframe/
?? .agents/skills/tc-thumbnail-studio-subject-cutout/
?? .agents/skills/tc-visual-production-director/
?? .agents/skills/tc-web-media-research-router/
?? .agents/skills/tc-webgl2-transitions-luts-grade/
?? .agents/skills/tc-ypp-retention-anti-slop-audit/
?? native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-SCRIPT-REPORT.md
?? project/00000020/
```

Lecture : **aucun fichier de code source modifié** (aucune entrée `src/`, `resources/`, `schemas/`, `Cargo.*`). Cette liste est identique à celle du début de la session. `project/Index.md` (`M`) a été modifié par le registre du Desktop lors de la création du dossier 00000020 (Vague 1), pas par moi dans cette vague ; je ne l'ai pas rouvert. `project/00000020/` et ce rapport sont des fichiers non suivis, donc sans copie git : les anciennes versions du Hook, du script, des beats et du shot-list ont été **écrasées** (copies conservées dans le dossier temporaire de la session, pas dans le dépôt).


## 10. Corrections de mes versions précédentes (2026-12-21)

| Affirmation précédente | Réalité vérifiée |
|---|---|
| Hook solo de 47 puis 52 mots (rapports précédents ; auditions Edge TTS citées, non retrouvées dans `voice sessions`) | **Remplacé** par un Hook Duo de 35 mots parlés, audition Gemini 3.8 en trois paires |
| Shot-list « générée par règles » à partir de mots-clés (146 scènes, 229 cues, valeurs relues dans la copie de l'ancien fichier) | **Remplacée** par 152 scènes rédigées une à une (§ 6), dont 49 cues `slow_push_in` automatiques |
| Script solo : « Les modules de routage ne comptent pas » (Make) | **Retiré** : contredit mon propre sources-brief (§ 3) |
| Script solo : Zapier à 2 étapes = 20 000 tâches | **Corrigé** en 10–20 k (cohérence avec « le déclencheur ne compte pas ») |
| Estimation du Hook « ≤ 48 mots ≈ 19 s » | **Faux en Duo** : le plan compte les préfixes ; la vraie limite de 19 s est ≈ 294 caractères |

## 11. Arrêt

Hook et script Duo validés par `voice plan` (4 contrôles Duo sans avertissement), beats et shot-list recalés, trois auditions du Hook générées. **Aucune narration complète lancée, étape 06 non clôturée.** Prochaine décision humaine : écouter A / B / C et choisir la paire.

## 12. Master vocal Duo complet & porte humaine ◆ audio (2026-12-22)

Binaire : `native/track-content-desktop/target/debug/track-content-desktop.exe` (HEAD `3071cc0f`), sans modification de code source ni relance `cargo`/`pnpm`.

### Contrôles initiaux (lecture seule)
- `workspace status` : chaîne active confirmée `ch_c79df4bc63454c628e44a7ad84c3f297` (BenchLab — Comparatifs Logiciels & Outils IA).
- `editing-studio audio voice status` : `geminiKeyConfigured: true` (`env_process`), `activeChannelVoiceId: "Kore"`, `dailyGeminiRequests`: **3** (avant).
- `niche-voices list --channel-id ch_c79df4bc63454c628e44a7ad84c3f297` : `#1 Kore / Fenrir` (`gemini`, `gemini-3.8-flash-tts`, `mode: duo`, `masteringProfile: podcast_close`, `presetId: vcp_48d422a3bf694d86bd89674f38b1168f`).

### Oralisation & sortie exacte `editing-studio audio voice plan`
- Chiffres vérifiés du 21/12/2026 strictement conservés (distinction affiché / calculé, zéro invention).
- 62 répliques, **1 713 mots parlés** (Locuteur 1 : 986 soit 57,6 % / Locuteur 2 : 727 soit 42,4 %), tour le plus long : **58 mots** (≤ 75), **0 deux-points littéraire** hors préfixes `Locuteur N:`, **0 occurrence de « justement »**, **0 tic béni-oui-oui**.
- Prosodie : accents toniques discrets (`CRÉDITS`, `TÂCHES`, `EXÉCUTIONS`), points de suspension naturels, **6 balises officielles Gemini** (`<exhales>`, `<short pause>`, `<breath>`, `<chuckle>` sur le ×2,5 mensuel Zapier, `<short pause>`, `<breath>`), **3 micro-chevauchements `|...|`** dans les Actes 3 et 4 (`|attends, quoi ?|`, `|pas très transparent|`, `|cinquante mille ?|`), **0 dans le Hook**.

```json
{
  "ok": true,
  "plan": {
    "auditionTextTooLong": false,
    "charCount": 10871,
    "chunkTargetChars": 1200,
    "chunksPerVoice": 10,
    "concurrency": 1,
    "estimatedDurationSec": 701.4,
    "estimatedWaitSec": 96,
    "mode": "duo",
    "model": "gemini-3.8-flash-tts",
    "oralAudit": {
      "inlineTagCount": 6,
      "longSentenceCount": 0,
      "score": 100,
      "strippedIncompatibleTags": 0,
      "styleDriftRisk": false,
      "warnings": []
    },
    "pacingMs": 4000,
    "provider": "gemini",
    "purpose": "full_narration",
    "totalRequests": 10,
    "voiceCount": 1,
    "warnings": [],
    "wordCount": 1863
  }
}
```

### Génération du master Duo (`gemini-3.8-flash-tts`, 0 € Free Tier, aucun repli Edge TTS)
- L'appel initial `voice generate` a créé `vs_44ee2d2e21db4d40a48697f8de315483` (`interrupted` à 0/10 car le binaire subsystem Windows avait été détaché par le shell) ; repris proprement via `editing-studio audio voice resume vs_44ee2d2e21db4d40a48697f8de315483` (`Start-Process -Wait`).
- **`sessionId`** : `vs_44ee2d2e21db4d40a48697f8de315483`
- **`status`** : `completed` (`10 / 10` chunks, `lastError: null`, aucune erreur HTTP 429)
- **Durée réelle WAV** : **558,86 s** (9 min 18,86 s)
- **LUFS mesuré** : **−14,39 LUFS** (dans la cible −14 ± 0,5)
- **True peak** : **−1,5 dBTP**
- **Fichier** : `C:\Users\kevin\.track-content\TrackContent\Desktop\editing-studio\voice-studio-work\vs_44ee2d2e21db4d40a48697f8de315483\final_voice.wav` (53 650 638 octets)
- **`dailyGeminiRequests`** : **3 → 13** (+10 requêtes)

### Porte humaine ◆ audio (GOV3) — sans insertion timeline ni clôture étape 06
- **`decisionId`** : `decision_a135d73be53243a98517d347ee633d63`
- **`runId`** : `run_69fa9144f7c742ce80626e5fb74017da`
- **`stage`** : `audio` · **`kind`** : `review_segment` · **`blocking`** : `true` · **`status`** : `pending`
- **`title`** : `Valider le master audio Duo — EP01 BenchLab (Kore / Fenrir)`
- **`audioSessionIds`** : `["vs_44ee2d2e21db4d40a48697f8de315483"]` · **`targetStudioView`** : `audio_workshop` · **`requestedByAgent`** : `ep01-benchlab-audio`

### Nettoyage & intégrité
- Dossier temporaire `$env:TEMP\tc-ep01-audio-full\` supprimé.
- Sortie exacte de `git status --short` avant mise à jour de ce rapport : *(vide — aucun fichier suivi modifié, aucun fichier non suivi ajouté dans le dépôt)*.
- Aucune insertion dans la timeline, aucune modification de la composition, étape 06 non clôturée.
