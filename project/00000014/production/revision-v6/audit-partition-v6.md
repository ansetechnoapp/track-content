# Audit de la partition v6 — confrontation audio mesurée / direction / code

Question posée : la partition seconde par seconde de la v6 est-elle réellement soutenue par l’audio mesuré
et par la direction « Le point », et quelles anomalies corriger **avant** l’approbation de la planche.

## 0. Méthode, périmètre et statut des preuves

- **Aucun rendu, aucune extraction d’images, aucun transcodage, aucune capture CEF** n’a été lancé. Seules
  commandes utilisées : lecture de fichiers, `node` d’analyse audio, `sha256sum`/`md5sum`, `git status`,
  `magick` sur des PNG **déjà présents** (mesure de pixels, pas production d’images). Aucun fichier n’a été écrit
  ailleurs que dans ce rapport. Espace et threads : hors de cause (aucun moteur lancé).
- **Nouveau mesurage audio** : `node work/p14-motion/voice-bursts.mjs production/revision-v5/audio/narration.wav 38 20`
  → 82 groupes voisés, seuil −38 dB, fusion 20 ms, pas 10 ms. C’est la méthode **exactement** déclarée par
  [partition-v6.md:7](./partition-v6.md). Note de reproductibilité [mesuré] : le défaut du script est une fusion
  de **60 ms** ([voice-bursts.mjs:7](../../../work/p14-motion/voice-bursts.mjs)), donc un relance sans argument
  ne rend pas la même table que celle de la partition.
- **Qualificatifs** : [mesuré] = chiffre lu dans un fichier ou un rendu déjà existant ; [inféré] = arithmetic
  à partir de valeurs mesurées ; [hypothèse] = non observable ici. Une absence de preuve n’est pas une preuve
  d’absence.
- **Toutes les citations de code portent sur le fichier courant** `composition-v6.mjs`, SHA-256
  `c635d48a9e0576dc4c9c435f5aea73943fda86d05c2d9db6d7bbdcb7262801a4`, mtime 2026-11-01 04:35. Voir §1.

## 1. Anomalie structurelle préalable : la planche à approuver n’est pas le fichier courant [mesuré]

Les 117 PNG de `production/design-frames/canvas-export/` portent **six empreintes de composition
différentes**, dans cet ordre chronologique (`renderedAt` des sidecars JSON) :

| Empreinte | Frames | Fenêtre de rendu |
|---|---|---|
| `9cf29502` | 6 | 31/10 13:41–13:44 |
| `7d29af2d` | 11 | 31/10 13:45–13:48 |
| `26c0ab53` | 7 | 31/10 13:50–13:53 |
| `a571df68` | 6 | 31/10 13:56–13:58 |
| **`03b8aef7`** | **87** | **31/10 14:01–14:43** |
| `c635d48a` | 8 | **01/11 06:31–06:36** |

- Les **84 PNG de la planche** (`production/design-frames/<uuid>/`) sont byte-identiques à des exports
  `03b8aef7` (84/84 retrouvés, `md5sum` croisé) [mesuré].
- La composition **courante** est `c635d48a`, modifiée le 01/11 à 04:35, donc **après** la planche ; 8 frames
  ont déjà été re-rendues sur cette version (indices 210, 960, 1068, 1290, 1644, 1924, 2274, 2392) [mesuré].
- [revue-v6.md:3](./revue-v6.md) atteste les 23 verdicts « conforme » sur `03b8aef7` : ces verdicts ne prouvent
  plus l’état courant. Réciproquement, tout écart relevé ci-dessous sur le code courant n’est pas prouvé comme
  étant l’état de la planche.
- `git status` : `?? project/00000014/production/` — **tout l’arbre de production est non suivi**, donc
  l’état `03b8aef7` est **irrécoverable** et les 84 PNG n’existent que sur ce disque [mesuré].

**Conséquence de méthode** : approuver la planche aujourd’hui revient à approuver une image qui ne correspond
plus à ce que le moteur dessine. La correction est procédurale, pas artistique : re-exporter les 84 frames sur
l’empreinte finale **après** la dernière édition de la session sœur, puis demander l’approbation.

## 2. Les quatre affirmations de plan.md, vérifiées (et non recopiées)

### (a) « deux raccords sans marge » — [mesuré] : le chiffre est vrai, le cadre est faux

`narration-prosody-v1.json` donne bien `margin_after_cut` = **0,006 s** à 5,64 et **0,008 s** à 32,68
([plan.md:133](../../plan.md)). Mais ce chiffre compare deux détecteurs différents : `silencedetect` retient la
**fin du souffle**, et la partition elle-même appelle 5,50–5,90 et 32,60–32,90 un « souffle »
([partition-v6.md:13](./partition-v6.md), :22). En RMS −38 dB, mesuré ici :

| Coupe | Dernière énergie avant | Première énergie après | Marge réelle après la coupe |
|---|---|---|---|
| 5,640 | 5,280–5,290 (10 ms) | **5,910** | **0,270 s** |
| 12,040 | 11,580 | 12,250 | 0,210 s |
| 15,660 | 15,270 | 15,920 | 0,260 s |
| 22,000 | 21,390 | 22,310 | 0,310 s |
| 26,640 | 26,390 | 26,790 | 0,150 s |
| 32,680 | 32,290 | **32,910** | **0,230 s** |

Les **six** coupes tombent dans du sans-voix ; les deux « critiques » sont les plus confortables de toutes.
→ L’anomalie à corriger n’est pas le calage, c’est l’écriture de [plan.md:133](../../plan.md), qui fera chercher
au monteur une marge qu’il n’y a pas.

### (b) « S2, S3, S5 ne peuvent encaisser qu’une révélation » — [mesuré] : partiellement faux, et contredit par la v6

