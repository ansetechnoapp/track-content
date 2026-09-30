# Prompts — dossier `00000006`

Projet : `0927`
Profil retenu : plaques procédurales locales 16:9, cartes de données en HyperFrames/Remotion, mouvement et montage dans CapCut; voix off par Edge TTS. Les prompts peuvent aussi servir à l’utilisateur pour créer des images sur Google Flow ou Meta.ai, puis les fournir comme références visuelles. Kokoro est réservé à une demande ou autorisation explicite de l’utilisateur.

> Page d’entrée de la préproduction. Le texte parlé est **déjà calé** dans le brouillon CapCut lié (609 segments de textes standards), donc les fenêtres ci-dessous sont des faits relus, pas des hypothèses. Les prompts couvrent déjà les 16 fenêtres de décor et les six plans héros (12 descriptions de prompts image et un prompt vidéo par plan). Avant de coder les animations visuelles, l’agent s’appuie sur ces prompts comme références; l’utilisateur peut créer des images sur Google Flow ou Meta.ai et les fournir si cette variante est retenue. La voie par défaut reste celle des plaques procédurales locales décidée le 2026-09-27. Consulter, copier et télécharger chaque document de ce dossier depuis `/tools` → « Dossiers et prompts ».

## Références et continuité

- Corpus source : piste `Track Content · Textes standards · 19a3d8f5f3be` du brouillon `4BAA8E76-A93B-438a-9657-D2B1F4A18A4A` (609 segments, 21 442 caractères, 0,53 s → 1 155,93 s, style unique corps 80, blanc sur noir, centré 960 × 972).
- Canevas retenu : **1920 × 1080 (16:9) à 30 i/s, confirmé par l’utilisateur le 2026-09-27** et vérifié comme le canevas réel du brouillon : aucune conversion, aucun recadrage à prévoir. Tout visuel produit doit donc être livré en 16:9 (1920 × 1080, ou 1792 × 1024 à mettre à l’échelle dans CapCut).
- Aucun média importé dans le brouillon (0 segment vidéo, 0 segment audio) : la piste de textes est pour l’instant le seul contenu de la timeline.
- Registre des noms tels qu’ils apparaissent dans le texte du brouillon : `Cloud Opus 5.5`, `Entropique` / `Anthropique` / `Anthropx`, `Fable 5.1`, `Mythos`, `Sonnet`, `Haïku`, `GPT-6 Astra`, `GPT-6 SOL`, `GPT-6 LUNA`, `Valsayai`, `Daria Model`, `HuginFace`. Toute incrustation de texte doit reprendre exactement ces formes, sans en introduire d’autres.

## Carte narrative (fenêtres relues dans la piste de textes)

