# Revue des frames de contrôle — révision 6

Composition : `production/revision-v6/composition-v6.mjs` · SHA-256 au moment de la revue :
`03b8aef7d52bdf998b253d8cb39a554f5d882ad01ef7d9e608ac5c53749c4565`
Manifeste : `production/revision-v6/render-manifest-v6.json` (1080 × 1920, 60 i/s, 39,9 s).
Chaque frame ci-dessous est un rendu réel du moteur Canvas/WebCodecs, exporté dans
`production/design-frames/canvas-export/` avec son rapport JSON (index, temps, hash de composition).

> Provenance précisée le 2026-11-02 : le tableau « Frames vérifiées » ci-dessous documente la passe initiale de composition `03b8aef7…`; il ne certifie pas à lui seul la composition finale `4953b354…` du master. Parmi les 270 rapports d’export présents, seul celui de la frame 2274 porte ce hash final. Les preuves du master livré — frame 2274 comparée à la planche approuvée, empreinte du MP4 et contrôles FFprobe — sont décrites dans « Rendu final ».

## Méthode

- 23 frames de contrôle réparties sur les 7 scènes, rendues avec la composition `03b8aef7…` de cette passe initiale.
- Mesures d'image (profil de luminance, colonnes sans encre) pour vérifier les bords de fenêtre,
  les écarts typographiques et les débattements, au lieu de juger à l'œil seul.
- Chaque défaut corrigé a été re-rendu et revérifié dans cette passe initiale ; le tableau ci-dessous
  ne constitue pas une preuve image par image de la composition finale `4953b354…`.

## Frames vérifiées

| Frame | t (s) | Contenu | Verdict |
|---|---|---|---|
| 40 | 0,67 | `TU` / `ATTENDS`, point absent | conforme |
| 210 | 3,50 | `L'ÉNERGIE` sur clip A | conforme |
| 384 | 6,40 | `MAIS` / `LA VÉRITÉ` | conforme |
| 446 | 7,43 | `BRUTALE` à l'impact, secousse active (±10 px sur le bandeau) | conforme |
| 660 | 11,00 | `BRUTALE` fantôme 16 % + 3 lignes + point | conforme |
| 837 | 13,95 | `LE` / `MOTEUR` + anneau 1 + point en bas d'anneau | conforme |
| 942 | 15,70 | `C'EST` / `L'ÉCHAPPEMENT`, point réentrant à gauche | conforme |
| 1068 | 17,80 | hublot + `ELLE N'APPARAÎT` / `QU'UNE FOIS` / `LA MACHINE EST` | conforme |
| 1140 | 19,00 | `SI TU ATTENDS`, iris en fermeture | conforme |
| 1290 | 21,50 | `JAMAIS`, point arrêté en bas de l'anneau | conforme |
| 1410 | 23,50 | `L'ERREUR` + tracé jusqu'à la pointe | conforme |
| 1476 | 24,60 | sommet tenu, `D'UN COUP` au-dessus du point, sans collision | conforme (corrigé) |
| 1560 | 26,00 | effondrement fini, ligne plate + `RÉDUIS LES EFFORTS` / `À L'ABSURDE` | conforme |
| 1644 | 27,40 | fenêtre carrée B + `01 ÉCRIS` / `une seule phrase` | conforme (corrigé) |
| 1716 | 28,60 | fenêtre carrée C + `02 OUVRE` / `un dossier` | conforme (corrigé) |
| 1800 | 30,00 | `03 CHAUSSE` / `tes baskets`, centre vide assumé | conforme |
| 1890 | 31,50 | compteur `60`, point dans le contre-poinçon du zéro | conforme |
| 2016 | 33,60 | clip C plein cadre + `FAIS CE GESTE` / `MINUSCULE` | conforme |
| 2172 | 36,20 | accumulation des six lignes + trait sur `RÉUSSIR` | conforme (dense par choix) |
| 2274 | 37,90 | arrêt sur image incliné −1,2°, échelle 1,04, `L'INERTIE` fendu | voir point ouvert 1 |
| 2320 | 38,67 | `LE RESTE`, point en glissement | conforme |
| 2370 | 39,50 | `LE RESTE` / `SUIVRA.` + point | conforme |
| 2392 | 39,87 | point seul | conforme |

