# Partition — révision v6

> Direction : [direction-v6.md](./direction-v6.md). Cette partition remplace les ancrages de la v5 : chaque mot posé à l’image est calé sur le début d’un groupe voisé mesuré dans le WAV, ou sur l’onset whisper quand aucun groupe ne permet de trancher.

## Méthode des ancrages

1. **Enveloppe RMS** — `work/p14-motion/voice-bursts.mjs` lit `production/revision-v5/audio/narration.wav` (PCM 16 bits, 48 kHz, stéréo) et calcule le RMS par pas de 10 ms ; seuil −38 dB, fusion des trous inférieurs à 20 ms. Chaque intervalle obtenu est un **groupe voisé**. Le début d’un groupe est l’onset de la voyelle ; pour un mot qui commence par une consonne sourde (/t/, /k/, /p/, /f/, /s/, /ʃ/), le phonème précède de 30 à 80 ms, donc le texte arrive au plus tard au groupe voisé, jamais avant.
2. **Onsets internes** — `work/p14-motion/narration-words.json` (whisper `ggml-base`, `-ml 1`) donne les frontières à l’intérieur d’un groupe, précision déclarée ±0,2 s. **Quand whisper contredit l’enveloppe, l’enveloppe fait foi.**
3. **Conflits tranchés par la mesure** :

| Mot | Whisper | Retenu | Preuve |
|---|---|---|---|
| `MAIS` | 5,64 | **5,91** | souffle 5,50–5,90 (−44 à −53 dB), montée à −22 dB en 5,92 |
| `TON CERVEAU` | 7,84 | **8,22** | premier groupe voisé 8,22–8,98 |
| `ELLE` | 15,68 | **15,91** | groupe 15,92–16,20 ; silence mesuré avant |
| `JAMAIS` | 21,59 | **21,10** (±0,08) | whisper le place après la fin mesurée de la parole (21,39) ; il occupe la dernière syllabe du groupe 20,93–21,39 |
| `L’ERREUR` | 22,00 | **22,31** | groupe 22,31–23,73 |
| `RÉDUIS` | 24,68 | **24,94** | groupe 24,94–25,83 |
| `ÉCRIT` | 26,96 | **26,79** | groupe 26,79–26,86 (attaque de « é ») |
| `OUVRE` | 28,12 | **28,24** | groupe 28,24–28,40 |
| `CHAUSSE` | 29,24 | **29,58** | aucun groupe entre 29,00 et 29,58 |
| `FAIT` | 32,68 | **32,91** | souffle 32,60–32,90, montée à −26 dB en 32,91 |
| `PAS` | 34,96 | **35,23** | silence mesuré 34,49–35,23 |
| `L’INERTIE` | 37,70 | **37,73** | minimum local 37,73–37,77, silence dès 37,96 |
| `D’UN COUP` | 24,10 | **23,76** | groupe 23,76–24,10 (0,34 s pour /dœ̃ ku/) |

Les autres onsets viennent de whisper sans conflit mesuré ; ils gardent la tolérance ±0,2 s. Le texte peut donc précéder son mot de 0,2 s au pire sur ces mots-là, et n’est jamais en avance sur un ancrage mesuré.

## Ancrages mesurés

| Élément | Temps | Source |
|---|---|---|
| Coupes de scène | 5,640 · 12,040 · 15,660 · 22,000 · 26,640 · 32,680 | `scene_boundaries_v5` (toutes dans une respiration) |
| Première parole | 0,32 | groupe voisé 0,32–0,55 |
| Dernière parole | 39,53 | groupe voisé 38,64–39,53 |
| Durée totale | 39,893 | WAV |

## Beats par scène