- Comptes de respirations par scène (S1 3, S2 1, S3 1, S4 2, S5 1, S6 3, S7 4) : **reproduits à l’unité** depuis
  `narration-prosody-v1.json` [mesuré].
- Mais en RMS, S2 (5,64–12,04) contient **deux** ouvertures ≥ 0,5 s : 7,68→8,22 (0,54 s) et 11,58→12,25 (0,67 s).
  La règle « une respiration = une révélation » est donc une simplification de `silencedetect`, pas un fait de l’audio.
- La v6 pose dans S2 **8 entrées typographiques** (5,91 / 5,98 / 6,41 / 7,01 / 7,42 / 8,22 / 9,50 / 10,62 —
  [partition-v6.md:43](./partition-v6.md), `STATES` [composition-v6.mjs:151-153](./composition-v6.mjs)), dont
  **5 dans les 1,51 premières secondes**. C’est exactement ce que [plan.md:134](../../plan.md) déclare impossible.
- S3 : 5 entrées en 3,41 s ; S5 : 4 entrées + un tracé + un effondrement en 4,64 s.
- Le détail v5 (« six empilées entre 0,23 et 2,20 ») : **cinq** événements dans cette fenêtre, le sixième
  (alpha = 1 du libellé) tombant à 2,47–2,63 [mesuré sur `composition-v5.mjs`].
→ Décision éditoriale à prendre avant approbation : soit la règle de [plan.md:134](../../plan.md) est retirée,
soit S2 est allégée. La partition ne peut pas rester silencieuse sur ce écart.

### (c) « le fondu global v5 démarre à 38,88 sous la phrase finale » — [mesuré] : défaut réel, chiffre et imputations faux, et **déjà corrigé en v6**

- Le code v5 fondait de **39,30 à 39,90** (`composition-v5.mjs:421`, `1 - smooth(prog(t, 39.3, .6))`), pas 38,88.
- Le 38,88 vient du **plan de revue v5** (`frame-002340`, « fade 10 % à 6,20–6,37 » local) dans
  [revision-v5/audit-motion-design.md:22 et :55](../revision-v5/audit-motion-design.md) [mesuré].
- Recoupement audio : « suivra » mesuré 39,27–39,53 ; le fondu v5 chevauchait donc la fin de la phrase de
  0,16 à 0,23 s [inféré]. Le défaut était réel, sa date non.
- **La v6 n’a aucun fondu global** : `const fade = t < 39.53 ? 1 : 1 - clamp01((t - 39.53) / 0.08)`
  ([composition-v6.mjs:473](./composition-v6.mjs)) — une effacement de mots de 0,08 s, pas un fondu d’image.
  Loi 1 de la direction respectée [mesuré].
→ [plan.md:136](../../plan.md) doit être daté comme un fait v5 clos, sinon l’utilisateur croit approuver la
correction d’un défaut qui ne existe plus.

### (d) « retimings 0,94× / 1,87× / 4,69× sans intention consignée » — [mesuré] : vrais pour v5, **supprimés en v6**, mais les points d’entrée restent non justifiés

- Arithmétique v5 confirmée sur les durées réelles : 38,60/20,64 = 1,870 ; 33,88/7,22 = 4,692 ;
  11,40/12,04 = 0,947 ([media-provenance.md](../revision-v5/media-provenance.md)) [mesuré].
- La v6 declare **1× partout** et des fenêtres explicites : clip A `1.25→5.64` sur la source (`:660-661`),
  hublot B `8.0 + (t-17.3)` (`:670`), fenêtre B `15.0 + …` (`:682`), fenêtre C `19.0 + …` (`:686`),
  clip C `1.0 → 5.3375` (`:385-392`). Aucune fenêtre ne déborde des durées réelles (11,40 / 38,60 / 33,88)
  [mesuré]. Loi 6 respectée sur la vitesse.
- Reste : **rien ne consigne pourquoi 8,0 / 15,0 / 19,0 / 1,0**. Seul le 19,0 s est justifié
  ([partition-v6.md:115](./partition-v6.md)). Les trois autres sont des [hypothèse] de cadrage.

## 3. Scène par scène

Format exigé : timecode mesuré de référence · promesse de la partition · écart · correction proposée en secondes
absolues. Les écarts de corps en pixels sont donnés car la partition les écrit comme des engagements.

### S1 · L’attente (0 – 5,64)

| Réf. mesurée | Promesse ([partition-v6.md:42](./partition-v6.md), :56–60) | Écart | Correction (secondes absolues) |
|---|---|---|---|
| onsets 0,32 · 3,13 · 3,92 · 4,34 exacts | `TU ATTENDS` 0,32 ; `L’ÉNERGIE` 3,13 ; `LE DÉCLIC` 4,34 | aucun [mesuré] | — |
| 1,25 ∈ groupe 0,60–1,51 ; 2,37 ∈ 2,10–2,90 ; 4,88 ∈ 4,80–5,20 | ancres « calées sur la voix » | 3 ancres sur 7 = onsets internes whisper ±0,2 s ([partition-v6.md:27](./partition-v6.md)) ; pire cas 1,45 / 2,57 / 5,08, tous encore **dans** leur groupe → pas d’avance possible [inféré] | écrire « 1,25 · 2,37 · 4,88 = onsets internes, tolérance 0,2 s » dans la table d’ancrages |
| clip A, fenêtre 1,25→5,64 | « coupe plein cadre sur clip A (**in 0,0**, 1×) » (:57) | le code passe la source `t`, donc **in 1,25 s** ([composition-v6.mjs:661](./composition-v6.mjs)) [mesuré] | soit écrire « in 1,25 », soit source `t − 1,25` (fenêtre 0,00→4,39 de la source) |
| — | `L’ÉNERGIE` **220 px** (:59), `LE DÉCLIC` **220 px** (:60) | `base: 200` pour les deux ([composition-v6.mjs:87](./composition-v6.mjs), :89) [mesuré] | partition → 200 px, ou code → 220 |
| — | « chute 24 px » pour les lignes de 220 px (:58) | `drop = size >= 120 ? 40 : 24` ([composition-v6.mjs:462](./composition-v6.mjs)) → **40 px** [mesuré] | remplacer « 24 px » par « 40 px » pour toute ligne ≥ 120 px (5 occurrences, voir §4) |

