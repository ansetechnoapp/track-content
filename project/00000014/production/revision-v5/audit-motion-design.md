# Audit motion design — composition v5

Date : 2026-10-31. Objet : `composition-v5.mjs` (1080 × 1920, 60 i/s, 39,9 s) et son manifeste.
Nature : **audit de code et de géométrie, sans rendu**. Aucun MP4 et aucune des 84 styleframes listées par `studio-review.json` (`design-frames/`) n'existe dans le dossier. Conformément à Critique visuelle §1, rien ici ne prouve la qualité visuelle du film ; chaque constat devra être confronté au premier rendu.

Registre vérifié avant travail : `pnpm run project:registry-audit` → « synchronisé » (14 dossiers, parité Studio/D1, Desktop, CapCut).

## Faits mesurés (avec source)

Mesures externes (ffprobe, 2026-10-31) : narration.wav = 39,893 s PCM 16 bits ; B-roll 4769547 = 11,40 s, 4769553 = 38,60 s, 4769541 = 33,88 s, tous trois 1440 × 2732 à 25 i/s.

| # | Fait | Preuve | Effet attendu sur le spectateur |
|---|---|---|---|
| 1 | Les 3 clips B-roll sont remappés linéairement sur leur segment : 11,35 s de source sur 12,04 s (0,94×), 38,55 s sur 20,64 s (**1,87×**), 33,83 s sur 7,22 s (**4,69×**) | `composition-v5.mjs:92-94` + durées ffprobe | Le dernier plan (bureau) est un accéléré irregardable ; aucun de ces retimings n'est une décision consignée |
| 2 | Le point d'impulsion de la scène 2 quitte son axone : au-delà de 40 % du trajet, `dotY` reste à −40 alors que le tracé redescend à −80 ; le dot flotte à ~40 px du fil sur ~40 % du parcours | `composition-v5.mjs:162-166` | Trajectoire incohérente ; l'objet se détache de la relation qu'il est censé incarner |
| 3 | Scène 6 : le cercle « 60 s » (centre y=160, rayon 155 + ticks à +38) et le label « D'ACTION » (baseline 380) arrivent respectivement à y=1643 et ~1670 absolus, à l'intérieur de la bande B-roll 1530–1775 | `composition-v5.mjs:326-340` vs `:111` et `:130` | Collision confirmée : texte et compteur chevauchent la vidéo du bas |
| 4 | Le « grain film » est statique : les 110 positions ne dépendent d'aucune variable temporelle, dessinées identiques à chaque frame | `composition-v5.mjs:129` | Poussière fixe collée à l'écran, pas du grain vivant ; contraire à « Lumière et matière » (fichier 03) |
| 5 | `text()` comprime silencieusement tout dépassement (`size *= max/measured`) | `composition-v5.mjs:40-44` | Les corps varient selon la longueur du texte → hiérarchie typographique instable d'une scène à l'autre |
| 6 | Polices `Impact` + `Arial` invoquées sans `FontFace` chargé | `composition-v5.mjs:40-45` ; Patterns Canvas §5 (le runtime ne charge aucune police) | Rendu dépendant des polices installées sur la machine ; non reproductible ; signature « amateur » documentée |
| 7 | Le sur-titre porte « UNE MINUTE POUR COMMENCER » et l'en-tête du fichier dit « Une minute pour commencer » | `composition-v5.mjs:115` et `:1` | Prop incohérent avec le titre du projet (« 60 secondes pour commencer ») — crédibilité (fichier 03) |
| 8 | Un seul geste de raccord pour les 6 transitions : le wipe diagonal orange | `composition-v5.mjs:411-417` | Raccords mécaniques, « tout se ressemble » (Critique visuelle §3) |
| 9 | Scène 7 : le plan de review termine sa composition à u≈5,8 s (`frame-002304` « rings alpha<0.1 ») puis ne fait plus que fondre (`:002340` fade 10 % à 6,20–6,37 ; `:002376` fade ~70 % à 6,80–6,93). Or la dernière phrase parlée, « le reste suivra », tient u=5,96–6,85 (audio 38,643–39,534 s) | `studio-review.json` scène 7 + [`narration-prosody-v1.json`](narration-prosody-v1.json) | Le climax verbal tombe pendant que l'image s'éteint : la fin n'est plus tenue par le visuel mais par un fondu |
| 10 | « BOUGE D'ABORD » apparaît à u=3,0 s dans une scène qui finit à 3,62 s | `composition-v5.mjs:224-226` | 0,62 s de lecture pour la conclusion clé de la scène 3 |
| 11 | Deux indicateurs de progression simultanés en bas de cadre (barre linéaire + 7 points de scène) | `composition-v5.mjs:125-127` | Concurrence d'attention entre deux repères qui disent la même chose |
| 12 | Caption posée à y=735–738, là où le dégradé tombe à ~35 % d'opacité (arrêt à 0,38) sur un B-roll de fenêtre lumineux | `composition-v5.mjs:105, 121-123` | Lisibilité probablement insuffisante — **à vérifier sur rendu** |
| 13 | Le texte réel de `narration.wav` était absent du dossier : ni `narration-v1.txt`, ni transcript ; les « timecodes Whisper » cités en tête de code ne sont consignés nulle part | en-tête `composition-v5.mjs:2` ; `ls production/` | Tous les beats sont calés sur des temps de code, pas sur des mots entendus ; la correspondance caption ↔ voix est invérifiable |
| 14 | `Info.md:24` et `plan.md:22` citent `media-provenance.md`, fichier absent du dossier | `find project/00000014 -name media-provenance.md` → rien | Référence cassée ; la provenance n'existait que dans le manifeste |
| 15 | Deux des six raccords n'ont **aucune marge audio** : au cut 5,64 s la voix reprend à 5,646 s (marge 6 ms) et au cut 32,68 s à 32,688 s (marge 8 ms). Les quatre autres laissent 0,16 à 0,32 s | [`narration-prosody-v1.json`](narration-prosody-v1.json) → `boundaries` | Le wipe diagonal (≈0,25 s) de ces deux scènes recouvre le premier mot parlé : l'image change au moment où le spectateur entend la nouvelle idée |
| 16 | Les 21 respirations ≥0,22 s ne sont pas réparties uniformément : S1 en porte 3, S6 3, S7 4, mais S2, S3 et S5 une seule chacune sur 6,40 / 3,62 / 4,64 s | `narration-prosody-v1.json` → `beats_by_scene` | Une scène sans respiration ne peut pas encaisser plusieurs révélations successives ; le plan v5 de la scène 2 en empile six entre 0,23 et 2,20 s |
| 17 | Indépendamment du calage, les particules orbitales de la scène 7 occupent y −140..60 alors que la baseline de « L'INERTIE » est à 20 | `composition-v5.mjs:373-386` | Décor concurrent du titre au sein d'une même scène |