## Défauts trouvés et corrigés pendant la passe

1. **Fenêtre carrée S6 qui débordait.** `drawVideoCover` cadrait le clip portrait 1080 × 1920 pour
   remplir un carré 888 × 888 mais ne découpait pas au rectangle : hauteur dessinée 1578,7 px,
   bords mesurés à 175 et 1754 au lieu de 520 et 1408. Correction : `rect` + `clip` dans le helper.
   Preuve après correction : frame 1644, bandes noires franches de 96 px sur les côtés, fenêtre
   exactement à 520–1408.
2. **Forces d'impact absentes.** La partition promettait secousse 12 px / 0,12 s, échelle 1,04 et
   rotation −1,2° ; le code ne les dessinait pas. Ajout d'un décalage amorti aux instants 7,42 s et
   37,73 s, et d'une transformation échelle + rotation appliquée à l'image figée à partir de 37,73 s.
   Preuve : frame 446 (bandeau décalé à l'impact) et 2274 (bords de la pièce inclinés, cadrage
   resserré).
3. **`L'ERREUR` désaxé.** Le mot était posé à y=620, sous la pointe ; il chevauchait la zone de
   `D'UN COUP`. Position corrigée à y=500 (bas du mot à 500, ligne de montagne à 1400).
4. **`D'UN COUP` traversé par la pente.** L'étiquette était centrée sur la pointe. Elle est
   désormais ancrée au sommet décalé de (+8, −22) et alignée à droite : frame 1476, aucune
   collision avec `L'ERREUR`.
5. **Titre chaud.** `L'ERREUR` et `D'UN COUP` passaient en orange ; ils sont revenus à l'ivoire du
   système. L'orange reste réservé au point.

## Points ouverts (décision à prendre)

1. **Amplitude de la fissure de `L'INERTIE`.** La partition fixe 8 px. Mesure sur la frame 2274 :
   l'écart ajouté au milieu du mot vaut 7 px, alors que les espaces interlettres normaux valent
   11–12 px ; la fissure est donc indiscernable d'un espacement. Options : (a) garder 8 px par
   fidélité à la partition ; (b) passer à 32 px d'écart + 4 px de chute de la moitié droite, ce qui
   rend la fracture lisible à 1080 comme à 540 ; (c) supprimer la fente et laisser la frappe seule.
   Coût de (b)/(c) : édition de la composition + rendu des frames 2274 + aperçu à refaire.
   → Tranché le 01/11/2026 : option (a), l'amplitude reste 8 px, mais la coupe est déplacée dans
   l'espace R–T (voir « Fissure de L'INERTIE : décision »).
2. **Lisibilité du bandeau.** À 0,45 d'opacité, `60 SECONDES POUR COMMENCER` et `0x/07` disparaissent
   sur les murs clairs (frames 2016, 2172, 2274). Options : (a) laisser tel quel, le bandeau étant
   une ligne de service ; (b) monter à 0,65 ; (c) ajouter un voile haut de 120 px. Coût : un réglage
   global, visible sur toutes les scènes.

## Décisions assumées, non corrigées

- **Carte 03 sans image** : le vide au centre de `03 CHAUSSE` est l'absence du troisième geste, pas
  un manque de média.
- **Densité de 36,2 s** : les six lignes s'accumulent volontairement ; la phrase s'écrit sur l'image
  et le corps passe derrière le texte au moment où la phrase se termine.

## Limite de cette passe

Les frames prouvent la composition fixe, pas le mouvement. La passe « mouvement » se fait sur
l'aperçu 540 × 960 rendu à la suite de cette revue, avec relevés de frames aux articulations.

## État de la planche de conception (31/10/2026)

Les 84 frames de la planche sont présentées : 7 scènes × 12 frames distinctes, séquences 1–12,
sha256 distincts par scène. Planche en révision 85, `can_approve: true`, approbation en attente de
l'utilisateur (seul l'utilisateur peut approuver). Aucun aperçu ne peut être rendu avant cette
approbation, conformément au garde-fou de l'application.