### S2 · Le verdict (5,64 – 12,04)

| Réf. mesurée | Promesse (:43, :61–67) | Écart | Correction |
|---|---|---|---|
| sans-voix 5,29→5,91 (0,62 s) | « 5,64 coupe au noir ; **0,27 s de noir** » (:61) | **il n’y a pas de noir sans texte** : l’état `declic`/`magique` court jusqu’à `t1 = 5,91` ([composition-v6.mjs:150](./composition-v6.mjs)) → de 5,64 à 5,91 l’image porte LE DÉCLIC et MAGIQUE sur noir [mesuré] | soit écrire « 5,64–5,91 : LE DÉCLIC / MAGIQUE tiennent sur noir (0,27 s) » ; soit `t1: 5.64` → noir vide de **5,64 à 5,91 (0,27 s)** |
| 5,91 · 6,41 · 7,01 · 7,42 · 8,22 · 9,50 · 10,62 exacts | idem | aucun [mesuré] — l’ancrage de la scène est bon | — |
| 5,98 ∈ groupe 5,91–6,35 | `LA VÉRITÉ` 5,98 | onset interne whisper [mesuré] | tolérance à écrire |
| — | `EST` **56 px** (:62) | `base: 48` ([composition-v6.mjs:96](./composition-v6.mjs)) [mesuré] | −8 px : partition → 48 |
| impact 7,42 | « secousse 12 px / 0,12 s » (:62) | code conforme (`:621-624`) mais 2,5 oscillations en 0,12 s = **20,8 Hz**, soit 2,9 frames/cycle à 60 i/s [inféré] | 0,12 s → **0,20 s** à 2 cycles (10 Hz, 6 frames/cycle), ou garder 0,12 s avec 1,5 cycle |
| 8,22→12,04 | « `BRUTALE` passe à 16 % et monte en y=420 » (:63) | conforme (`lerp(1,0.16)`, `lerp(980,420)`, [composition-v6.mjs:476-487](./composition-v6.mjs)) ; la montée dure **0,35 s** (fin 8,57) et la partition ne le dit pas [mesuré] | écrire « 8,22–8,57 » |

### S3 · Le moteur (12,04 – 15,66)

| Réf. mesurée | Promesse (:44, :68–70) | Écart | Correction |
|---|---|---|---|
| 12,25 · 14,53 exacts ; 12,99 ∈ 12,55–13,21 ; 13,90 ∈ 13,82–14,05 (+0,08 après l’onset, donc légal) ; 14,75 ∈ 14,53–15,03 | ancres | 2 ancres sur 5 internes [mesuré] | tolérance à écrire |
| onsets 12,25 → fin de tracé | « anneau 1 se trace (**12,25–13,45**) », « tracé **0,07 tour/s** » (:68) | `ringAngle1` : 90°→450° sur un diviseur de **1,8 s** → premier tour achevé à **14,05**, cadence réelle **0,556 tour/s** ([composition-v6.mjs:304](./composition-v6.mjs)) [mesuré] ; puis 450°→720° entre 14,05 et 15,15 (:305), un second balayage non déclaré | partition → « 12,25–14,05, 0,56 tour/s » **ou** code `1.8` → `1.20` (fin à 13,45) |
| — | `LE MOTEUR` **240 px** (:69) ; `L’ÉCHAPPEMENT` **150 px** (:70) | code 220 ([composition-v6.mjs:102-103](./composition-v6.mjs)) et **96** (:105) [mesuré] ; et **mesuré sur l’image de la planche** `frame-000942` : bande d’encre 92 px de haut, cap 70 px, base 1270 → **96 px rendus**, pas 150 | trancher : soit la partition écrit 220/96, soit le code passe `echappement` à 150 (le mot-image de la scène perdra alors sa hiérarchie sinon) |
| 11,58→12,25 | « 11,0–12,0 tient ; 12,04 coupe » puis anneau à 12,25 (:67–68) | trou de **0,21 s** (12,04→12,25) sans texte ni anneau [mesuré] ; loi 8 (tenir ≥0,12 s) satisfaite **avant** la coupe | le déclarer ou avancer l’anneau à 12,04 |

### S4 · La machine (15,66 – 22,00)

