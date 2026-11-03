# Plan de production — dossier `00000014`

> Canevas adaptable créé par script. Ce plan ne fixe ni format, ni durée, ni style, ni nombre de scènes, ni technique. Après lecture du brief et classification, conserver seulement les étapes nécessaires à ce projet; ne marquer une étape terminée qu’après vérification observable.

## Objectif

- Projet : 60 secondes pour commencer
- Brief connu : Attendre moins : briser l'inertie avec un premier geste de 60 secondes
- Cible confirmée pour v6 : vidéo verticale 1080 × 1920, 39,9 s à 60 i/s. Le master est rendu, contrôlé techniquement et déposé dans la bibliothèque vidéo du projet Studio; le reçu est `in_review` et indique `reveal: deferred`. La revue v6 rapporte une vérification ultérieure de la sélection, sans reçu associé; la lecture humaine complète reste à faire.
- Public / destination : À préciser / À préciser
- Format : Vidéo verticale 9:16
- Prompt pack : [Prompts.md](./Prompts.md)

## Classification et profil de production

- Statut : proposition (le type éditorial Studio reste « À préciser » tant qu'il n'est pas confirmé dans le champ canonique).
- Type éditorial principal (proposition) : vidéo courte de développement personnel / passage à l'action, narration voix off.
- Approche de production (source transférée, non validée) : composition de 7 scènes prévue pour Canvas 2D/WebCodecs, avec B-roll Pexels et typographie animée; aucune génération d'images IA. Le moteur cible officiel est PixiJS 8/WebGL 2/WebCodecs; cette source v5 n'est pas encore portée vers lui.
- Forme narrative (confirmée) : voix off sur 7 scènes; chaque scène combine fond filmé et overlays motion design (titre, caption, icônes animées).
- Approche visuelle/montage (décrite par le code, non revue visuellement) : 3 layouts — film (B-roll plein cadre + dégradé), ink (fond sombre + schémas), paper (fond papier + boîtes); transitions par balayage diagonal orange; grain film.
- Faits justificatifs : `production/revision-v5/composition-v5.mjs` (7 scènes, 2394 images prévues); `production/revision-v5/render-manifest-v5.json` (cible 39,9 s à 60 i/s, 3 assets Pexels); `production/revision-v5/audio/narration.wav` (39,893 s, stéréo 48 kHz); `production/revision-v5/studio-review.json` (84 frames prévues; aucune PNG présente). Le commentaire du code cite des timecodes Whisper, mais le relevé/transcript correspondant n'est pas dans le dossier; l'alignement n'est donc pas vérifié.
- Ressources présentes : narration WAV; 3 MP4 Pexels; manifeste de rendu; manifeste de revue et relevé de provenance dans [media-provenance.md](./production/revision-v5/media-provenance.md).
- B-roll : le code étale chaque clip entier sur son segment. Les vitesses résultantes mesurées sont environ 0,94×, 1,87× et 4,69×; l'intention de ces retimings n'est pas consignée et reste à revoir sur un rendu.
- État initial de v5 : les 84 PNG de revue étaient absentes et un timeout CEF avait été rapporté pour leur export. La refonte v6 a fourni une planche de 84 frames et un master contrôlé; destination publique et diffusion restent non confirmées.
- Provenance : la note de transfert indique que v5 a été créé le 2026-10-31 dans le projet 9 (« Une minute pour commencer »), puis transféré ici à la demande de l'utilisateur. La restauration du contenu du projet 9 n'a pas été vérifiée dans cet audit.

## Étapes à retenir et adapter

- [x] 1. Lire le brief et `users.md`; relever les faits, les propositions et les inconnues. (users.md vierge à la création; faits issus des fichiers v5 transférés.)
- [ ] 2. Classer le contenu et choisir un profil adapté avant de préparer les médias ou le montage. (Classification « proposition » ci-dessus; type Studio à confirmer.)
- [x] 3. Définir les étapes réellement nécessaires : structure, recherche, écriture, prompts, médias, voix ou animation sont conditionnels. (Liste ci-dessus : calage mesuré consigné, recherche consignée avec son bloqueur, gates v6 actés.)
- [x] 4. Réaliser puis contrôler uniquement les ressources prévues par ce profil. (V6 : planche de 84 frames approuvée, master 1080 × 1920 et 2 394 frames contrôlé techniquement; lecture humaine complète encore requise.)
- [ ] 5. Monter et vérifier le livrable dans CapCut selon le format demandé.
- [ ] 6. Confirmer l'export et la destination seulement lorsqu'ils sont connus et demandés.
- [ ] 7. Vérifier l'espace HyperFrames Studio associé au `projectId` exact. (Non vérifié : Desktop était actif sur le projet 9 pendant cet audit; l'état actif n'a pas été changé.)