## Diagnostic par symptôme

- **« Tout se ressemble »** : la même base se répète 7 fois — même reveal de titre par clip (`:117-119`), même caption mot à mot, même wipe, même en-tête, même grain. Les différences entre scènes ne tiennent qu'au diagramme central.
- **Accent suremployé** : l'orange est à la fois la 2ᵉ ligne de titre systématique (`:119`), la barre de progression, les flèches, les ratures, les anneaux et le cercle 60 s. Une couleur d'accent doit porter une idée reconnaissable (Direction artistique §4) ; ici elle ne désigne plus rien.
- **Ce qui tient** : la palette courte (`:6`) est cohérente ; la barre de progression est honnête (linéaire, `:125`) ; plusieurs gestes ont un vrai verbe — rature de « JAMAIS PRÊT » (barrer), cube qui se fragmente en un seul geste (réduire), flèche ACTION→MOTIVATION avec « PAS L'INVERSE » (causalité). Le squelette de sens des 7 scènes est bon ; c'est la couverture temporelle, la matière typographique et le rapport au B-roll qui pèchent.

## Ce que cet audit ne prouve pas

Lisibilité réelle des captions et titres sur le B-roll, perception du rythme à vitesse réelle, adéquation des 3 plans filmés aux 7 scènes, qualité du tracé à l'échelle. Ces points exigent un rendu de travail (palier 240p, 60 i/s) relu selon les trois passes du fichier 03. Le calage voix/animation, lui, est désormais mesuré (voir la section narration) : il l'est entre le plan de review et l'audio réel, pas entre l'image rendue et l'audio.

## Traçabilité du texte de narration — résolu le 2026-10-31

Le v5 a été transféré du projet 9 le 2026-10-31. Le texte de `narration.wav` a été reconstitué le même jour par transcription locale whisper.cpp (`tools/whisper/Release/whisper-cli.exe`, modèle `models/ggml-base.bin`, langage fr, `-ml 1`) : texte consigné dans [`../narration-v1.txt`](../narration-v1.txt), timecodes de mots dans [`narration-word-timings.json`](narration-word-timings.json). Quatre artefacts ASR corrigés par recoupement avec les captions v5 : « déclique » → déclic, « réduit les forts » → réduis l'effort, « écrit » → écris, « chausses tébasquettes » → chausse tes baskets.

**Limite mesurée de ce fichier** : les timecodes whisper sont contigus par construction (`to` d'un token = `from` du suivant sur les 203 tokens bruts), donc `e` ne mesure pas une pause mais le début du mot suivant, et les onsets accusent un décalage systématique de −0,21 à −0,32 s au droit des frontières de scène (seul « écrit » est à +0,16 s). Les pauses réelles et les reprises de voix ont donc été mesurées séparément sur le WAV (`ffmpeg silencedetect noise=-38dB d=0.22`) dans [`narration-prosody-v1.json`](narration-prosody-v1.json). Les chiffres ci-dessous utilisent l'audio, pas whisper.

Constat de calage : **les six frontières `TIMES` (5,64 / 12,04 / 15,66 / 22,00 / 26,64 / 32,68) tombent toutes dans une respiration réelle**, la structure de scène est donc juste. Ce qui n'est pas ancré, ce sont les beats internes, et ils sont en avance — pas en retard :

| Mot ou phrase | Dit (secondes audio, local à la scène) | Plan v5 (local) | Écart |
|---|---|---|---|
| « brutale » (S2) | 7,46–7,69 · u 1,82–2,05 | pic « BRUTALE » 3,87–4,03 | visuel +1,8 s après le mot |
| « l'échappement » (S3) | 14,53–15,27 · u 2,49–3,23 | cercle d'échappement dès 1,63 | visuel −0,9 s avant le mot |
| « mais pour briser l'inertie » (S7) | 36,86–38,03 · u 4,18–5,35 | « BRISE » plein à 1,72–1,88 | visuel −2,5 s avant le mot |
| « le reste suivra » (S7) | 38,643–39,534 · u 5,96–6,85 | fondu global 6,20→6,93 | l'image s'efface sous la dernière phrase |