| Scène | Bornes | Fonction | États (ancres mesurées) |
|---|---|---|---|
| 1 · L’attente | 0–5,64 | Nommer quatre attentes, une à une, plein cadre | `TU ATTENDS` 0,32 · `L’ENVIE` 1,25 · `LE BON MOMENT` 2,37 · `L’ÉNERGIE` 3,13 / `PARFAITE` 3,92 · `LE DÉCLIC` 4,34 / `MAGIQUE` 4,88 |
| 2 · Le verdict | 5,64–12,04 | Retourner l’attente en fait biologique | `MAIS` 5,91 · `LA VÉRITÉ` 5,98 · `BIOLOGIQUE` 6,41 · `EST` 7,01 · `BRUTALE` 7,42 · mécanisme 8,22 / 9,50 / 10,62 |
| 3 · Le moteur | 12,04–15,66 | Nommer le moteur et l’échappement | `LA MOTIVATION` 12,25 · `N’EST PAS` 12,99 · `LE MOTEUR` 13,90 · `C’EST` 14,53 · `L’ÉCHAPPEMENT` 14,75 |
| 4 · La machine | 15,66–22,00 | La machine tourne avant l’envie ; l’attente l’arrête | `ELLE N’APPARAÎT` 15,91 · `QU’UNE FOIS` 16,50 · `LA MACHINE EST` 17,18 · `DÉJÀ LANCÉE` 17,88 · `SI TU ATTENDS` 18,81 · `D’ÊTRE PRÊT` 19,48 · `TU NE COMMENCERAS` 20,31 · `JAMAIS` 21,10 |
| 5 · La montagne | 22,00–26,64 | Rendre l’effort absurde par l’échelle | `L’ERREUR` 22,31 · tracé 22,31–23,73 · `D’UN COUP` 23,76 · `RÉDUIS LES EFFORTS` 24,94 · `À L’ABSURDE` 25,92 |
| 6 · Les gestes | 26,64–32,68 | Donner trois gestes concrets, puis le compteur | `ÉCRIS` 26,79 · `UNE SEULE PHRASE` 26,99 · `OUVRE` 28,24 · `UN DOSSIER` 28,50 · `CHAUSSE` 29,58 · `TES BASKETS` 29,89 · `60` 31,01 · `SECONDES` 31,37 · `D’ACTION` 32,06 |
| 7 · Le geste et le point | 32,68–39,90 | Passer du mot au corps, puis laisser le point | `FAIS CE GESTE` 32,91 · `MINUSCULE` 33,41 · `MAINTENANT` 33,94 · `PAS POUR` 35,23 · `RÉUSSIR` 35,41 · `TOUT DE SUITE` 35,92 · `L’INERTIE` 37,73 · `LE RESTE` 38,64 · `SUIVRA` 39,37 |

## Seconde par seconde

Chaque ligne décrit ce qui change dans la seconde. Toutes les heures sont en secondes, bornes incluses à gauche. `P` = position du point orange ; « point final » désigne la fin du dernier mot affiché, calculée sur la largeur réelle du texte.

