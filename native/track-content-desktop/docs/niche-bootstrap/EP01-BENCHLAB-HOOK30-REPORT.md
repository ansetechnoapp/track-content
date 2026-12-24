# EP01 BenchLab — master Duo, étapes 06→09, prototype Hook 0–30 s

Projet `projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38` · composition `a5d280a4-78e3-45c3-a91d-f90dfc0c6af9` (« Montage principal », 1920×1080, 30 i/s, révision 45). Binaire : `target/debug/track-content-desktop.exe` daté de 11:19, donc antérieur au dernier commit (11:31). Aucun cargo/pnpm lancé, aucun code source modifié.

## Contrôles initiaux
BenchLab actif ; `decision_a135d73be53243a98517d347ee633d63` = `resolved` ; `vs_44ee2d2e21db4d40a48697f8de315483` = `approved`. Timeline vide au départ.

## Voix, texte, légendes
- Voix insérée à 0 µs sur `voiceover` (statut `validated`), 558,86 s.
- Script Duo (62 répliques) synchronisé ; `text-audio check` : `structurally_valid: true`, 0 erreur, 7 avertissements `script_source_changed` (légendes corrigées à la main).
- Whisper prêt (`ggml-base`) : 197 légendes `doc_clean` (environ 6 min 20).
- **Seules les 10 légendes du Hook (0–30 s) sont corrigées.** Après 30 s, des erreurs de transcription restent (noms d'outils, chiffres) : à relire avant tout rendu.
- 8 chevauchements de légendes Whisper raccourcis.

## Clôtures
| Étape | Résultat |
|---|---|
| 06 `voice_generation_or_import` | passed (composition, 1 clip audio, -14,39 LUFS) |
| 07 `audio_silence_cleanup` | passed ; WAV non ré-écrasé |
| 08 `audio_lufs_mix` | passed (4/4) ; `ffmpeg ebur128` mesuré : -14,4 LUFS, crête -1,5 dBFS |
| 09 `visual_shot_list` | passed (voir ci-dessous) |

**Silences (`silencedetect`, d ≥ 0,35 s)** : -30 dB : 130 silences, max 1,125 s, 31 > 0,7 s ; -40 dB : 98, max 1,013 s ; -50 dB : 50, max 1,000 s. La règle de niche « ≤ 350 ms » n'est **pas** respectée ; les contrôles automatiques de l'étape 07 ne la mesurent pas.

**Étape 09** : la première clôture ne contrôlait que `non_empty_artifact`. Étape rouverte, les deux contrôles ajoutés (`update-step`), puis reclôturée :
- `shot_list_format_diversity` : passed (9 formats, 2 consécutifs max) ;
- `shot_list_zero_cost_discipline` : passed (0 % IA sur 152 plans).

**Recalage** : beats et shot-list alignés sur les horodatages Whisper (1 432 mots reconnus sur 1 713, le reste interpolé), coupes accrochées aux silences ; texte des beats remplacé par la version oralisée. Après recalage, 28 plans sortaient des durées de format (et non plus 8) : tous corrigés. Effet de bord : `kpi_counter_card` couvre 43 plans, à rééquilibrer. Certains libellés de `timingCues` viennent encore de l'ancien script. Écart max entre deux animations prévues : 3,2 s.

## Prototype 0–30 s
Monde `clean_studio` ; 25 calques de texte animés (pistes `hook_A`–`hook_E`), 0 chevauchement de piste, rien au-delà de 30 s hors voix et légendes. Premier visuel à 0,0 s. Écart max entre deux nouveaux éléments : 3,08 s, avec dérive d'échelle continue.

Le Hook parlé finit vers **21,5 s**, pas 19 s : le visuel suit la voix.

Templates : `title-card-basic`, `data-chart-reveal` (×2), `bento-spec-scorecard`.
- Les deux derniers ne sont pas embarqués dans le binaire et leurs manifestes déclarent `1:1`, refusé par le chargeur (ignorés sans message). Copies sans `1:1` posées dans `%USERPROFILE%\.track-content\TrackContent\Desktop\editing-studio\custom-templates\` (**laissées en place**).
- Après retouches, `template_instances` est vide : les calques sont des textes libres.
- `bento-spec-scorecard` sortait du cadre (ancrages à 10 % et 90 % sur des blocs centrés) : recentré sur la composition. Le manifeste du dépôt garde le défaut.

## Audits
- `retention audit` : retention **90**, hook **75**, pacing 100, audio 95, captions 92, monétisation 100, 0 hotspot, 0 `SLOW_OPENING_HOOK`. Hook à 75 car aucun clip image/vidéo. L'audit ne mesure le plan statique que sur les images et vidéos : il ne prouve rien ici sur le texte.
- `copyright audit` : score **100**, verdict `pass`, 0 bloqueur, 0 avertissement ; info : déclarer la voix synthétique sur YouTube.

## Planche contact
`medias/00000020/qa/ep01-hook30-contact-sheet.png`

**C'est une reconstitution (PIL) depuis les données de la Timeline, pas le rendu du Studio. Le rendu réel n'est pas vérifié.**
- `editing-studio preview capture` n'affiche aucun texte (rendu SVG sans polices chargées).
- `text-audio preview` ne trouve pas la session Desktop ; la fenêtre ouverte répond `NO_UI_CLIENT`.

À faire : ouvrir la composition dans le Studio et regarder 0–30 s.

## 10 captures officielles à filmer
| Plan | Début | Durée | Sujet |
|---|---|---|---|
| S007 | 0:25,8 | 3,0 s | Les trois pages tarifaires, date visible |
| S012 | 0:41,6 | 2,5 s | En-tête de page tarifaire datée |
| S026 | 1:32,3 | 3,0 s | Make : mot « credits » |
| S027 | 1:35,2 | 4,6 s | Make : « operations » dans la FAQ et l'aide |
| S039 | 2:19,3 | 3,1 s | n8n : bascule annuelle |
| S042 | 2:27,9 | 4,7 s | n8n : cellules « Capped » Starter et Pro |
| S056 | 3:28,9 | 3,7 s | Make : « $1.60 /1,000 credits » |
| S058 | 3:37,3 | 2,5 s | Make : aucun total écrit sur la page |
| S060 | 3:46,7 | 5,2 s | Make : badge « Save 15% » |
| S116 | 7:06,0 | 2,5 s | Les trois pages, 21.12.2026 |

## Arrêt
Étape 10 `broll_and_archive_sourcing` active, non commencée. Étapes 10–15 non clôturées. `%TEMP%\tc-ep01-hook30\` supprimé.

## `git status --short`
```
 M native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-SCRIPT-REPORT.md
 M project/00000020/docs/ep01-benchlab-beats.json
 M project/00000020/docs/shot-list.v1.json
?? native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-HOOK30-REPORT.md
```
`EP01-BENCHLAB-SCRIPT-REPORT.md` était déjà modifié avant cette session. `medias/` est ignoré par git.