Contacts de la planche : séquence 1 « L'attente » (frames 21→300), 2 « Le verdict » (356→690),
3 « Le moteur » (738→933), 4 « La machine » (942→1290), 5 « La montagne » (1341→1596),
6 « Les gestes » (1611→1924), 7 « Le geste et le point » (1980→2392).

## Planche approuvée et reprise du rendu (01/11/2026)

La planche en révision 85 est approuvée par l'utilisateur. Le garde-fou `require-approved` est
donc levé pour l'aperçu ; toute nouvelle frame modifiée redemande une approbation.

## Cause réelle du blocage de la surface de rendu (mesurée, pas supposée)

Le premier rendu d'aperçu a été tué à 1800 s sans aucune frame encodée, puis **tout** job Canvas,
y compris les frames de conception sans vidéo, échouait à 2 minutes. Trois hypothèses ont été
testées séparément :

1. **Décodeur système HS ?** Non. La même source `pexels-cottonbro-4769547.mp4` servie en HTTP
   ranges est décodée par un Chromium indépendant en 3,7 s (`loadedmetadata` 3,19 s, `seeked`
   3,68 s, `drawImage` OK). Media Foundation et le GPU sont sains.
2. **Pipeline applicatif cassé ?** Non. Une page sans `<video>` dans la surface Outils web
   fonctionne en ~3 s (canvas, `toBlob`, POST).
3. **Page marquée cachée ?** Oui, et c'est la cause. La page de rendu déclarait
   `visibilityState = hidden`, `hasFocus = false`, et le serveur de test ne recevait
   **aucune requête** pour le fichier vidéo : Chromium diffère le chargement des médias d'une page
   cachée et bride la boucle d'images. La fenêtre du logiciel était réduite ; `presentation_phase`
   valait `hidden`, `viewport_visible` `false`, avec `presentation_evidence =
   native_window_state_only`.

Après restauration de la fenêtre (`ShowWindow SW_RESTORE` + premier plan), la même page déclare
`visibility = visible`, la vidéo se charge (`readyState = 4`, 1440 × 2732) et la frame de
conception 210 se rend en **11 s** au lieu de dépasser 120 s.

**Règle d'exploitation :** la surface Outils web n'est utilisable pour le rendu que si la fenêtre
du logiciel n'est pas réduite. Un crash d'un script de diagnostic laisse en outre un `iframe`
orphelin dans la page (`track-content-canvas-<uuid>`) ; `clear-canvas-orphans.mjs` l'a retiré et
le rendu a redémarré. Ce point est propre à l'exploitation de l'outil, pas à la composition.

## Coût réel du rendu image par image, et mémoïsation

Mesure du 31/10 : les sources B-roll sont en 1440 × 2732, 25 i/s, avec une image clé toutes les
~2,8 s. Un seek à 60 i/s décode donc ~35 images pleine taille, soit 7,5–9 s par frame rendue :
2394 frames ≈ 3 h minimum, au-dessus des 1800 s du registre et des 30 minutes de l'outil.

La composition mémoïse désormais le seek : `showSourceFrame()` ne repositionne la source que
quand l'image 25 i/s réellement affichée change (~358 seeks au lieu de ~858). **Preuve de non-
régression** sur les frames approuvées, rendues avec la composition après édition
(`c635d48a`) et comparées à l'empreinte approuvée :

| Frame | Scene | Empreinte approuvée | Empreinte rendue | Verdict |
|---|---|---|---|---|
| 210 | 1 | `8f8f53a0…` | `8f8f53a0…` | identique |
| 960 | 4 | `c26fa711…` | `c26fa711…` | identique |
| 1068 | 4 | `6867fbe6…` | `6867fbe6…` | identique |
| 1644 | 6 | `ebc2b575…` | `ebc2b575…` | identique |
| 1924 | 6 | `a5af35b4…` | `a5af35b4…` | identique |
| 2274 | 7 | `a3e8b2cb…` | `a3e8b2cb…` | identique |
| 2392 | 7 | `2fe8fe4e…` | `2fe8fe4e…` | identique |
| 1290 | 4 | `c00c94be…` | `f26c2658…` | 2 pixels de grain, invisible |