| t (s) | Image | Type | Point P | Transition / force |
|---|---|---|---|---|
| 0,0–1,0 | Noir | Micro-ligne + `01/07` dès la frame 0 ; 0,32 `TU` / `ATTENDS` (220 px, 800) | Absent | Chute de 40 px, sortie cubique 0,20 s |
| 1,0–2,0 | 1,25 coupe plein cadre sur clip A (in 0,0, 1×) | 1,25 `L’ENVIE` (220 px) remplace le bloc | Naît au point final à 1,32 | Coupe franche ; apparition 0,10 s |
| 2,0–3,0 | Clip A continue | 2,37 `LE BON` / `MOMENT` (220 px) | Voyage au nouveau point final (0,30 s) | Remplacement dur + chute 24 px |
| 3,0–4,0 | Clip A continue | 3,13 `L’ÉNERGIE` (220 px) ; 3,92 `PARFAITE` (200 px, 200) | Voyage au point final | Remplacement dur ; PARFAITE chute 24 px |
| 4,0–5,0 | Clip A continue | 4,34 `LE DÉCLIC` (220 px) ; 4,88 `MAGIQUE` (200 px) | Voyage au point final | Remplacement dur |
| 5,0–6,0 | 5,64 coupe au noir | 0,27 s de noir ; 5,91 `MAIS` (48 px, 500) ; 5,98 `LA VÉRITÉ` (160 px, 800) | Reste au point final de `MAGIQUE` puis glisse vers `VÉRITÉ` | Coupe franche ; le point ne coupe pas, il glisse |
| 6,0–7,0 | Noir | 6,41 `BIOLOGIQUE` (160 px, 200) sous `LA VÉRITÉ` ; 7,01 `EST` (56 px, 500) ; 7,42 `BRUTALE` (300 px, 800) | Voyage vers le point de `BRUTALE` | `BRUTALE` tombe de 40 px + secousse 12 px / 0,12 s ; les lignes précédentes s’effacent |
| 7,0–8,0 | Noir | `BRUTALE` seul ; 8,22 il passe à 16 % et monte en y=420 ; 8,22 ligne 1 `TON CERVEAU N’EST PAS CONÇU` (56 px, 500/200) | Voyage vers le point de la ligne 1 | Chute 24 px ; le mot-image devient fantôme |
| 8,0–9,0 | Noir | Ligne 1 tient | Point final ligne 1 | Aucun mouvement |
| 9,0–10,0 | Noir | 9,50 ligne 2 `POUR TE DONNER ENVIE` (56 px, 500/200) | Voyage au point ligne 2 | Chute 24 px |
| 10,0–11,0 | Noir | 10,62 ligne 3 `AVANT D’AVOIR BOUGÉ.` (56 px, 500/800) | Voyage au point ligne 3 | Chute 24 px |
| 11,0–12,0 | Noir | Tient ; 12,04 coupe | Point final ligne 3 | Coupe franche |
| 12,0–13,0 | Noir | 12,25 anneau 1 se trace (12,25–13,45) ; `LA MOTIVATION` (120 px, 800) | Entre dans l’anneau par le bas | Tracé 0,07 tour/s ; le point suit l’arc |
| 13,0–14,0 | Noir | 12,99 `N’EST PAS` (120 px, 200) ; 13,90 `LE MOTEUR` (240 px, 800) remplace les deux lignes | Orbite dans l’anneau | Remplacement dur ; l’anneau se ferme sauf une ouverture à 3 h |
| 14,0–15,0 | Noir | 14,53 `C’EST` (48 px, 500) ; 14,75 `L’ÉCHAPPEMENT` (150 px, 800) | Traverse l’ouverture et sort à droite à 15,35 | Accélération 0,6 s, sans rebond |
| 15,0–16,0 | 15,66 coupe ; anneau 2 se trace (15,66–16,90) | 15,91 `ELLE N’APPARAÎT` (120 px, 800) | Réentre à gauche à 15,66, orbite | Enroulement du point : sortie droite → entrée gauche |
| 16,0–17,0 | Noir | 16,50 `QU’UNE FOIS` (120 px, 200) ; anneau 2 complet à 17,00 | Orbite | Chute 24 px |
| 17,0–18,0 | 17,30 hublot s’ouvre (clip B, in 8,0, 1×) | 17,18 `LA MACHINE EST` (150 px, 800) ; 17,88 `DÉJÀ LANCÉE` | Orbite autour du hublot | Iris 0,57 s ; la machine devient visible |
| 18,0–19,0 | Hublot plein ; 18,81 il se ferme (0,31 s) | 18,81 `SI TU ATTENDS` (120 px, 800) | Orbite | Fermeture du hublot : on ne voit plus la machine quand on attend |
| 19,0–20,0 | Noir | 19,48 `D’ÊTRE PRÊT` (120 px, 800) | Orbite ralentie | Chute 24 px |
| 20,0–21,0 | Noir | 20,31 `TU NE COMMENCERAS` (32 px, 500) | Orbite finissante | Aucun mouvement fort |
| 21,0–22,0 | Noir | 21,10 `JAMAIS` (300 px, 800) | S’arrête net en bas de l’anneau à 21,10 | Chute 40 px ; le point s’immobilise 0,90 s (basse du film) |
| 22,0–23,0 | Noir ; 22,31 la ligne de montagne commence à se tracer | 22,31 `L’ERREUR` (160 px, 800) | Repart, monte avec la pointe du tracé | Le point reprend au moment où la solution est dite |
| 23,0–24,0 | Noir | Tracé 22,31–23,73 ; 23,76 `D’UN COUP` (32 px, 500) près du sommet | Pointe du tracé | Tracé 6 px, 1,42 s ; le sommet tient pendant la pause 24,10–24,94 |
| 24,0–25,0 | Noir | 24,94 effondrement (0,48 s) ; 24,94 `RÉDUIS LES EFFORTS` (72 px, 800) | 24,94–25,42 chute du sommet vers le segment | La montagne pivote et se réduit à 96 px ; le point tombe avec elle |
| 25,0–26,0 | Noir | 25,92 `À L’ABSURDE` (72 px, 200) | Posé à l’extrémité du segment | Aucun mouvement |
| 26,0–27,0 | 26,79 fenêtre B s’ouvre (in 15,0, 1×) | 26,79 carte 01 `01 ÉCRIS` (96 px, 800) ; 26,99 `une seule phrase` (96 px, 200) | Voyage au point de la carte 01 | Fenêtre rectangulaire nette, sans bordure |
| 27,0–28,0 | Fenêtre B jusqu’à 28,10 | Carte 01 tient | Point final carte 01 | La main qui écrit prouve « une seule phrase » |
| 28,0–29,0 | 28,24 fenêtre C (in 19,0, 1×) | 28,24 carte 02 `02 OUVRE` ; 28,50 `un dossier` | Voyage au point carte 02 | Le mur d’images prouve « dossier » |
| 29,0–30,0 | 29,10 fenêtre C se ferme | 29,58 carte 03 `03 CHAUSSE` ; 29,89 `tes baskets` | Voyage vers le bord droit | Aucune image pour les baskets : absence assumée |
| 30,0–31,0 | Noir | 31,01 les cartes s’effacent ; `60` (420 px, 800) | Entre dans le zéro de `60` | Chute 40 px du compteur |
| 31,0–32,0 | Noir | 31,37 `SECONDES` (24 px, 500, +0,18 em) à droite du zéro | Dans le zéro | Aucun tick : le compteur ne ment pas |
| 32,0–33,0 | 32,68 coupe ; clip C plein cadre (in 1,0, 1×) | 32,06 `D’ACTION` (120 px, 800) ; 32,68 `60` rétrécit en point ; 32,91 `FAIS CE GESTE` (120 px, 800) | Le zéro devient le point à 32,68 | Le compteur devient le point : continuité |
| 33,0–34,0 | Clip C : la femme entre par la porte, tasse à la main | 33,41 `MINUSCULE` (120 px, 200) ; 33,94 `MAINTENANT` (200 px, 800) | Sur la main ou le buste, jamais sur le visage | Chute 24 px par ligne |
| 34,0–35,0 | Clip C continue | Rien de nouveau | Point final de `MAINTENANT` | Aucun mouvement |
| 35,0–36,0 | Clip C continue | 35,23 `PAS POUR` (48 px, 500) ; 35,41 `RÉUSSIR` (180 px, 800) + trait de 6 px ; 35,92 `TOUT DE SUITE` (56 px, 200) | Voyage vers `RÉUSSIR` | Le trait barre le mot en 0,18 s |
| 36,0–37,0 | 36,86 ralenti 0,35× | `TOUT DE SUITE` tient | Immobile | Aucun nouveau texte |
| 37,0–38,0 | 37,31 arrêt sur image (sur `BRISER`) | 37,73 `L’INERTIE` (300 px, 800) ; 37,77 la fissure s’ouvre (0,19 s) | Frappe `L’INERTIE` à 37,73 | Impact : secousse 12 px / 0,12 s, échelle 1,04, rotation −1,2° ; les deux moitiés s’écartent de 8 px |
| 38,0–39,0 | Image figée jusqu’à 38,64 | 38,64 coupe au noir ; `LE RESTE` (96 px, 800) | Se pose au point final | Coupe franche sur la respiration, pas de fondu sous la voix |
| 39,0–39,893 | Noir | 39,37 `SUIVRA.` (96 px, 200) ; 39,53 les mots s’effacent ; seul le point reste | Point final, immobile | Tenue 0,36 s puis fin |