## Recherche créative — protocole, puis relevé

Portée : refonte **v6 complète** (décision ci-dessous). Le plancher du fichier 03 s’applique donc intégralement : au moins cinq références, trois familles différentes, deux références au moins examinées **en mouvement** avec timecode observé. Une liste de liens ne prouve ni recherche ni décision.

### Dispositif et limites

Le 2026-10-31, après le signal de l’utilisateur, le Navigateur intégré est passé en `controlled`. Ce basculement ferme le processus CEF et recrée chaque onglet depuis son URL (`native/track-content-desktop/src/sites/flow_browser.rs:1806-1812`) : le profil et la connexion Flow sont conservés, l’état in-page disparaît. Vérifié après relance : `controller_connected: true`, quatre onglets restaurés, cible Flow `0A635FCD8731661A54C35F31389FF8DB` intacte. La recherche a été menée dans la session « Recherche B-roll » (`5414d39d-440f-4b6f-a661-9483465e1ad3`), jamais dans la session Personnel, pour ne pas toucher à Flow.

Chaque référence a été lue dans le lecteur du navigateur intégré, puis échantillonnée : pause, `currentTime` fixé, attente de `seeked`, `Page.captureScreenshot` (`work/p14-motion/sample-ref.mjs`), PNG nommé `t<centisecondes>.png` dans `work/p14-motion/refs/<référence>/`. Les captures gardent l’habillage de la page ; l’observation porte sur la zone vidéo. **Limites** : un échantillon par timecode, durées lues dans le lecteur, aucune référence analysée image par image de bout en bout. Les lignes « observation » ne décrivent que ce qui est visible sur ces captures ou constaté entre deux captures pendant la lecture.

### R1 — The School of Life, « Keep Going » (famille A : essai animé narré)

- URL : https://www.youtube.com/watch?v=c1H92b_uLdU · durée lue 154,24 s · 16:9.
- Timecodes : 3,00 s pièce sombre à source unique, silhouette assise, écran presque noir ; 12,00 s gratte-ciel de papier sur ciel bleu pâle, sujet à gauche, plus de la moitié du cadre vide ; 24,00 s chambre LEGO en contre-jour, figurine debout sur un sol de briques ; 40,00 s très gros plan du visage sur aplat jaune pâle, décor disparu ; 62,00 s aplat orange, figurine couchée minuscule en bas au centre, ≈85 % de vide ; 90,00 s plan poitrine sur fond bleu sombre ; 145,00 s dernier arrêt sur image (planisphère, bandeau jaune URL) sous la fin d’écran YouTube, sans carte de fin animée propre.
- Observation : alternance de décors en volume et d’aplats monochromes ; l’échelle du personnage varie d’environ ×20 entre 40 s et 62 s ; les plans tiennent longtemps (12 à 45 s entre deux échantillons sans changement de scène).
- Interprétation : la variation d’échelle raconte le rapport au monde sans un mot ; l’aplat isole le sujet et laisse la voix porter le sens.
- Principe retenu : un plan = un état, un fond = une couleur ; raconter par l’échelle ; garder au moins la moitié du cadre vide pour que le regard écoute.
- Adaptation originale : scène 2, une seule variation d’échelle — le mot occupe d’abord tout le cadre, puis tombe à ≈12 % de la largeur et le vide devient le sujet ; le fond ne change qu’à cet instant.
- Piste écartée et raison : le stop-motion (coût de fabrication hors de portée d’une v6 Canvas 2D en une passe) ; on garde le principe, pas la matière.

### R2 — Thibault de Fournas, « From Paper to Screen » (famille B : typographie objet, papier)