La frame 1290 tombe à `t = 21,5 s`, où **aucun clip n'est dessiné** : le chemin de seek mémoïsé
n'y intervient pas. `magick compare` donne 0 pixel au-delà d'une tolérance de 2 %, et l'écart
amplifié ne montre que quelques grains isolés. La composition mémoïsée reproduit donc à l'identique
tout ce qui est visible sur la planche approuvée.

## Chemin d'aperçu retenu : proxys + mémoïsation

Trois proxys de rendu uniquement aperçu, dans `production/revision-v6/proxies-preview/` :
720 × 1366 (même ratio 0,527 que les originaux), 25 i/s conservés, H.264 `libopenh264` à
1600 kb/s, GOP 5 vérifié à la frame près (285/57, 965/193, 847/170 images clés), sans piste
audio. 20,6 Mio au total contre 53,5 Mio. Le manifeste `render-manifest-v6-preview.json` ne
change que les `path` des assets ; `mesure-rendu-4s-preview.json` sert au débit mesuré. Le rendu
final garde `render-manifest-v6.json` et les originaux 1440 × 2732.

---

# Troisième passe : rendu d'aperçu et application des trois passes

Composition mesurée ici : SHA-256 `2c7f245b1bfa0db35a0e451447be2f7c77e8fd2c389f17c69dcb275c0cefa2a9`.
Un correctif trouvé après coup (bandeau de l'entête persistant) a porté la composition à
`8381d26aeb35a9ee7e6153a801c29c68a52c552e2fad21e38e7295858b24e50d` ; il est mesuré à la fin de cette
passe, dans « Bandeau de l'entête ». Un second correctif (déplacement du point de coupe de la fissure
de `L'INERTIE`, documenté dans « Fissure de L'INERTIE : décision ») a porté la composition finale à
`4953b354bc601977f9a4c36ff4989be642e2d7e6e0418e8f253a6bee8cdfa564`.
Aperçu de référence : `production/canvas-webcodecs/renders/db81ed35-d3d6-4474-9a53-af8b14f11e51-preview.mp4`
(540 × 960, 60 i/s, 39,9 s, 9 705 839 octets, SHA-256 `982609be…`). Version avant corrections :
`ebfd75e6-fa51-4204-998c-af52d0b7f021-preview.mp4`.

## Ce qui bloquait vraiment les rendus : la surface de rendu, pas les médias

Le premier aperçu a tourné 22 minutes sans encoder une seule image. La cause n'est ni les proxys ni
la mémoïsation : la page de rendu déclarait `visibilityState = hidden`, et Chromium diffère le
chargement des médias d'une page cachée, donc `loadAsset` n'aboutit jamais. **Ramener la fenêtre, la
passer au premier plan, voire la mettre `HWND_TOPMOST` ne change rien** : ce qui rend la page visible
est la présentation de la surface Outils web **avec le projet dans l'URL** (`/tools?projectId=…`).
Seul un `select_project` émis alors que la destination est déjà `tools` rétablit cette URL.

Recette validée dans `work/p14-motion/force-tools-context.mjs` : `select_project` → `navigate tools`
→ `select_project` → `refresh`, arrêt dès que `visibilite === 'visible'` **et** que l'URL porte
`projectId`.

| État de la surface | Coût mesuré par image | Débit |
|---|---|---|
| page cachée (fenêtre réduite, ou surface sans `projectId`) | ~5,5 s | 0 image en 22 min |
| surface présentée avec `projectId` | 0,0198 s | 2394 images en 47,5 s |

Deux crashs natifs ont été observés pendant les longs rendus (`work/p14-motion/app-relaunch.log`) :
panic egui `Negative height makes no sense, but got: -2` (egui-0.33.3/src/ui.rs:968) et
`[cef-profile-identity] … result=already_exited`. Depuis, l'instance du 01/11 (pid 9892) a tenu trois
rendus complets. Un second exemplaire lancé en parallèle ne démarre pas : il reste sur
`[cef-profile-lock] result=timeout elapsed_ms=30000`, l'instance qui détient le verrou unique du
profil CEF est la seule exploitable. **Cette dépendance est une fragilité d'exploitation du logiciel,
pas une contrainte créative** ; elle mérite une correction côté application.

## Le portique MP4 refusait la cadence 60 i/s

Le mux d'un flux brut 60 i/s arrondit la durée par image dans une `timescale` de 400 kHz, ce qui donne
`avg_frame_rate 957600000/15960319 = 59,9988` : hors de la tolérance ±0,001 du portique, le rendu était
jeté alors que les 2394 images étaient bonnes. Corrigé dans l'outil partagé
`tools/canvas-webcodecs-render.mjs` avec `-video_track_timescale <fps>` au moment du mux. Vérifié hors
ligne sur le flux brut récupéré avant de relancer : `avg 60/1`, durée exacte `39,900000`,
`nb_read_frames 2394`, BT.709 conservé.

## Passe de contraste

Neuf bandes de titre mesurées sur les deux aperçus (percentile 50 du fond, percentile 98 du texte,
rapport WCAG) :

| Bande | avant | après | verdict |
|---|---|---|---|
| `energie` t=3,0 | 186 / 235 → **1,63** | 100 / 235 → **4,96** | INSUFFISANT → OK |
| `declic` t=4,5 | 153 / 234 → **2,37** | 104 / 234 → **4,63** | INSUFFISANT → OK |
| `brutale` t=9,0 | 16 / 163 → 7,54 | 16 / 164 → 7,63 | inchangé (noir) |
| `c1s` t=27,5 | 16 / 156 → 6,93 | 17 / 155 → 6,79 | inchangé (noir) |
| `fais` t=34,0 | 156 / 234 → **2,28** | 84 / 235 → **6,35** | INSUFFISANT → OK |
| `minuscule` t=34,0 | 143 / 233 → **2,66** | 78 / 233 → **6,85** | INSUFFISANT → OK |
| `maintenant` t=35,5 | 152 / 234 → **2,40** | 88 / 234 → **5,91** | INSUFFISANT → OK |
| `toutdesuite` t=36,5 | 71 / 178 → 4,38 | 46 / 135 → 3,78 | voir note |
| `inertie` t=38,0 | 131 / 234 → **3,15** | 89 / 233 → **5,77** | LIMITE → OK |

Note sur `toutdesuite` : la mesure est faite sur l'aperçu 540 × 960, où les traits d'une ligne
graisse 200 à 56 px n'occupent que 2–3 pixels et n'atteignent jamais le ivoire plein. Sur la frame de
conception à 1080 × 1920 (définition réelle du livrable), la même bande donne fond p50 = 45, texte
p98 = 226, soit **10,63:1**. Ce n'est pas un défaut de composition mais un artefact de la
sous-définition d'aperçu.

**Correction appliquée** : bandeau dégradé sous les titres posés sur du B-roll plein cadre
(`drawTypeScrim`, appelé par `drawStates` seulement quand `brollSousTexte` est vrai, c'est-à-dire S1
1,25–5,64 s et S7 32,68–38,64 s). Une frise par **grappe** de mots et non une bande unique : les six
lignes de S7 couvrent 480→1660, un bandeau global aurait éteint tout le plan. Le voile est un
dégradé vertical `rgba(8,8,10,0,5)` évasé de 45 % hors de la bande, qui suit l'alpha d'apparition du
texte. Aucun scrim, aucun dégradé, aucune ombre portée n'existaient dans la composition avant ce
correctif — `drawGraded` n'appliquait qu'un voile plat de 12 %, d'où le mur clair à 186/255.

## Passe de mouvement

`freezedetect=n=0.001:d=0.4` ne trouve **aucun** figeage ≥ 0,4 s dans les deux versions. La mesure
reproductible est donc la courbe d'énergie par seconde (`fps=15`, `tbland difference`, `signalstats`,
moyenne des `YAVG`) :