| # | Fenêtre | Contenu porté par le texte du brouillon |
|---|---|---|
| 1 | 0:00 – 0:14 | accroche : sortie de `Cloud Opus 5.5`, première sortie majeure depuis `Opus 4.5` |
| 2 | 0:14 – 0:55 | annonce de fond : un modèle a entraîné un autre modèle, auto-évolution, 10 agents et 15 heures de collaboration |
| 3 | 0:55 – 1:41 | newsletter gratuite, lancement de l’Académie Vision IA, invitation à s’abonner |
| 4 | 1:41 – 2:30 | hiérarchie des modèles (Haïku, Sonnet, Opus, Fable/Mythos) et tarif de `Fable 5.1` |
| 5 | 2:30 – 3:03 | le paradoxe : le modèle du dessous bat celui du dessus et coûte 40 % de moins |
| 6 | 3:03 – 4:47 | chiffres : terminal bench 66,4 % / 55,6 % / 57,9 %, GDP Val 1846,2 Elo, index d’intelligence 58 contre 53,5 |
| 7 | 4:47 – 5:54 | 10 agents, 733 messages, algorithme de plus court chemin prouvé en Lean, remise en perspective avec Dijkstra (1956) |
| 8 | 5:54 – 6:23 | garde-fou : gain encore théorique, résultat seulement relu |
| 9 | 6:23 – 7:52 | prix par tâche : 4 $ / 20 $ le million de tokens, cache −60 %, 680 000 lignes migrées, réécriture HAProxy 9h30 contre 12h, −51 % |
| 10 | 7:52 – 8:36 | détail rare : premier modèle à battre la référence humaine sur le test LM Training |
| 11 | 8:36 – 10:10 | essai « We Must Pace the Frontier » dix jours avant, réactions, défense d’`Anthropx` (évaluateurs externes, METR, Frontier Design) |
| 12 | 10:10 – 11:09 | tension assumée : intelligence de niveau Fable à prix divisé, écho aux restrictions d’export |
| 13 | 11:09 – 13:17 | contre-coup OpenAI 89 minutes après (`GPT-6 SOL`, `GPT-6 LUNA`), 48 contre 58 à l’index, tarifs et disponibilité |
| 14 | 13:17 – 14:17 | recul : `Opus 4.5` en novembre 2025, accélération, l’auto-amélioration comme mode de production standard |
| 15 | 14:17 – 15:47 | ce que ça change côté utilisateur, disponibilité, puis descente vers l’IA open source et locale |
| 16 | 15:47 – 19:15 | parcours « maîtriser l’IA locale » et Académie Vision IA, arguments, tarif de lancement, liens et conclusion |

## Convention de préproduction des plans héros (déjà appliquée)

- Les six fichiers existants dans `Prompts/Scenes/` appliquent la convention : un fichier par clip/scène, avec **exactement 12 prompts image pour un clip de 8 secondes**, puis **son prompt vidéo de 8 secondes**. Ne jamais présenter les images d’un clip comme plusieurs clips, ni séparer son prompt vidéo de ses images.
- Les prompts vidéo décrivent la scène de référence, l’identité et la position des personnages, les vêtements et objets à préserver, les actions ordonnées avec durée et rythme, les mouvements de caméra, la continuité entre images, la physique réaliste et le cadrage ; ils interdisent explicitement le morphing, les visages ou mains déformés, l’apparition de nouveaux personnages ou objets, les changements de vêtements ou de décor, les mouvements brusques, les coupes, le texte et les logos, les rénovations instantanées.
- Échelle si la timeline entière devait être couverte en clips de 8 s : ≈ 145 clips, 145 fichiers de scène, 1 740 prompts image et 145 prompts vidéo. Un montage sélectif ou hybride réduira ce besoin ; la décision appartient à l’utilisateur.

## Modes de réalisation retenus par couche

Chaque fenêtre de la carte narrative reçoit un traitement explicite ; la règle du dépôt (proposer un mélange plutôt que tout générer) est appliquée fenêtre par fenêtre.

| Couche | Procédé | Ce que ça donne concrètement | Coût machine |
|---|---|---|---|
| Fonds (16 fenêtres) | Plaque procédurale locale 16:9, voie par défaut; si l’utilisateur fournit des images créées depuis les prompts, elles peuvent servir de références ou de fonds avec mouvement de caméra en keyframes CapCut (cale 1,00 → 1,08, dérive verticale ± 3 %) | Un visuel par fenêtre, tenu 8 à 90 s selon le rythme du texte | Aucun rendu lourd |
| Données (≈ 34 cartes) | Scènes Remotion du manifeste overlay (compteur, badge, escalier, carte d’état) ou cartes HTML HyperFrames, incrustées par `capcut:overlay-insert` à position absolue sur une piste neuve | Chiffres qui s’affichent au moment où la phrase les prononce, fond transparent sur le visuel de dessous | Rendu 1080p CPU toléré |
| Plans héros (6 clips de 8 s) | 12 prompts image + 1 prompt vidéo par clip sont déjà disponibles; l’utilisateur peut créer les images sur Google Flow ou Meta.ai. La vidéo image‑vers‑vidéo reste **optionnelle**. | 6 moments de respiration : accroche, auto‑évolution, Lean/Dijkstra, HAProxy, 89 minutes, conclusion | Aucun si l’option i2v n’est pas prise |
| Texte | Piste de textes standards existante, style déjà homogène (corps 80, blanc sur noir, centré 960 × 972) | Sous‑titres déjà calés sur les 609 segments | Aucun |
| Voix | Edge TTS via `voice:audition` (`/tools?tool=voice`); Kokoro uniquement sur demande ou avec autorisation explicite | Bande son, aujourd’hui absente de la timeline | Léger (CPU) |