| Réf. mesurée | Promesse (:45, :71–77) | Écart | Correction |
|---|---|---|---|
| onsets 18,81 · 19,48 · 20,31 exacts ; 21,10 ∈ 20,93–21,39 (conflit tranché et justifié :16) | — | aucun [mesuré] | — |
| groupe 15,92–16,20 | `ELLE N’APPARAÎT` retenu **15,91** (:15) | l’ancre est **0,01 s avant** son groupe mesuré ; la méthode interdit d’être en avance ([partition-v6.md:7](./partition-v6.md)) [mesuré] ; 10 ms = 0,6 frame → négligeable en rendu, mais la règle est enfreinte sur son propre tableau | écrire **15,92** |
| 16,50 ∈ 16,28–16,52 ; 17,18 et 17,88 ∈ le long groupe 16,88–18,22 (1,34 s de voix continue) | « 17,30 hublot s’ouvre » (:73) | **4 ancres sur 8 sont internes** ; le hublot s’ouvre à 17,30, c.-à-d. **entre** deux ancres whisper ; pire cas 17,38 / 18,08 [inféré] | vérifier à l’écoute sur l’aperçu, ou reporter l’ouverture à **17,60** (après le pire cas de `LA MACHINE EST`) |
| cercle `RING2` r = 300, cy = 900 | direction loi 5 : « fenêtre **rectangulaire** nette (S4, S6) » ([direction-v6.md:53](./direction-v6.md)) et « seulement sur un mot de geste » | le hublot est un **cercle** (`ctx.arc`, [composition-v6.mjs:669-672](./composition-v6.mjs)) et il s’ouvre sous « LA MACHINE EST », qui n’est pas un mot de geste [mesuré sur code + `frame-001068`] | amender la loi 5 (« fenêtre nette, circulaire ou carrée ») **ou** supprimer le hublot ; à trancher avant approbation |
| `quunefois` base 640, 96 px → cap top 570 ; sommet du cercle à y = 600 | « 16,50 `QU’UNE FOIS` ; anneau 2 complet à 17,00 » (:72) | le trait de l’anneau **traverse la zone capitale** du mot hairline (600 ∈ [570 ; 640]) [inféré de `:251` + `:112`, visible sur `frame-001068`] | déplacer le mot à y ≤ 545 ou y ≥ 671, ou descendre `RING2.cy` de 60 px |
| 21,10 → 22,00 | « le point s’immobilise 0,90 s (basse du film) » (:77) | conforme : `jamais` tenu jusqu’à `t1 = 22,0` ([composition-v6.mjs:160](./composition-v6.mjs)), point immobile 21,10→22,31 [mesuré] | — |
| — | — | le hublot (source 8,0 s) et la carte 01 (source 15,0 s) montrent **la même femme assise, même table, même posture** (observation directe des deux PNG de la planche : `frame-001068`, `frame-001644`) [mesuré] | changer la fenêtre S4 (p. ex. 20,0–21,8 s) ou rendre S4 typographique ; sinon le « geste » est vu deux fois pour deux idées différentes |

### S5 · La montagne (22,00 – 26,64)

| Réf. mesurée | Promesse (:46, :78–81) | Écart | Correction |
|---|---|---|---|
| 22,31 · 23,76 · 24,94 · 25,92 **tous exacts** ; groupe 22,31–23,73 = 1,42 s | « tracé 6 px, 1,42 s » (:79) | **parfaitement conformes** [mesuré] — la meilleure scène de la v6 côté audio | — |
| 24,32→24,94 sans voix | « le sommet tient pendant la pause 24,10–24,94 » (:79) | la pause mesurée est 24,32→24,94 ; 24,16/24,23/24,31 sont des clignotements de 10–40 ms au-dessus de −38 dB [mesuré] | écrire « 24,32–24,94 (0,62 s) » |
| MOUNTAIN = [140,1500]→[820,620] ; MOUNTAIN_FLAT = tous y = 1400 ([composition-v6.mjs:253-264](./composition-v6.mjs)) | « la montagne **pivote** et se réduit à **96 px** » (:80) | [mesuré] : le relief passe de **880 px à 0 px** — la ligne finale est plate ; et l’opération est une interpolation verticale sommet par sommet (`:299-300`), pas une rotation. `revue-v6.md:33` décrit déjà « ligne plate » : la planche montre donc 0 px et la partition promet 96 | soit partition → « ligne plate à y=1400, relief nul » ; soit `MOUNTAIN_FLAT[3] = [940, 1304]` pour un résidu de 96 px |
| — | `D’UN COUP` sans sortie déclarée | c’est la **seule** ligne avec une sortie (`LINE_T1 = { duncoup: 24.94 }`, `:216`) et elle s’efface par un fondu de **0,18 s** (`:460`) [mesuré] — loi 1 « aucun fondu » à l’échelle d’un mot | déclarer « 24,76–24,94 : sortie 0,18 s » ou le rendre franc (0,02 s) |

### S6 · Les gestes (26,64 – 32,68)

| Réf. mesurée | Promesse (:47, :82–87) | Écart | Correction |
|---|---|---|---|
| 26,79 · 26,99 · 28,24 · 29,58 · 29,89 · 31,01 · 32,06 exacts ; 28,50 ∈ 28,24–28,98 ; 31,37 ∈ 31,16–32,01 | 9 ancres | 7/9 exactes, 2 internes [mesuré] ; les trois respirations (27,81→28,24 = 0,43 s ; 28,98→29,58 = 0,60 s ; 30,38→31,01 = 0,63 s) portent bien les trois cartes → **[plan.md:135](../../plan.md) vérifié** | — |
| — | « `une seule phrase` (**96 px**, 200) » (:82) | [mesuré sur l’image de la planche `frame-001644`] : bande d’encre 52 px, base 1500, ascendante 1459 → **56 px rendus** ; code `base: 56` (`:126`) | partition → 56 px (cohérent avec [direction-v6.md:41](./direction-v6.md), « corps 56–64 ») |
| fenêtre B 26,79→28,10 (1,31 s) ; fenêtre C 28,24→29,10 (**0,86 s**) | « 28,24 fenêtre C … 29,10 elle se ferme » (:84–85) | durées conformes au code (`:681`, `:685`) [mesuré] ; mais 0,86 s de vidéo à 25 i/s = **21,5 images source** pour prouver « un dossier » [inféré] | allonger C à ≥ 1,20 s (28,24→29,44) ou assumer un carton sans image |
| — | ouverture des fenêtres sans durée déclarée (:82, :84) | le code dessine la fenêtre **à frame entière** (aucune iris en S6, contrairement à S4) [mesuré `:681-688`] | écrire « ouverture franche » |
| 31,01 | « les cartes s’effacent ; `60` … chute 40 px » (:86) | conforme : `c3s` finit à 31,01, `soixante` entre à 31,01, `drop` = 40 px, point dans le zéro à 31,31 = 31,01 + 0,30 [mesuré] | — |

### S7 · Le geste et le point (32,68 – 39,90)