| Seconde | avant | après | origine |
|---|---|---|---|
| 2–4 (S1) | 1,48 · 1,35 · 1,74 | **2,28 · 2,63 · 3,06** | poussée lente sur le clip A |
| 23 (S5) | 0,26 | 0,31 | tracé de la montagne étalé |
| 33 (S7) | 1,20 | **1,91** | poussée sur le clip C |
| 37 (S7) | 1,95 | **3,07** | poussée + rotation continues sur l'arrêt |
| secondes < 0,35 | 5 | 5 | 10 s, 11 s, 20 s, 23 s, 31 s |

Huit secondes restent sous 0,5 dans les deux versions : ce sont des états de texte sur noir portés par
la voix (8–11 s, 16 s, 20 s, 27 s, 31 s). Leur compte ne bouge pas, leur profondeur oui. Le film est un
manifeste narré, pas une vitrine d'effets : la correction visait les secondes **mortes sous image
réelle**, qui sont toutes reparties à la hausse.

**Corrections appliquées** : (1) poussée continue de 1,00 → 1,07 sur les deux plans plein cadre
(S1 1,25–5,64 s, S7 32,68–38,64 s), qui remplace l'échelle fixe 1,04 de la fin de S7 et absorbe au
passage le décrochement de 12 px du choc de 37,73 s ; (2) le tracé de la montagne, qui s'achevait en
1,42 s avec `easeOutQuad` puis restait immobile, court désormais **à vitesse constante de 22,31 à
24,60 s**, soit 2,29 s de trajet du stylet jusqu'au sommet, avant la respiration de 0,34 s puis
l'aplanissement à 24,94 s.