- URL : https://vimeo.com/69375692, lecture via `player.vimeo.com/video/69375692` · durée lue 148 s · 16:9.
- Timecodes : 4,00 s papier crème presque vide, un mot en faible contraste qui émerge au centre-gauche ; 20,00 s deux colonnes — bloc dense de glyphes à gauche, « Typography is signs » en serif léger à droite, immense marge ; 45,00 s « THE STYLE YOU CAN WORK ON THE COMPOSITION » empilé à droite du centre, graisses lourdes et hairline alternées dans la même phrase ; 95,00 s « So Did COLOUR. » en capitales condensées extrudées, ombres portées réelles sur papier gris, trois micro-credits en petites capitales espacées en pied.
- Observation : hiérarchie par graisse et échelle seulement, sans couleur ; texte avec ombre et épaisseur ; micro-credits à ≈1 % de la largeur de l’image ; grain et vignettage du papier visibles.
- Interprétation : le poids typographique suffit à ordonner ; le texte-objet donne une crédibilité matérielle que le texte à plat n’a pas.
- Principe retenu : hiérarchie par graisse + échelle ; micro-typographie de service (crédits, unités, libellés) ; ouverture quasi vide.
- Adaptation originale : chaque carte de la scène 6 porte un mot en graisse lourde et son complément en hairline ; l’accent orange reste réservé à l’action, la hiérarchie interne se fait par graisse ; les micro-credits deviennent les libellés de dossier (« 01 · la phrase »).
- Piste écartée et raison : l’extrusion 3D à ombres portées, coûteuse et fragile en Canvas 2D ; on garde le poids et une ombre discrète, pas le volume.

### R3 — « Emotions – A kinetic typography » (famille C : typographie cinétique)

- URL : https://www.youtube.com/watch?v=Kt8vGm8_ekQ · durée lue 44,34 s · 16:9.
- Timecodes : 16,00 s champ violet uni, « CONFUSED » blanc centré, point blanc en haut à gauche ; 24,00 s même champ, « PRIDE » jaune italique incliné vers le haut, le point a bougé ; 33,00 s champ rouge, cercle noir flou au centre, lettres blanches happées et floues (« AI ne », « …RY »), thermomètre blanc au-dessus.
- Observation : un champ saturé différent par mot ; un point est le seul élément continu ; les lettres subissent des forces visibles (inclinaison, aspiration, flou) ; un pictogramme intervient comme second niveau.
- Interprétation : le champ porte l’émotion, le mot porte l’action ; le point continu prouve la continuité malgré les changements de couleur.
- Principe retenu : un objet continu traverse les changements de champ ; les lettres subissent une force visible, pas un simple fade ; un champ peut basculer d’un coup si un survivant assure la continuité.
- Adaptation originale : le point de la scène 1 devient le point du « i » de « l’inertie », puis le point du compteur de la scène 7 — même objet, trois fonctions ; seul l’accent orange est constant, les fonds peuvent basculer.
- Piste écartée et raison : le flou d’aspiration, coûteux hors WebGL et peu lisible aux petites tailles de rendu ; on garde la déformation par cisaillement et échelle.

### R4 — Kurzgesagt, « Optimistic Nihilism » (famille D : animation explicative géométrique)

- URL : https://www.youtube.com/watch?v=MBRqu0YOH14 · durée lue 445,72 s · 16:9.
- Timecodes : 18,00 s paysage plat (ciel orange, montagnes triangulaires, chameau magenta, roue de moulin, palmiers bleus), formes sans contour, plans superposés ; 70,00 s fond bleu nuit, galaxie spirale violette en traits épais, étoiles et points sur les bras, petite planète cyan à gauche, soleil dentelé turquoise au centre ; 150,00 s jardin sous-marin nocturne magenta/cyan/bleu en plans étagés, petit crabe au centre bas.
- Observation : primitives géométriques pures, sans contour ; une palette saturée par plan ; profondeur par saturation et taille, pas par perspective ; un très petit élément (planète, crabe) donne l’échelle ; mouvement orbital continu dans le plan galactique.
- Interprétation : la saturation décroissante fait la profondeur ; le petit élément rend le grand lisible ; le mouvement continu évite les temps morts sans changer de plan.
- Principe retenu : composer par plans de saturation ; un accent minuscule pour l’échelle ; un mouvement orbital continu comme fond de sujet ; jamais plus d’une couleur d’accent par plan.
- Adaptation originale : dans les scènes 3 à 5, le fond est un système de plans de saturation autour d’un seul objet accent orange ; le point continue sa course orbitale sous les mots sans jamais les traverser.
- Piste écartée et raison : le dessin de personnages et de décors illustrés (hors sujet pour un film de 39,9 s sans illustration) ; on garde la logique de plans et d’échelle.