| Réf. mesurée | Promesse (:48, :88–95) | Écart | Correction |
|---|---|---|---|
| sans-voix 32,29→32,91 ; 32,91 · 33,41 · 33,94 · 35,23 · 35,41 · 35,92 · 38,64 exacts | — | ancrages excellents [mesuré] | — |
| fin de groupe 37,73 ; onsets 37,00–37,73 puis 37,77–37,96 | `L’INERTIE` à **37,73** (:24, :93) | 37,73 est le **bord sortant** du groupe de « briser », pas l’onset suivant (37,77) → le mot est posé 0,04 s avant le prochain groupe, ce que la méthode interdit ([partition-v6.md:7](./partition-v6.md)) [mesuré] | écrire **37,77** (l’impact visuel glisse de 40 ms) ou justifier l’anticipation comme effet de frappe |
| — | « 32,68 `60` rétrécit en point » / « le zéro devient le point » (:88) | [mesuré] : de **32,68 à 32,90** le « 60 » est encore dessiné (jusqu’à l’échelle 0,02, `:493-496`) **pendant que** le point orange de 24 px est déjà posé au même anchor depuis 31,31 (`:341`) → deux objets au même endroit = « il y a un fantôme » ([critique-visuelle §3](../../../../.agents/skills/motion-design/references/critique-visuelle.md)) | `t >= 32.9` → **`t >= 32.68`** (`:493`) : le compteur disparaît à la coupe, le point quitte le zéro à 32,91 (départ réel de son trajet de 0,30 s, déjà conforme) |
| — | — | **aucune frame revue ne couvre 32,07 → 33,00** (indices 001924 puis 001980) et la planche s’arrête à 1924 en séq. 6, reprend à 1980 en séq. 7 ([revue-v6.md:97](./revue-v6.md)) [mesuré] : le raccord central du film n’a jamais été regardé | ajouter les frames **32,68 / 32,75 / 32,83 / 32,90** (indices 1961, 1965, 1970, 1974) à la planche |
| clip C 25 i/s ([media-provenance.md](../revision-v5/media-provenance.md), `SOURCE_FPS` `:628`) | « 36,86 ralenti 0,35× ; 37,31 arrêt sur image » (:92–93) | loi 6 respectée sur la **vitesse** ; sur la **cadence** : 1× = 2,4 frames de rendu par image source (judder 2-3-2-3) ; 0,35× = 0,1575 s de source en 0,45 s → 3,9 images source sur 27 frames de rendu, soit **≈8,75 images/s** vues 60 fois/s = stroboscope, pas ralenti [inféré] | le déclarer dans la partition (« ralenti rendu à 8,75 images/s de source ») et le vérifier à la lecture de l’aperçu ; sinon réduire le ralenti à 0,60× |
| 1,0 + 4,18 + 0,1575 = **5,3375 s** | « l’arrêt sur image tombe à 5,34 s de source » (:115) | conforme au dixième de frame près [mesuré] | — |
| 37,77 + 0,19 | « les deux moitiés s’écartent de **8 px** » (:93) | [mesuré] `gap = 8 * crack`, `shift = 4 * crack` (`:582-583`) → l’**écart** total vaut 8 px, chaque moitié ne bouge que de 4 px ; `revue-v6.md:67` mesure 7 px d’écart contre 11–12 px d’interlettres → la fissure reste indiscernable | `gap = 32 * crack`, `shift = 16 * crack` + chute de 4 px de la moitié droite (option b de la revue) |
| 39,53 fin du dernier groupe ; WAV 39,893 ; manifeste 39,9 | « les mots s’effacent à 39,53 ; seul le point reste ; **tenue 0,36 s** » (:95) | [mesuré] le point n’atteint sa position finale qu’à **39,67** (`:352`) → tenue réelle **0,23 s** ; les 0,36 s sont la **queue de l’audio** (39,53→39,893) [inféré] | soit clé du point 39,67 → **39,53** (tenue 0,37 s), soit écrire « tenue 0,23 s » |
| 38,64 | « coupe au noir, pas de fondu sous la voix » (:94) | conforme [mesuré] : fenêtre clip coupée à 38,64 (`:691`), état `inertie` finit à 38,64, `reste` entre à 38,64, aucun fondu global (`:473`) | — |

## 4. Anomalies transverses

1. **Loi 3 de la direction contredite** [mesuré] : « le point … s’arrête **deux fois** : sur JAMAIS et à la fin »
   ([direction-v6.md:51](./direction-v6.md)). En parcourant les clés de `dotAt` (:322-352) et les trajets de
   0,30 s : **13 immobilisations ≥ 0,80 s** hors S3/S4/S5 orbités — 1,05 s (1,32→2,37), 0,80 (5,18→5,98),
   1,14 (6,28→7,42), 0,98 (8,52→9,50), 0,82 (9,80→10,62), 1,12 (10,92→12,04), 1,57 (25,42→26,99),
   1,21 (27,29→28,50), 1,09 (28,80→29,89), 0,82 (30,19→31,01), 1,60 (31,31→32,91), 1,17 (34,24→35,41),
   1,51 (36,22→37,73) ≈ **14,0 s de point immobile** sur 38,6 s de présence. Ce ne sont pas des temps morts
   (le mot énoncé tient pendant ce temps) : c’est la **loi** qui est fausse, pas l’animation. À réécrire :
   « le point ne s’arrête que quand un mot est en cours de lecture ; deux arrêts sont des accents : 21,10 et la fin ».