## Passe de lecture

- Plancher typographique relevé à 48 px, la taille des micro-lignes déjà en place : `SECONDES`
  24 → 48 px, `TU NE COMMENCERAS` 32 → 48 px, `D'UN COUP` 32 → 48 px. À 24 px sur 1920, la ligne
  valait 1,25 % de la hauteur d'image : illisible sur téléphone. La hiérarchie est conservée
  (`SECONDES` reste à ~11 % du `60` de 420 px), vérifié sur la frame 1890.
- `D'UN COUP` remonté de y 600 → y 566 : agrandie, la ligne touchait le point orange qui arrive au
  sommet de la montagne en (820, 620). Vérifié sur la frame 1476.
- L'état `LE BON / MOMENT` (2,37–3,13 s, 0,76 s pour deux mots à 220 px) est **laissé tel quel** : ses
  bornes viennent des onsets de la voix, l'allonger décalerait tout le lip-sync. Le risque assumé est
  une lecture juste ; le mot est court et le contraste de la bande est passé à 4,96.

## Bandeau de l'entête

Les trois passes avaient oublié un élément : la micro-ligne permanente « 60 SECONDES POUR COMMENCER »
et l'index « 0n/07 », dessinés à 24 px graisse 50 sous `globalAlpha = 0,45` (`drawChrome`). Mesurée sur
la bande y 100→140, x 60→1020 des frames de conception à 1080 × 1920, cette ligne changeait de présence
selon le plan :

| Plan | rapport |
|---|---|
| S1 t=3,0 sans bandeau | **1,51** |
| S7 t=34,0 sans bandeau | **1,84** |
| S2 t=9,0 sur noir (frame 540) | 4,13 |

Un même élément ne peut pas valoir 1,5:1 sur un plan et 4:1 sur un autre. Le ivoire à 45 % est un
choix de design assumé ; ce qui manquait, c'est l'appui sous B-roll plein cadre. `drawChrome` appelle
donc le même `drawTypeScrim` que les titres, sur la bande y 100→134, avec un multiplicateur d'alpha de
**1,35** :

| Plan | après 1,0 | après 1,35 |
|---|---|---|
| S1 t=3,0 (frame 180) | 2,77 | **3,43** |
| S1 t=4,5 (frame 270) | — | **3,37** |
| S7 t=34,0 (frame 2040) | 2,68 | **3,37** |
| S7 t=35,5 (frame 2130) | — | **3,33** |

Le seuil visé est 3:1, celui des grands caractères au sens de WCAG : 24 px graisse 50 dans une image de
1920 de haut y correspond. L'écart 1,5 → 4,1 se resserre en 3,3 → 4,1 : l'entête a désormais la même
présence sur tous les plans. La mesure a d'abord été faite sur l'aperçu 540 × 960 (2,58 et 2,50) ; elle a
été refaite à la définition réelle avant décision, parce que la sous-définition d'aperçu écrase les traits
fins - c'est exactement le piège qui avait fait tomber `toutdesuite` à 3,78 pour 10,63 en vrai.
Rendu visuel (frame 180 recadrée, `work/p14-motion/revue/chrome-avant-apres.png`) : le bandeau se lit
comme un vignettage haut, sans arête, et l'entête reste discret - il accompagne le plan, il ne le
commande pas.