### R5 — Josef Müller-Brockmann, « Der Film », 1960 — MoMA (famille E : affiche graphique)

- URL : https://www.moma.org/collection/works/4882 · œuvre fixe (affiche 90,1 × 127,6 cm), consultée comme image sur la page du musée (`work/p14-motion/refs/moma.png`).
- Observation : fond noir ; en haut à gauche et en bas à gauche, deux blocs de petites capitales orange (lieu, dates, horaires) ; « der Film » en bas, immense, en bas de casse, blanc cassé, coupé par le bord droit.
- Interprétation : un seul mot-image suffit à porter tout le cadre ; le type fonctionnel minuscule crée le contraste d’échelle ; le noir n’est pas un fond mais la matière.
- Principe retenu : contraste maximal entre type fonctionnel minuscule et mot-image ; noir comme matière ; accepter la coupe du mot par le bord.
- Adaptation originale : écran d’ouverture v6 — noir plein, micro-ligne orange en haut (« 60 secondes pour commencer »), un seul mot-image blanc cassé en bas, coupé par le bord droit au premier frame ; le mot se relève pour révéler la scène 1.
- Piste écartée et raison : l’orange comme couleur dominante (l’accent orange doit rester rare pour garder son sens) ; il reste micro-type et accent, jamais champ.

### Candidats écartés ou inaccessibles

| Candidat | Statut | Raison |
|---|---|---|
| Chaîne The School of Life (autre pièce) | non ouvert | famille déjà couverte par R1 ; une seconde pièce n’aurait pas changé la décision |
| Chaîne « Title Sequences » (Vimeo) | non observé | non nécessaire : R3 fournit déjà une grammaire de raccord typographique |
| Tag « typography » (Vimeo) | non observé | remplacé par une recherche YouTube après l’échec des embeds Vimeo |
| Vidéos Vimeo 1239665564, 1237768444, 1240256332 | inaccessibles | `player.vimeo.com` s’ouvre sans lecteur (corps vide) : l’intégration refuse la lecture dans ce navigateur, aucune observation possible |
| SVGator — 50 exemples | non ouvert | page de liste éditoriale : sans lecture d’extrait, elle ne prouve pas le mouvement |
| Verity Ink — explainer animations | non ouvert | page commerciale d’agence, pas de film complet |
| Pinterest — planche « explainer animation » | non ouvert | images fixes : ne peut rien apporter sur la durée |

### Ce que ce relevé ne prouve pas

- Ce n’est pas le meilleur corpus possible : c’est un échantillon choisi pour couvrir cinq familles et au moins quatre films en mouvement.
- Les durées et timecodes sont ceux du lecteur, pas une mesure image par image.
- Aucune référence n’a été regardée en continu du début à la fin ; la continuité décrite est une inférence entre échantillons, pas un visionnage exhaustif.

## Direction v6 — trois pistes, décision

Trois pistes ont été comparées après le relevé ; la fiche complète est dans [production/revision-v6/direction-v6.md](./production/revision-v6/direction-v6.md) et la partition dans [production/revision-v6/partition-v6.md](./production/revision-v6/partition-v6.md).

| Piste | Description | Coût | Risque | Verdict |
|---|---|---|---|---|
| 1. Le point | Noir, mot-image, un seul point orange continu ; la vidéo comme preuve à quatre moments | Faible : typographie, anneaux, une ligne, un point | Film de typographie détaché du corps | **Choisie** |
| 2. Le carnet | La B-roll est la matière principale, annotations papier, montage documentaire | Moyen | Les trois clips montrent surtout une femme assise ; le passage à l’action serait raconté par des cartons | Écartée |
| 3. La machine | Diagramme géométrique continu, vidéo projetée dans un hublot | Élevé | Le diagramme devient le sujet et l’humain disparaît | Écartée comme système, gardée comme motif en S3–S4 |