2. **Grain : mouvement ambiant interdit par la loi 4** [mesuré] : `ctx.translate(-(frameIndex*37)%256,
   -(frameIndex*91)%256)` à chaque frame ([composition-v6.mjs:744](./composition-v6.mjs)) = un déplacement de
   la tuile **60 fois par seconde**, soit une ébullition permanente sur tous les plans, y compris les quatre
   scènes sur noir. Loi 4 ([direction-v6.md:52](./direction-v6.md)) : « aucun mouvement ambiant, aucune dérive
   décorative ». De plus l’amplitude d’alpha atteint `46/255` = **18 %** (`:447`) alors que la direction annonce
   « grain de film **4 %** » (:43) ; l’observation de `frame-001644` et `frame-001068` confirme un grain
   nettement visible. À trancher : tuile fixe (translation supprimée), ou loi 4 amendue, ou alpha ramené à 10.
3. **Le mot-image de S5 et le point final** [mesuré] : `L’ERREUR` à y=500 et la ligne de montagne à 1400–1500
   ne se touchent pas ; la correction consignée dans [revue-v6.md](./revue-v6.md) (défauts 3 et 4) tient dans le
   code courant.
4. **Tailles nominales ≠ tailles rendues** [mesuré] : `fitSize` réduit toute ligne au-delà de la colonne de
   888 px ([composition-v6.mjs:65-74](./composition-v6.mjs), `:224`), donc le corps « déclaré » dans
   `LINE_DEFS` est un **plafond**, jamais une garantie. La partition écrit des chiffres absolus comme s’ils
   étaient rendus. Deux cas vérifiés sur les PNG de la planche (96 px au lieu de 150 ; 56 px au lieu de 96) ;
   les autres divergences (220→200, 240→220, 56→48, 120→96, 150→120) sont relevées dans le code mais **non
   mesurées image par image** ici.
5. **Cadre de palier hors consignes** [mesuré] : la finition prévue est « contrôle à **540 × 960** (aperçu) »
   ([partition-v6.md:110](./partition-v6.md), [direction-v6.md:64](./direction-v6.md), :68). Or les paliers
   intermédiaires exclusifs en 9:16 sont **144×256 / 240×426 / 360×640**
   ([memory/agents/03-video-capcut-medias.md:22](../../../../memory/agents/03-video-capcut-medias.md)), et le
   360p est celui désigné pour « typographie, scènes denses » (:19). 540×960 n’est dans aucune rampe.
6. **La revue ne peut pas voir les entrées** [mesuré] : les 54 intervalles entre frames consécutives du lot
   `canvas-export` sont tous ≥ 0,35 s, alors qu’une entrée de mot dure **0,20 s** (`:463`) et un trajet de point
   **0,30 s** (`:317`). Aucune entrée, aucune orbite, aucune secousse de 0,12 s ne peut être observée sur ces
   images — ce que [revue-v6.md:85](./revue-v6.md) dit déjà en prose ; le chiffre confirme que ce n’est pas
   corrigeable par « plus de frames » à cette densité, et consigne l’obligation de l’aperçu animé
   ([03-video-capcut-medias.md:125](../../../../memory/agents/03-video-capcut-medias.md)).
   Les deux trous les plus longs (0,933 s) sont **exactement** aux deux raccords de scène : 5,00→5,93 et
   32,07→33,00.
7. **Binaires de police déjà dans le dossier projet** [mesuré] : `composition-v6.mjs:16-18` contient trois
   chaînes base64 qui décodent **octet pour octet** sur `work/p14-motion/fonts/inter-latin-{200,500,800}-normal.woff2`
   (23 920 / 24 272 / 24 400 octets ; SHA-256 `a95c398b…`, `f3779f1e…`, `a7d0a50f…` — ceux consignés dans
   [plan.md:126](../../plan.md)). [plan.md:126](../../plan.md) affirme qu’ils « ne sont pas ajoutés au dossier
   projet » : c’est **faux** pour l’état courant. Aucun commit n’a été fait (`?? production/`), donc la porte de
   l’approbation n’est pas encore franchie — mais l’utilisateur ne peut pas approuver en connaissance de cause
   avec ce texte en face de lui.

## 5. (a) Anomalies classées

### Bloquantes avant approbation

| # | Anomalie | Pourquoi bloquant | Coût de correction |
|---|---|---|---|
| B1 | La planche approuvable est `03b8aef7` ; le fichier courant est `c635d48a`, modifié après (01/11 04:35) ; 6 empreintes mélangées dans le lot de preuve (§1) | L’approbation ne porterait pas sur ce que le moteur dessine ; et `revue-v6.md` atteste un hash mort | re-export des 84 frames sur l’empreinte finale (action de la session détentrice du lock) |
| B2 | `?? project/00000014/production/` : l’arbre de production, la narration, les 3 MP4 et les 84 PNG ne sont nulle part ailleurs (§1) | une approbation assise sur des preuves non conservées | décision de commit (voir D3) |
| B3 | Raccord 32,68→32,90 : coexistence du « 60 » et du point au même anchor, **et** aucune frame revue dans 32,07→33,00 (§3 S7, §4.6) | c’est la promesse de continuité de tout le film (« le compteur devient le point ») ; le symptôme « fantôme » est celui que la critique visuelle interdit | 1 constante de code + 4 frames |
| B4 | Promesse « 0,27 s de noir » à 5,64 alors que LE DÉCLIC/MAGIQUE tiennent jusqu’à 5,91, dans un intervalle lui aussi non couvert (5,00→5,93) (§3 S2) | le premier raccord du film ne montre pas ce que la partition annonce | 1 valeur `t1` ou 1 ligne de texte |
| B5 | Loi 3 (« le point s’arrête deux fois ») et loi 4 (« aucun mouvement ambiant ») contredites par le code courant : 13 immobilisations ≥ 0,8 s ; grain transladé 60 fois/s (§4.1, §4.2) | l’utilisateur approuve un système dont deux lois fondatrices ne décrivent pas le rendu | réécriture de 2 lois **ou** suppression de la translation du grain |
| B6 | `L’ÉCHAPPEMENT` rendu **96 px** (mesuré sur l’image) pour 150 promis ; `une seule phrase` rendu **56 px** pour 96 promis ; `LE MOTEUR` 220 pour 240 (§3 S3, S6) | la hiérarchie par l’échelle est le principe importé de R2/R5 ; approuver la planche, c’est approuver des corps que le document n’annonce pas | trancher texte vs code, ligne par ligne |
| B7 | [plan.md:126](../../plan.md) dit les WOFF2 hors du dossier projet ; ils sont **dans** `composition-v6.mjs:16-18`, identiques octet pour octet (§4.7) | la décision « approbation du binaire » est demandée sur une prémisse fausse | aucun rendu : 1 ligne de plan.md à corriger + décision D3 |
| B8 | L’aperçu prévu est 540×960, hors des paliers autorisés (144/240/360p) (§4.5) | le rendu serait lancé sur une taille non conforme, et le contrôle de lisibilité promis ne serait pas traçable | remplacer par 360×640, ou consigner une exception justifiée |