## Reprise de la planche (01/11/2026)

Les 84 frames de la planche approuvée (révision 85) ont été ré-exportées une par une depuis la
composition finale `8381d26a…`, puis comparées image à image à leur version approuvée
(`work/p14-motion/mesurer-diff-84.mjs`, `magick compare -metric AE` + emprise de la différence) :

| Scène | frames changées | nature du changement |
|---|---|---|
| S1 L'attente | 10/12 | poussée du clip A, bandeau sous les mots, appui sous l'entête |
| S2 Le verdict | 0/12 | 2 frames à 2 et 7 pixels près : bruit de rastérisation |
| S3 Le moteur | 0/12 | 5 frames à moins de 10 pixels près : même bruit |
| S4 La machine | 3/12 | TU NE COMMENCERAS 32 → 48 px |
| S5 La montagne | 8/12 | tracé à vitesse constante jusqu'à 24,60 s, D'UN COUP 48 px à y 566 |
| S6 Les gestes | 2/12 | SECONDES 24 → 48 px |
| S7 Le geste et le point | 10/12 | poussée du clip C, bandeaux, rotation tenue jusqu'à la coupe |

**33 frames sur 84** diffèrent visuellement ; 7 de plus ne diffèrent que par le hash (2 à 7 pixels sur
2 073 600, soit 0,0003 %) et ont été rattachées à leur image déjà en planche pour ne pas créer de
fausse révision. Le manifeste `studio-review-v6.json` (format `track-content-studio-review-v2`) a été
publié : la planche est passée de la révision **85 à 118**, soit exactement 33 nouvelles révisions de
frames, les 51 autres reconnues déjà à jour et ignorées.

État du portique après publication : `revision 118`, `approved_revision null`,
`approval_current false`, `can_approve true`. **Aucun rendu final ne sera lancé avant la validation de
la planche par l'utilisateur dans le Studio** ; une reprise de la fissure a depuis porté la planche à
la révision 119, voir « Fissure de L'INERTIE : décision ».

Aperçu 540 × 960 de contrôle de cette même composition :
`production/canvas-webcodecs/renders/74c55682-ae10-41e6-84e9-8f9fd219c314-preview.mp4`
(39,9 s, 60 i/s, 2 394 frames, 9 706 794 octets, encodé en 58 s). Planche avant/après de six frames
témoin : `work/p14-motion/revue/planche-v6-avant-apres.jpg`.

## Fissure de L'INERTIE : décision (01/11/2026)

L'amplitude de 8 px est conservée ; c'est **l'emplacement de la coupe** qui était faux. La fissure
s'ouvrait au milieu exact de la largeur du mot, ce qui tombe dans le corps du N : le témoin
(`work/p14-motion/revue/fissure-ab.png`, frame 2274 rendue avec `crack = 0` contre la fissure à
0,9) montre un fragment de 16 px resté accroché à l'intérieur du N. Mesure à l'appui : les espaces
naturels entre jambes du N valent ≈ 13 px, la coupe laissée par le clip en valait ≈ 17 —
indiscernables, donc lue comme un artefact de rastérisation et non comme une rupture voulue.

Correction : le point de coupe passe de 0,50 à **0,70 de la largeur de la ligne**, dans l'espace
naturel entre le R et le T (≈ x 686–738). La fissure élargit un interlettre qui existe déjà au lieu
d'en inventer un à l'intérieur d'un glyphe ; les deux moitiés s'écartent de 4 px chacune à pleine
amplitude. Vérification après re-export de la frame 2274
(`work/p14-motion/revue/fissure-ab2.png`, planche validée à gauche, nouvel export à droite) : le N
est entier, l'écart R–T élargi se lit comme « L'INER | TIE », rupture intentionnelle.