**Décision : « Le point ».** Le film relie le basculement unique de la narration (attente → vérité → geste) à un objet continu ; les mots sont l’image, ce qui supprime l’empilement d’overlays qui perdait la v5 ; les trois clips peuvent prouver exactement trois moments (attente, main qui écrit, femme qui marche) et rien de plus. Le système est : noir `#0B0B0C`, ivoire `#F2EEE4`, orange `#E4572E` réservé au point ; Inter 200/500/800 (OFL 1.1) ; coupes franches ; aucune musique ni effet.

**État au 2026-11-01** : la planche v6 révision 119 a été approuvée dans le Studio; le master `production/canvas-webcodecs/renders/ccf761f4-8107-4f21-a4d0-10844dcfaebe-final.mp4` a passé les contrôles techniques et a été déposé dans la bibliothèque vidéo du Studio. Le reçu indique `in_review` et `reveal: deferred`; la revue v6 rapporte une vérification ultérieure de la sélection, sans reçu associé. La lecture humaine complète reste ouverte. Les trois fichiers WOFF2 Inter autonomes restent dans `work/p14-motion/fonts/` (source Fontsource 5.2.8); ils ne sont pas copiés séparément dans le projet. **Clarification au 2026-11-02** : leurs octets sont incorporés en base64 dans `production/revision-v6/composition-v6.mjs`; tailles, empreintes SHA-256 et licence sont consignées dans [font-provenance.md](./production/revision-v6/font-provenance.md), avec une copie de la licence OFL. Le gate d’approbation explicite avant tout commit contenant ce payload reste ouvert. Le type éditorial Studio, la destination et la diffusion restent à confirmer.

## Calage mesuré sur l’audio réel — consigné le 2026-10-31

`production/revision-v5/narration-prosody-v1.json` (`ffmpeg silencedetect noise=-38dB d=0.22` sur `narration.wav`, 21 respirations ≥0,22 s). Les timecodes whisper de `narration-word-timings.json` sont contigus par construction et biaisés de −0,21 à −0,32 s aux frontières : ils donnent les onsets des mots, pas les pauses.

- Les six frontières de scène tombent toutes dans une respiration : la structure est bonne.
- Deux raccords n’ont aucune marge audio : cut 5,64 s → voix reprend à 5,646 s (6 ms) ; cut 32,68 s → 32,688 s (8 ms). Les quatre autres laissent 0,16 à 0,32 s.
- Respiration par scène : S1 3, S2 1, S3 1, S4 2, S5 1, S6 3, S7 4. S2, S3 et S5 ne peuvent pas encaisser plusieurs révélations ; le plan v5 de S2 en empile six entre 0,23 et 2,20 s.
- S6 porte trois respirations nettes (27,81–28,24 ; 28,98–29,57 ; 30,53–31,00) et exactly trois gestes parlés (« écrit une seule phrase », « ouvre un dossier », « chausse tes baskets ») avant « 60 secondes d’action » : la structure geste/carte est soutenue par l’audio.
- Dernier segment parlé : « le reste suivra » de 38,643 à 39,534 s ; la queue utile est de 0,359 s. Le plan v5 lance son fondu global à 6,20 s local (38,88 s absolu) : l’image s’efface sous la phrase finale.

## Points d’arrêt et décisions

- Décisions prises le 2026-10-31 avec l’utilisateur : (1) **refonte v6 complète**, pas de correction ciblée ; (2) **polices embarquées réelles** en remplacement de Impact/Arial — tout fichier binaire de police devra une approbation explicite avant commit ; (3) moteur **Canvas 2D** pour la v6, conformément à la période de transition du fichier 08 ; (4) **transcrire puis caler** : les beats sont ancrés sur la voix réellement mesurée ; (5) direction **« Le point »** arrêtée après le relevé de cinq références, avec partition seconde par seconde consignée.
- Décisions ouvertes : type éditorial Studio (« À préciser »), destination et diffusion, approbation du payload binaire Inter incorporé dans la composition avant tout commit, lecture humaine complète du master dans le Studio.
- Lire les retours dans [users.md](./users.md) avant chaque nouvelle passe.
- Dernière mise à jour : 2026-11-02