### Non bloquantes (à consigner, ne pas re-rendre pour ça)

| # | Anomalie | Correction proposée |
|---|---|---|
| N1 | `ELLE N’APPARAÎT` ancré 15,91 alors que son groupe mesuré commence à 15,92 (10 ms d’avance, interdit par la propre méthode) | écrire 15,92 |
| N2 | `L’INERTIE` ancré 37,73 = bord **sortant** de « briser », l’onset suivant est 37,77 | écrire 37,77 ou justifier l’anticipation |
| N3 | Anneau 1 : tracé fini à 14,05 et 0,556 tour/s, non 13,45 et 0,07 tour/s ; second balayage 14,05→15,15 non déclaré | texte → 12,25–14,05 / 0,56 tour/s |
| N4 | Montagne : « pivote et se réduit à 96 px » = aplatissement vertical à **0 px** de relief | texte → « ligne plate à y=1400 » **ou** `MOUNTAIN_FLAT[3] = [940, 1304]` |
| N5 | Clip A : partition « in 0,0 », code source `t` = in 1,25 s | écrire « in 1,25 » |
| N6 | 5 lignes déclarent « chute 24 px » pour des corps ≥ 120 px que le code fait tomber de 40 px (:58, :59, :75, :89, et S1) | uniformiser sur la règle `≥120 → 40` |
| N7 | `EST` 56 promis / 48 rendu ; `L’ÉNERGIE` et `LE DÉCLIC` 220 promis / 200 rendus | idem N6 |
| N8 | Loi 5 décrit S4 en « fenêtre rectangulaire » ; le hublot est circulaire et s’ouvre sur un mot non-geste | amender la loi 5 |
| N9 | Le trait de `RÉUSSIR` est dessiné **avant** les états (`:714` vs `:716`) : il ne barre pas le mot, il n’apparaît que dans les interlettres | déplacer `drawStrike` après `drawStates` |
| N10 | Fissure de `L’INERTIE` : écart 8 px (4 px par moitié) contre 11–12 px d’interlettres → illisible, déjà ouvert dans [revue-v6.md:67](./revue-v6.md) | `gap = 32`, `shift = 16`, chute 4 px de la moitié droite |
| N11 | Trou non déclaré de 0,21 s entre 12,04 et 12,25 | le mentionner ou avancer l’anneau |
| N12 | Fenêtre C : 0,86 s de vidéo = 21,5 images source pour « prouver » un geste | allonger à ≥ 1,20 s ou assumer l’absence |
| N13 | Hublot S4 (source 8,0 s) et carte 01 S6 (source 15,0 s) montrent la même femme assise à la même table | changer une fenêtre source |
| N14 | Tenue finale du point 0,23 s, non 0,36 s | clé 39,67 → 39,53 ou texte → 0,23 s |
| N15 | [plan.md:133](../../plan.md) et :136 décrivent des défauts v5 clos ou des marges mal lues ; :134 énonce une règle que la v6 ne suit pas | réécrire les trois lignes (hors de mon périmètre d’écriture) |
| N16 | `voice-bursts.mjs` fusionne 60 ms par défaut alors que la partition documente 20 ms | consigner l’invocation exacte dans la partition |

## 6. (b) Décisions réservées à l’utilisateur — aucune n’est prise ici

1. **Approbation de la planche** (révision 85, `can_approve: true`, [revue-v6.md:92-93](./revue-v6.md)) : seul
   l’utilisateur peut approuver, et aucun aperçu n’est possible avant. Au vu de B1, la planche à approuver
   n’est pas l’état courant du moteur.
2. **Type éditorial Studio** : reste « À préciser » ([plan.md:8-9](../../plan.md), section Classification).
3. **Destination et diffusion** : non confirmées ([plan.md:9](../../plan.md)).
4. **Approbation des trois binaires Inter** : les WOFF2 sont **déjà** dans `composition-v6.mjs:16-18` (B7).
   La question réelle est donc : accepter cet état de fait, ou sortir le base64 du fichier de composition.
   Et, repli possible : [direction-v6.md:66](./direction-v6.md) déclare Bahnschrift « non livrable » si refus.
5. **Lois 3 et 4** : amender les lois pour décrire le rendu (13 arrêts, grain animé), ou corriger le code pour
   décrire les lois (B5). C’est un choix de système, pas de goût.
6. **Corps réels vs corps promis** (B6) : valider 96 px pour `L’ÉCHAPPEMENT` et 56 px pour les compléments de
   carte, ou les faire remonter.
7. **Fissure de `L’INERTIE`** (N10) et **lisibilité du bandeau** (voir §7) : les deux points ouverts de
   [revue-v6.md:67-77](./revue-v6.md) restent non tranchés ; j’apporte des chiffres, pas une décision.
8. **Palier d’aperçu** (B8) : 360×640, ou exception écrite pour 540×960.