## Chaînes d’attention par scène

- **S1** : le regard va au bloc `TU ATTENDS` parce qu’il apparaît seul sur noir ; il apprend que l’attente est le sujet ; le point naît ensuite au mot `ENVIE`, ce qui prépare S2 où il restera le seul survivant.
- **S2** : le regard va à `BRUTALE` parce que c’est le seul mot à 300 px et qu’il tremble ; il apprend le verdict ; la ligne de mécanisme en dessous explique pourquoi, et le point conduit la lecture de ligne en ligne.
- **S3** : le regard suit le point dans l’anneau parce que c’est le seul mouvement ; il apprend que le moteur tourne ; `L’ÉCHAPPEMENT` et la sortie du point montrent que l’envie est une conséquence, pas une cause.
- **S4** : le regard va au hublot parce qu’il s’ouvre sur une main réelle ; il apprend que la machine est déjà lancée ; quand le hublot se ferme, `JAMAIS` et l’arrêt du point disent le coût de l’attente.
- **S5** : le regard suit la ligne qui monte parce qu’elle se trace ; il apprend l’ampleur de l’erreur ; le sommet tient pendant la pause, puis l’effondrement en 96 px rend l’effort absurde par le contraste d’échelle, pas par un commentaire.
- **S6** : le regard va de carte en carte parce que chacune tombe sur un verbe ; il apprend trois gestes possibles ; le compteur `60` donne la mesure du temps, et le point entre dans son zéro pour devenir la promesse.
- **S7** : le regard va à la femme qui entre avec sa tasse parce que c’est la première fois que le corps agit ; il apprend que le geste est minuscule et réel ; l’arrêt sur image fige la foulée au mot `L’INERTIE`, puis le point seul sur noir termine la chaîne sur l’objet qui a traversé tout le film.