La frame S7:10 (2274) a été re-présentée avec son nouveau SHA et son plan de mouvement mis à jour :
la planche est passée de la révision **118 à 119**, soit exactement 1 nouvelle révision de frame,
les 83 autres reconnues déjà à jour. État du portique : `revision 119`, `approved_revision null`,
`approval_current false`, `can_approve true`.

## Rendu final (01/11/2026)

La planche 119 a été approuvée par l'utilisateur dans le Studio (`approved_revision 119`,
`approval_current true`). Le rendu final est parti dans la foulée via
`video.canvas-webcodecs-manifest-render`, qualité `final`, depuis `render-manifest-v6.json`
(composition `4953b354…`) : surface Outils visible du début à la fin, aucun passage en débit dégradé.
Durée mesurée : **3 min 06 s** pour 2 394 frames, contre 58 s à l'aperçu 540 × 960.

Livrable : `production/canvas-webcodecs/renders/ccf761f4-8107-4f21-a4d0-10844dcfaebe-final.mp4`
(copie artefact Desktop : `~/.track-content/TrackContent/Desktop/artifacts/canvas-webcodecs/
6f77703891fc7a8178393a5d/ccf761f4-8107-4f21-a4d0-10844dcfaebe-final.mp4`), 64 673 698 octets
(61,7 Mio), ~12,97 Mbit/s, SHA-256 `44a8da0c714144c792a67bee97e88d229b7d770fd504202c0d3dd123a515405d`
recomputé sur la copie projet et identique au rapport du run.

Contrôles indépendants passés au fichier livré (`ffprobe`) : H.264 1080 × 1920, `60/1` i/s,
39,900000 s, 2 394 frames vidéo, flux audio AAC de même durée. Contrôle de fond de la correction
approuvée : frame 2274 extraite du MP4 et comparée à la frame de planche validée — 13 507 pixels
d'écart à fuzz 6 % (0,65 % de l'image), du bruit de compression H.264, pas une différence de
composition ; l'A/B visuel `work/p14-motion/revue/fissure-final.png` montre la même rupture R–T
dans le film final que dans la frame approuvée.

Ce que ces contrôles ne couvrent pas : la lecture humaine du film entier dans le Lecteur vidéo du
Studio (volume, ressenti des frappes et de la fissure en mouvement) reste à faire par l'utilisateur ;
les contrôles automatiques prouvent la conformité technique et la fidélité à la planche approuvée,
pas le jugement esthétique.

### Dépôt et présentation dans le lecteur (dernière étape de la remise)

Le master a été déposé dans la bibliothèque du Studio par un manifeste de revue v2 à vidéos seules
(`studio-video-final.json`, vue `video`, publié via `video.studio-review-publish`) : rendu
« 60 secondes pour commencer v6 final », `render_id 9ce2ffb5-f42b-4cd9-a18b-da6bd75f74c2`,
version 1 `6ce618aa-1037-4514-bb06-14f90c387439`, SHA-256 vérifié au dépôt et identique au master.
La planche 119 n'a pas été touchée par ce dépôt (`boardRevision 119`, `approvalCurrent true` dans le
reçu). Le reçu de dépôt indique toutefois `reveal: deferred` et ne prouve pas la sélection courante.
La revue consigne un contrôle ultérieur via `agent-control.mjs studio <pid> video` : selon ce relevé,
le Studio était alors sur la vue Lecteur vidéo avec le rendu et sa version 1 sélectionnés
(`main_view video`, `render_id` et `version_id` renseignés). Aucun reçu distinct de cette relecture
n'est présent; la vidéo doit encore être lue par l'utilisateur.

## Ce qui reste ouvert

- **Rien ne bloque la production** : le film final 1080 × 1920 est rendu, conforme à la planche 119
  approuvée, et déposé dans le projet. La lecture humaine dans le Lecteur vidéo reste à l'utilisateur.
- **Fragilité de la surface de rendu** : le moteur Canvas n'encode que si la surface Outils du Studio
  est présentée avec `?projectId=…`. Un redémarrage de l'application ou une navigation ailleurs remet
  `document.visibilityState` à `hidden` et fait tomber le débit de 0,02 à 5,5 s par frame. Ce n'est pas
  corrigé côté application, seulement contourné par `work/p14-motion/force-tools-context.mjs`.