## 7. (c) Critique de lisibilité — 1080 × 1920 et 540 × 960

Échelle de conversion : un corps de `n` px à 1080 devient `n/2` px à 540, et `n × 390/1080 = n × 0,361` px sur
un téléphone de 390 px de large en logique [inféré du format].

| Élément (valeur courante mesurée dans le code) | 1080×1920 | 540×960 | 390 px (téléphone) | Avis |
|---|---|---|---|---|
| bandeau + index, 24 px, +0,18 em, alpha 0,45 (`:611-614`) | 24 px | 12 px | **8,7 px** | fragile : sous le seuil pratique de capitales espacées ; illisible sur vidéo (mesure ci-dessous) |
| `SECONDES` 24 px (`:131`) | 24 px | 12 px | 8,7 px | idem, mais seul sur noir → acceptable |
| `TU NE COMMENCERAS` / `D’UN COUP` 32 px (`:117`, `:121`) | 32 px | 16 px | **11,6 px** | limite : ces deux lignes portent une idée entière à la plus petite taille du film |
| micro 48 px (`MAIS`, `EST`, `C’EST`, `PAS POUR`) | 48 px | 24 px | 17,3 px | maîtrisé |
| corps 56 px (mécanisme S2, compléments de carte S6) | 56 px | 28 px | 20,3 px | maîtrisé |
| titres 96–120 px | 96–120 | 48–60 | 34,7–43,3 | maîtrisé |
| mots-images 200–300 px | 200–300 | 100–150 | 72–108 | maîtrisé |
| compteur 420 px | 420 | 210 | 151,7 | maîtrisé |
| point orange, rayon 12 px → **diamètre 24 px** (`:13`, `:732`) | 24 px | 12 px | **8,7 px** | fragile : le seul objet continu du film est à la plus petite taille du film ; [direction-v6.md:65](./direction-v6.md) propose déjà 32 px si le contrôle échoue |
| anneau 4 px, ligne de montagne 6 px, trait 6 px (`:563`, `:741`) | 4–6 px | 2–3 px | 1,4–2,2 px | le trait de montagne devient un cheveu à 390 px ; à vérifier sur l’aperçu 360p, pas sur une frame |

**Contraste mesuré sur les PNG de la planche** (profil de luminance, bande du bandeau x = 96–600, y = 96–142
contre une bande de fond y = 170–216) :

| Frame | t | Fond (moyenne / max) | Bandeau (moyenne / max) | Écart de pointe | Rapport de luminance [inféré, sRGB] |
|---|---|---|---|---|---|
| 002016 | 33,60 | 162,1 / 185,7 | 164,0 / 208,6 | **+23 niveaux** | ≈ **1,3 : 1** |
| 002172 | 36,20 | 162,0 / 186,4 | 164,0 / 208,1 | +22 niveaux | ≈ 1,3 : 1 |
| 002274 | 37,90 | 162,8 / 186,4 | 165,1 / 208,9 | +22 niveaux | ≈ 1,3 : 1 |
| 001800 | 30,00 (noir) | 17,4 / 55,1 | 29,8 / 139,0 | +84 niveaux | ≈ 4,0 : 1 |

Lecture : le bandeau est **lisible sur noir (≈4 : 1)** et **pratiquement invisible sur mur clair (≈1,3 : 1)**,
ce que [revue-v6.md:73-74](./revue-v6.md) notait à l’œil. Ajout décisif : la solution (b) proposée par la revue
(0,45 → 0,65) ne **résout pas** le problème — 0,65 sur un fond à 186 donne ≈222, soit ≈1,4 : 1 seulement ;
l’opacité seule ne peut pas battre un fond clair. Atteindre ≥ 3 : 1 exige de **sombre le tiers haut**
(voile ≥ 70 %, option c) ou de remonter l’alpha vers 0,9, ou de sortir le bandeau des zones vidéo.
Le « contraste ivoire/noir ≥ 12:1 » promis par [partition-v6.md:110](./partition-v6.md) ne couvre pas ce cas :
il porte sur le texte sur noir, pas sur la typographie de service posée sur du filmé.

**Ce que la planche montre déjà bien** [mesuré sur deux images] : la grille de 96 px est tenue, les fenêtres
carrées sont nettes et sans débord, le point ne traverse aucun mot, la hiérarchie graisse 800 / hairline 200
fonctionne à 1080. Les deux réserves optiques propres aux images regardées : le grain est beaucoup plus présent
que les « 4 % » déclarés, et en S4 l’arc de l’anneau passe dans la zone haute de `QU’UNE FOIS`.

## 8. Ce que cet audit ne prouve pas

- Rien sur le **mouvement** : aucun rendu, aucun visionnage, aucune écoute. Tout ce qui touche aux 0,20 s
  d’entrée, aux orbites, à la secousse de 20,8 Hz, au ralenti 0,35× et à l’ébullition du grain est une
  **analyse de code**, pas une observation d’image.
- Les mesures de pixels portent sur **4 PNG existants** de l’empreinte `03b8aef7` ; elles ne disent rien de
  l’empreinte courante `c635d48a`.
- Les corps rendus des autres lignes divergentes (N6, N7) ne sont pas mesurés image par image.
- Les fenêtres source 8,0 / 15,0 / 19,0 s n’ont pas été vérifiées dans leur contenu hors des deux frames
  regardées ; seul le clip 4769541 a une vérification consignée ([partition-v6.md:115](./partition-v6.md)).
- Les rapports de luminance sont calculés en sRGB linéarisé depuis les niveaux mesurés [inféré] ; ils ne sont
  pas une mesure perceptuelle sur écran.
- La session sœur détient `.track-content-preview.lock` et édite `composition-v6.mjs` : toute citation de ligne
  de ce fichier est valable pour `c635d48a` au 2026-11-01 et doit être re-vérifiée après la prochaine édition.
