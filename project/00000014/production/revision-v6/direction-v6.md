# Direction — révision v6

> Décision prise après l’audit v5 et la recherche observée consignée dans [plan.md](../../plan.md#recherche-créative--protocole-puis-relevé). La partition seconde par seconde est dans [partition-v6.md](./partition-v6.md). Aucun rendu v6 n’existe encore : les tailles et vitesses marquées **HYPOTHÈSE** seront vérifiées sur frames.

## Décision

**« Le point »** — un film de typographie sur noir où un seul point orange traverse sept états ; la vidéo réelle n’apparaît que comme preuve du geste ; chaque mot tombe sur la syllabe qui le prononce.

## Message et contexte

- **Message** : l’envie ne précède pas le mouvement ; un geste de 60 secondes, minuscule et immédiat, brise l’inertie et le reste suit.
- **Effet visé** : faire éprouver le poids de l’attente, puis la petitesse rassurante du premier geste. Le spectateur doit repartir avec une action possible aujourd’hui, pas avec une injonction.
- **Public / contexte** : vidéo verticale 1080 × 1920, 39,9 s, 60 i/s, regardée sur téléphone, souvent en silence. Le film doit rester lisible sans son ; la voix ajoute le sens, elle ne le porte pas seule.
- **Contrainte de forme** : 7 scènes existantes, narration française fixée (`production/narration-v1.txt`), trois B-roll Pexels verticales déjà licenciées. Aucune nouvelle prise, aucun média généré.

## Trois pistes examinées

| Piste | Description | Coût | Risque | Verdict |
|---|---|---|---|---|
| **1. Le point** | Noir, mot-image, un point orange continu ; la vidéo comme fenêtre de preuve à quatre moments choisis | Faible : typographie, anneaux, une ligne, un point | Peut devenir un film de typographie détaché du corps | **Choisie**, avec la vidéo imposée aux moments de geste |
| 2. Le carnet | La B-roll est la matière principale ; annotations papier, micro-credits, montage documentaire | Moyen : étalonnage, raccords sur gestes réels | Les trois clips montrent surtout une femme assise ; le passage à l’action serait raconté par des cartons, donc invisible | Écartée : le film doit montrer le geste, pas le décrire |
| 3. La machine | Diagramme géométrique continu (anneau, échappement, orbite) ; la vidéo projetée dans un hublot | Élevé : dessin procédural + compositing + réglages | Le diagramme devient le sujet et l’humain disparaît ; la métaphore explicite écrase la voix | Écartée comme système, **gardée comme motif local** : anneau et échappement seulement en scènes 3–4 |

**Pourquoi la piste 1.** Elle relie les trois contraintes réelles : (a) la narration opère un basculement unique — attente → vérité → geste — qu’un seul objet continu peut incarner ; (b) les mots doivent être l’image, ce qui supprime l’empilement d’overlays qui perdait la v5 ; (c) les trois clips disponibles peuvent prouver exactement trois moments (attente, main qui écrit, femme qui traverse la pièce), et rien de plus. Elle emprunte des principes aux cinq références sans recopier la surface d’aucune.

## Références → principes → adaptation

| Référence | Principe retenu | Adaptation v6 | Ce qui n’est pas repris |
|---|---|---|---|
| R1 School of Life, « Keep Going » | Un plan = un état ; l’échelle raconte ; ≥50 % de vide | Le point passe du mot plein cadre à 12 % de largeur ; les champs restent vides autour des blocs | Le stop-motion et les décors en volume |
| R2 « From Paper to Screen » | Hiérarchie par graisse + échelle ; micro-typographie de service | Verbe en 800, complément en 200 dans la même ligne ; index `01/07` et libellés en 24 px | L’extrusion et les ombres portées réelles |
| R3 « Emotions » | Un objet continu traverse les champs ; force visible sur les lettres | Le point traverse les sept scènes ; la ligne de montagne s’effondre ; « L’INERTIE » se fissure | Le flou d’aspiration et les fonds colorés par mot |
| R4 Kurzgesagt, « Optimistic Nihilism » | Plans de saturation ; petit élément pour l’échelle ; orbite continue | Anneau et point en scènes 3–4 ; un seul accent orange par plan | Les décors illustrés et les personnages dessinés |
| R5 Müller-Brockmann, « Der Film » | Contraste type fonctionnel minuscule / mot-image ; noir comme matière ; coupe au bord | Micro-ligne 24 px + mot-image 300 px coupé par le bord droit en ouverture | L’orange comme champ ; il reste réservé au point |

## Système visuel

- **Format** : 1080 × 1920, 60 i/s, 39,9 s, 2394 images.
- **Palette** : noir `#0B0B0C`, ivoire `#F2EEE4`, orange `#E4572E`. L’orange est réservé au point et à ses impacts ; la micro-ligne et l’index restent ivoire à faible opacité pour ne pas diluer l’accent.
- **Typographie** : **Inter**, trois graisses statiques — 200 (hairline), 500 (micro), 800 (display). Licence SIL OFL 1.1, source Fontsource/Google (`@fontsource/inter@5.2.8`), fichiers téléchargés dans `work/p14-motion/fonts/` avec empreintes SHA-256 consignées. **HYPOTHÈSE** : le rendu final incorpore les trois WOFF2 en base64 dans la composition pour être indépendant de la machine. Tout fichier de police ajouté au dossier projet reste soumis à l’approbation explicite avant commit.
- **Corps** (HYPOTHÈSE à vérifier sur frames) : micro 24 px, corps 56–64 px, titre 120–160 px, mot-image 200–320 px, compteur 420 px. Interligne 0,92 pour le display, 1,12 pour le corps. Interlettrage −0,03 em pour le display, +0,18 em pour les micro-capitales.
- **Grille** : marges 96 px gauche/droite ; colonne utile 888 px ; bloc de titre entre y=360 et y=1680 ; aucun centrage sauf le point final.
- **Matière** : grain de film 4 % (tuile de bruit précalculée, décalage déterministe par `frameIndex`) ; vidéo étalonnée `saturate(0.86) contrast(1.06)` et voile noir 12 % pour l’unir au champ.
- **Composants** : micro-ligne `60 SECONDES POUR COMMENCER` ; index `0n/07` ; point orange rayon 12 px ; anneau 4 px ; ligne de montagne 6 px ; cartes typographiques sans boîte ; compteur 60.
- **Son** : narration seule, aucune musique ni effet. Les accents sont portés par la voix ; aucun whoosh, aucun tick ajouté.

## Lois du mouvement

1. Les changements de scène sont des coupes franches ; aucun fondu global. Deux seules exceptions motivées : l’impact de « BRUTALE » et la fissure de « L’INERTIE ».
2. Chaque mot entre par une force courte (chute de 24 à 40 px, sortie cubique 0,18 à 0,24 s), sans rebond.
3. Le point est le seul élément qui traverse les coupes ; il s’arrête deux fois : sur « JAMAIS » (21,10 s) et à la fin.
4. Aucun mouvement ambiant, aucune dérive décorative : un élément ne bouge que si la voix ou une force physique le justifie.
5. La vidéo n’est jamais un fond : elle apparaît en plein cadre (S1, S7) ou dans une fenêtre rectangulaire nette (S4, S6), et seulement sur un mot de geste.
6. Les vitesses de vidéo sont déclarées : 1× partout, sauf ralenti 0,35× puis arrêt sur image en S7 ; aucun étirement subi.
7. La couleur orange ne change jamais de sens : elle désigne le point, donc l’action.
8. Après chaque fin de phrase, tenir au moins 0,12 s avant la coupe ; toutes les coupes tombent dans une respiration mesurée (voir `narration-prosody-v1.json`).

## Partition

La progression complète, beat par beat et seconde par seconde, est dans [partition-v6.md](./partition-v6.md). Résumé : **attente (S1) → verdict (S2) → moteur (S3) → machine (S4) → montagne (S5) → gestes (S6) → marche et point (S7)**.

## Risques et parades

- **Densité typographique sur téléphone** : trois lignes maximum par état, positions fixes, aucune ligne ne se réécrit en largeur (défaut v5). Parade : contrôle sur frames 540 × 960 et 1080 × 1920 avant tout rendu animé.
- **Le point trop petit** : 24 px sur 1080 = 2,2 % de la largeur, soit ~8,7 px sur un écran de 390 px. Parade : vérifier la lisibilité sur la frame de contrôle ; agrandir à 32 px si nécessaire.
- **Police non approuvée** : si l’incorporation est refusée, repli Bahnschrift (système) avec perte de reproductibilité et métriques différentes ; la composition serait alors marquée non livrable. Décision demandée avant tout commit de binaire.
- **Vidéo qui contredit le propos** : les clips montrent une femme assise ; parade : le seul geste corporel continu est l’entrée par la porte du clip 4769541, **1,0–6,0 s**, tasse à la main — mesuré sur frames le 2026-10-31 (le segment 6,5–13,4 s supposé au départ ne montre qu’un penchement puis l’assise). L’arrêt sur image de la scène 7 fige la foulée à 5,34 s de source. Si ce passage ne tenait pas, la fin resterait typographique et la vidéo serait retirée.
- **Coût de rendu** : grain + vidéo + texte à 1080 × 1920 en Canvas 2D. Parade : frame de conception d’abord, puis rendu d’aperçu 540 × 960 ; ne jamais agrandir l’aperçu.

## Mesuré / hypothèse / non vérifié — état avant le premier rendu v6

- **Mesuré** : durée 39,893 s ; six respirations de coupe (silencedetect) ; débuts de groupes voisés à 10 ms (RMS, `work/p14-motion/voice-bursts.mjs`) ; onsets internes de whisper corrigés quand l’enveloppe les contredit (table des conflits dans [partition-v6.md](./partition-v6.md#méthode-des-ancrages)) ; durées des trois clips.
- **HYPOTHÈSE** : corps, interlignes, vitesses d’entrée, rayon du point, opacités de grain, étalonnage. À contrôler sur frames.
- **Non vérifié** : lisibilité réelle sur téléphone, coût du rendu complet, rendu final.

## Mise à jour au 2026-11-02 — master v6

La section précédente décrit l’état au moment de la conception, avant le premier rendu. Depuis, le master v6 a été rendu, contrôlé techniquement et déposé dans le Studio; les preuves figurent dans [la revue v6](./revue-v6.md), section « Rendu final ». Le reçu du dépôt indique `in_review` et `reveal: deferred`; il ne prouve pas la sélection courante dans le lecteur. La lecture humaine complète reste à faire.

Le rendu utilise bien les trois graisses Inter : les WOFF2 sont chargés depuis les données base64 de `composition-v6.mjs`, et leurs empreintes décodées correspondent aux fichiers source locaux. Les détails de source, licence et empreintes sont dans [font-provenance.md](./font-provenance.md). L’hypothèse typographique de la fiche décrivait l’état avant rendu; le gate d’approbation du payload avant commit reste ouvert.