## Passes de finition prévues

1. **Structure** : chaque coupe tombe dans une respiration mesurée ; chaque ancrage mesuré ne précède pas son mot ; les ancrages whisper restent dans leur tolérance de ±0,2 s, vérifiée à l’oreille sur le rendu.
2. **Lecture** : contrôle à 540 × 960 (aperçu) et 1080 × 1920 (frame) ; trois lignes maximum, aucune ligne ne change de largeur, contraste ivoire/noir ≥ 12:1.
3. **Mouvement** : contrôle des vitesses d’entrée, de l’orbite, de l’effondrement et de la fissure sur rendu 540 × 960 à 60 i/s ; supprimer tout mouvement sans cause parlée.

## Ce qui reste à vérifier sur frames

- ~~La tenue du segment de marche 6,5–13,4 s du clip 4769541~~ **Vérifié sur frames le 2026-10-31** : ce segment montre une femme qui se penche sur la table puis s’assied, pas une marche. Le seul geste corporel continu du clip est l’entrée par la porte, 1,0–6,0 s, tasse à la main (contrôlé à 0,3 · 2,0 · 4,0 · 5,0 · 6,0 s). La scène 7 passe donc en 1,0 s en entrée ; l’arrêt sur image à 37,31 tombe à 5,34 s de source, en pleine foulée. Fenêtre C de la scène 6 déplacée à 19,0 s pour ne pas montrer cette marche avant la scène 7.
- La lisibilité du point à 24 px et de `JAMAIS` à 300 px sur 390 px de large.
- Le coût du grain et de l’étalonnage vidéo par frame.
- La police : approbation avant tout ajout de binaire au dossier projet.