### Distribution fenêtre par fenêtre (proposition à valider)

| # | Fenêtre | Traitement proposé |
|---|---|---|
| 1 | 0:00 – 0:14 | plan héros + carte de titre |
| 2 | 0:14 – 0:55 | plan héros (agents qui travaillent) + carte « 10 agents · 15 h » |
| 3 | 0:55 – 1:41 | fond simple + carte de rappel newsletter (discrète, sans masquer le texte bas) |
| 4 | 1:41 – 2:30 | échelle de modèles en pyramide (Haïku → Sonnet → Opus → Fable/Mythos) + tarif |
| 5 | 2:30 – 3:03 | carte comparative deux colonnes + badge « −40 % » |
| 6 | 3:03 – 4:47 | trois compteurs de benchmark, puis barre Elo, puis jauge 58 / 53,5 |
| 7 | 4:47 – 5:54 | plan héros (graphe de plus court chemin) + cartes 733 messages / Lean / 1956 |
| 8 | 5:54 – 6:23 | carte d’avertissement sobre (garde‑fou) |
| 9 | 6:23 – 7:52 | empilement de prix 4 $ / 20 $, badge « cache −60 % », compteur 680 000, barre 9 h 30 vs 12 h, badge −51 % |
| 10 | 7:52 – 8:36 | carte « premier à battre la référence humaine » + source du test |
| 11 | 8:36 – 10:10 | frise « dix jours avant » + trois cartes (évaluateurs externes, METR, Frontier Design) |
| 12 | 10:10 – 11:09 | fond tension + carte prix contre niveau |
| 13 | 11:09 – 13:17 | compte à rebours 89 minutes, puis comparatif 48 contre 58, puis carte dispo/tarifs |
| 14 | 13:17 – 14:17 | frise verticale Opus 4.5 (nov. 2025) → aujourd’hui |
| 15 | 14:17 – 15:47 | plan héros (descente vers le local) + carte disponibilité |
| 16 | 15:47 – 19:15 | traitement à décider avec le bloc promotionnel ; sinon fond unique + cartes arguments |

## Prompts image

Les 16 prompts de décor de `Prompts/Decors.md` couvrent chaque fenêtre narrative; les six fichiers de `Prompts/Scenes/` contiennent déjà 12 descriptions de prompts image de référence par plan héros. Ils servent de base avant le code des visuels animés et peuvent être remis à l’utilisateur pour créer des images sur Google Flow ou Meta.ai. Les plaques procédurales locales restent le choix par défaut du projet; l’usage d’images fournies peut compléter ce parcours si l’utilisateur les apporte. Chaque image doit respecter le cadre 16:9, la palette et la bande basse réservée aux textes, sans légende, logo ni texte incrusté.

## Prompts vidéo

Réservés aux seuls plans héros, et seulement si l’option image‑vers‑vidéo est retenue : clip de 8 s à partir de l’image fixe de référence, mouvement de caméra lent et continu, physique réaliste, interdiction explicite du morphing, des visages et mains déformés, de tout nouveau personnage ou objet, du changement de vêtement ou de décor, des mouvements brusques, des coupes, du texte et des logos, des rénovations instantanées.
