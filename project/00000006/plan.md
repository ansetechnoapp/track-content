# Plan de production — dossier `00000006`

> Canevas générique créé par script, complété par l’agent à partir des faits relus dans les services locaux. Ne marquer une étape terminée qu’après vérification observable.

## Objectif

- Projet : `0927` (dossier `00000006`, projet Studio `projet-7ff0f8c8-f63b-4366-8a99-ba12c401958d`, brouillon CapCut `4BAA8E76-A93B-438a-9657-D2B1F4A18A4A`)
- Brief connu : un commentaire en français d’une annonce IA occupe déjà toute la timeline en textes ; aucune image ni aucun plan n’est encore posé.
- Livrable : vidéo longue 16:9 montée dans le brouillon lié, bâtie sur la piste de textes existante + une couche visuelle à produire (fonds, cartes de données, plans héros) + une piste audio à poser (aucun audio dans le brouillon).
- Public / destination : À préciser (chaîne et format de publication non confirmés)
- Format : **16:9 confirmé par l’utilisateur le 2026-09-27** — le canevas réel du brouillon est bien 1920 × 1080 à 30 i/s (`canvas_config` unique, `"ratio":"original"`, `width:1920`, `height:1080`, aucune clé `last_align_canvas` ni `is_vertical`) : aucune conversion de canevas n’est nécessaire. Ce choix déroge à la convention « montage final en 9:16 » d’`AGENTS.md`, appliquée ici sur décision explicite de l’utilisateur ; `project/TYPOLOGIE_CONTENU_VIDEO.md` liste bien « Vidéo longue 16:9 » comme format de diffusion légitime.
- Contrainte d’export relevée : `draft_agency_config.json` porte `video_resolution: 720` ; remonter l’export à 1080p dans CapCut avant l’export final.
- Prompt pack : [Prompts.md](./Prompts.md)

## État vérifié du brouillon CapCut — contrôle du 2026-09-27

| Mesure | Valeur relue |
|---|---|
| Durée timeline | 1 155,933 s (≈ 19 min 16 s) |
| Images par seconde | 30 |
| Canevas | 1920 × 1080 (16:9) |
| Schéma / version | 360000 / CapCut 9.5.0 (`app_source` cc, Windows) |
| Pistes | 1 piste vidéo (0 segment), 1 piste de textes source (609 segments), 1 piste `Track Content · Textes standards · 19a3d8f5f3be` (609 segments) |
| Médias importés | aucun segment vidéo, aucun segment audio |
| Textes | 609 segments de 0,533 s à 1 155,933 s, 21 442 caractères, un seul style (corps 80, blanc sur noir, centré en 960 × 972) |
| Miroirs de timeline | 4 fichiers, synchrones, `validation_errors: []` |

## Conversion des légendes Pro

- Pré-contrôle lu le 2026-09-27 : 609 légendes Pro (`captionMaterialCount: 609`), aucune piste de textes standards (`existingTrackId: ""`), CapCut fermé → conversion non appliquée.
- Conversion appliquée le 2026-09-27 via `/tools?tool=reuse` (service `tools/capcut-caption-conversion-service.mjs`), opération `caption-conversion-8308ab9c-5895-4cbf-81b1-e81f30e41a70` : nouvelle piste `Track Content · Textes standards · 19a3d8f5f3be` (609 segments), marqueurs Pro effacés, légendes sources masquées et conservées, miroirs resynchronisés.
- Relecture après opération : `existingTrackId` rempli et `needsSimpleTextRepair: false` → conversion appliquée, ne pas relancer.

## Étapes

- [x] 1a. Identité et liaison : dossier `00000006` adopté par `project.dossier-create` le 2026-09-27 (brouillon CapCut exact préexistant réutilisé, projet Studio créé et lié, `Index.md` régénéré, audit `errors: []`).
- [x] 1b. Conversion automatique des légendes Pro en textes standards (exigée par `AGENTS.md` dès détection).
- [ ] 2. Confirmer le brief restant (type de contenu, durée, destination, voix). Propositions écrites dans la section « Choix de réalisation » ci-dessous, en attente d’arbitrage.
- [ ] 3. Préparer la structure des scènes ou des séquences à partir du texte déjà calé sur la timeline.
- [ ] 4. Préparer les références, les prompts et les médias sources.
- [ ] 5. Produire ou réunir les médias, puis contrôler leur cohérence.
- [ ] 6. Rassembler les médias dans le projet CapCut lié sans toucher aux pistes existantes.
- [ ] 7. Monter, relire et valider le résultat dans CapCut.
- [ ] 8. Confirmer l’export et la destination.

## Choix de réalisation — vérifiés dans le dépôt le 2026-09-27

Branche de travail `freebuff-modif3` : les commandes `capcut:native-pipeline`, `capcut:doctor`, `capcut:material-insert`, `dola:evidence` et l’atlas de motion cités par `project/AGENTS.md` ne sont **pas présents** ici (ni dans `package.json`, ni dans `tools/`). Seules deux chaînes de production sont réellement intégrées :

| Chaîne | État pour ce projet 16:9 |
|---|---|
| `video:capcut-manifest` → `capcut:production-export` | **Bloquée en l’état** : `tools/capcut-production-export.mjs:114` exige `format: "9:16"`, 1080 × 1920, 30 i/s, et la ligne 170 refuse tout `canvas_config` non vertical. Une extension gardée de l’exporteur protégé est nécessaire pour concaténer des clips en 16:9 (le README le prévoit : « étendre l’exporteur protégé », jamais écrire les JSON à la main). |
| `video:overlay-render` → `capcut:overlay-insert` → `video:overlay-preview` | **Compatible 16:9 sans modification** : `tools/capcut-overlay-insert.mjs:155` n’accepte que `"16:9"` ou `"original"` — c’est exactement le cas du brouillon `0927`. Déjà éprouvée en 1920 × 1080 × 30 sur `project/00000005/production/overlay-manifest.json`. Elle ajoute UNE nouvelle piste et place chaque scène à une position absolue, pistes existantes intactes. |
| Remotion (`remotion/`, 18 fichiers, dont `OverlayIllustrationsComposition`, `DynamicTextComposition`, `TemplateVideoComposition`, `QuizVideoComposition`) | Moteur de rendu des scènes du manifeste ; pas de GPU requis, 1080p simple supporté par la machine. |
| HyperFrames (skill installé, rendu HTML → vidéo en Chrome local) | Cartes de titre, tableaux comparatifs, cartes de citations, chapitrage ; formats 9:16 et 16:9 documentés dans `project/TYPOLOGIE_CONTENU_VIDEO.md` § 5, dont la catégorie « Audio & cartes animées » qui correspond au gabarit de ce projet (narration + texte en cartes + fond assemblé). |
| Génération de voix | Edge TTS via `voice:audition` et les voix françaises de `/tools?tool=voice` est le choix actuel. Kokoro local reste une option qui exige une demande explicite ou une autorisation préalable de l’utilisateur. Aucun audio n’existe dans le brouillon, c’est le backbone manquant. |
| `voice:polish` (`tools/voice-polish.mjs`) | **Ne génère pas** de voix : nettoie un audio déjà produit (bruit, clics, dynamique, niveau) avec FFmpeg. Étape éventuelle après la synthèse. |
| CapCut natif (dans l’éditeur) | Fonds, titres, formes, schémas, keyframes de mouvement de caméra, transitions, export final. |

### Architecture visuelle proposée (quatre couches, dans le brouillon lié)

1. **Fonds** — 16 images originales 16:9, une par fenêtre de la carte narrative de `Prompts.md`, animées par keyframes CapCut (cale ± 8 %). 16 visuels, pas 1 740.
2. **Données** — ≈ 34 cartes chiffrées rendues par la chaîne overlay/HyperFrames : 66,4 % / 55,6 % / 57,9 %, 1 846,2 Elo, 58 contre 53,5, 4 $ / 20 $ le million, cache −60 %, 680 000 lignes, 9 h 30 contre 12 h, −51 %, 733 messages, 10 agents, 15 heures, 89 minutes, 48 contre 58.
3. **Plans héros** — 6 clips de 8 s au format de la convention projet (12 prompts image + 1 prompt vidéo par clip) = 72 prompts image et 6 prompts vidéo, sur l’accroche, l’auto‑évolution par les agents, la preuve Lean/Dijkstra, la migration HAProxy, le contre‑coup 89 minutes et la conclusion locale. Le reste de la timeline reste en fonds + cartes.
4. **Texte parlé** — les 609 segments de la piste `Track Content · Textes standards · 19a3d8f5f3be` restent la couche de sous‑titres et l’autorité de timing ; aucune re‑synchronisation à prévoir si la timeline n’est pas coupée.

## Décisions confirmées par l’utilisateur — historique du 2026-09-27

| Point | Décision | Effet vérifié |
|---|---|---|
| Type de contenu | Réaction documentée | `pnpm run project:type-reconcile -- apply --folder 00000006 --type …` → `status: completed`, `canonique: true`, révision 2 ; puis `project:dossiers -- index` et `audit` → `errors: []` (6 dossiers ↔ 6 projets Studio, 24 brouillons CapCut, prochain `00000007`). |
| Voix | Choix initial de Kokoro local, remplacé par l’instruction du 2026-09-30 | Les mesures et les aperçus Kokoro ci-dessous restent un historique; ils n’autorisent aucune nouvelle génération Kokoro. |
| Durée | Les 19 min 16 s sont conservées tels quels | Aucune coupe : les 609 segments de textes restent l’autorité de timing, aucune resynchronisation à prévoir. |
| Format | 16:9 conservé | Canevas réel du brouillon vérifié dans `draft_content.json`. |
| Visuels | 16 fonds + 6 plans héros | 6 fichiers de scène écrits dans `Prompts/Scenes/` (12 images de repère + 1 prompt vidéo chacun) et 16 décors décrits dans `Prompts/Decors.md`. |

## Instruction vocale en vigueur — 2026-09-30

- Utiliser Edge TTS pour les auditions et la narration générées. Après une erreur de connexion, le script peut réessayer Edge une seule fois si aucun audio n’a encore été reçu; s’il échoue encore, arrêter et signaler le blocage.
- Ne jamais basculer vers Kokoro automatiquement. Kokoro n’est utilisé que si l’utilisateur le demande explicitement ou après avoir demandé puis obtenu son autorisation explicite. Une panne Edge ne vaut pas autorisation.
- Les auditions Kokoro déjà produites restent des résultats historiques; elles ne sont ni supprimées ni réutilisées comme permission.

## Blocage constaté sur la génération d’images

- La génération d’images par l’agent a été tentée et refusée par le fournisseur : `Insufficient Credits`. Conformément à `AGENTS.md` (aucun argent, aucune carte bancaire), aucune remontée de plan n’est proposée ni déclenchée.
- Conséquence : les 16 fonds et les 72 images de repère ne peuvent pas être produits par cette voie. Trois solutions gratuites étaient ouvertes ; **la voie 1 a été retenue par l’utilisateur le 2026-09-27** :
  1. **Plaques procédurales locales** (recommandée) : décors vectoriels Remotion ou HyperFrames rendus sur cette machine, sans GPU, sans service externe ; la chaîne `video:overlay-render` → `capcut:overlay-insert` est déjà en 1920 × 1080 et le catalogue `app/domain/motion-template-catalog.ts` accepte le format 16:9 avec import de médias via `POST /api/motion/media` sur le service 8788. Avantage : palette parfaitement tenue, zéro artefact de visage ou de texte, recalcul gratuit.
  2. **Images fournies par l’utilisateur** depuis un générateur gratuit en ligne, déposées dans le dossier ; l’agent ne les génère pas.
  3. **Hybride** : plaques procédurales pour les décors abstraits (graphes, monolithes, horizons, ponts), images fournies pour les deux ou trois plans réalistes restants.
- Le choix 1 oblige à écrire une nouvelle composition Remotion de plaques et son script de rendu réutilisable (à déclarer dans `package.json`, `tools/agent-script-registry.mjs` et `tools/video-production/README.md`). **Cette composition reste à construire : aucun rendu de plaque n’a été lancé.**

## Voix off — mesures Kokoro historiques et points à trancher

Les mesures de cette section documentent les anciens aperçus Kokoro. L’instruction du 2026-09-30 impose Edge TTS pour les prochaines générations; les chiffres Kokoro ne doivent pas conduire à lancer Kokoro sans autorisation explicite.

Mesures relues dans `draft_content.json` le 2026-09-27 (piste de textes retenue, 609 segments) :

| Mesure | Valeur |
|---|---|
| Caractères prononçables | 21 442 |
| Somme des durées de segments | 1 052,6 s sur 1 155,4 s d’emprise |
| Débit imposé par les sous-titres | **20,37 car/s en moyenne** (17,2 à 22,8 selon les fenêtres de 60 s ; médiane par segment 21,8 ; max 72) |
| Temps libre total entre segments | 102,8 s sur 608 jointures (≈ 0,17 s par jointure) |
| Débit de Kokoro `ff_siwis` à vitesse 1,0 | 17,53 car/s (1 370 car en 78,16 s, pauses 0,18 s incluses) |

- Calibrage Kokoro historique uniquement : **`--speed 1.15 --pause 0.12`**. Vérifié sur deux fenêtres réelles; ne pas transposer ces paramètres à Edge TTS, dont la cadence doit être mesurée séparément.
- Auditions produites et exposées dans le centre de résultats de `/tools` (artefacts `0927-audition-voix-a-ouverture` et `0927-audition-voix-b-donnees`, fichiers sous `public/production/0927-auditions-voix/`). Le centre de résultats ne savait pas lire un artefact audio : un lecteur `<audio>` y a été ajouté le 2026-09-27.
- Aperçu Kokoro du 2026-09-30, créé sous le choix antérieur : [audio WAV 45,032 s](../../public/production/0927-auditions-voix/audition-20260930-kokoro-ff-siwis-45s.wav), voix `ff_siwis`, vitesse 1,15, pause 0,12 s; contrôle FFprobe : PCM 16 bits, mono, 24 kHz. Il reste un résultat historique et ne donne pas autorisation pour d’autres synthèses Kokoro.
- Complément d’audition du projet le 2026-09-30 : trois lecteurs restent disponibles dans `/tools` : deux anciens aperçus Kokoro `ff_siwis` (ouverture 8,141 s; chiffres 16,248 s) et un aperçu Edge Rémy. Les WAV Kokoro ne sont pas calés mot par mot. Le MP3 Rémy a 42 timecodes pour 44 mots et reste réservé à l’écoute, pas à l’insertion. Une requête Edge TTS suivante a échoué sur une connexion externe; Vivienne et Henri n’ont pas encore été rendues.
- **Deux défauts du texte source à trancher avant toute narration complète** (règle de `memory/2026-09-09/voice-edge-tts-rejected.md` : aucune voix utilisable sans audition validée) :
  1. **Élisions cassées par la segmentation** : 21 jointures produisent `n 'a`, `c 'est`, `d 'avoir` une fois les segments remis bout à bout ; 368 segments sur 609 se terminent sans ponctuation. Il faut regrouper par phrase et recoller les élisions avant la synthèse (fait sur l’audition B : 5 corrections).
  2. **Erreurs de transcription sur les noms eux-mêmes** : une même entité apparaît sous trois écritures (`Anthropx` ×3, `Anthropique` ×6, `Entropique` ×5), plus `bord en avant` pour « bond en avant » et `infothèques`. Une voix off lirait ces erreurs à haute voix, et l’écran resterait faux : la correction doit être décidée **puis propagée aux segments de sous-titres**, sinon l’audio diverge de l’image.
- **Voie d’insertion audio non résolue** : `tools/capcut-voice-sync-service.mjs` est le seul outil d’écriture audio testé du dépôt, mais il clone le brouillon (`protectedSourceDraftId`, `safeCopy: true`) et ajoute sa propre piste de textes « MOT PAR MOT », ce qui dupliquerait les 609 sous-titres existants et n’écrirait pas dans le projet lié. `capcut-overlay-insert` n’insère que de la vidéo. Écrire la piste audio dans le brouillon courant exige donc un outil gardé à créer (snapshot, contrôle des 4 miroirs, aucune écriture manuelle des JSON).

## Cartes de données — premier lot rendu et validé (2026-09-27)

La couche « Données » (la plus porteuse pour une réaction documentée) est lancée sur la chaîne overlay **existante** (`video:overlay-render` → `capcut:overlay-insert`), non un nouveau moteur.

- **Composition étendue, pas réécrite** : nouveau kind générique `compare-bars` ajouté à `remotion/OverlayIllustrationsComposition.tsx` (N barres nommées, `lowerIsBetter` pour mettre en avant le prix/la durée la plus basse, badge `delta`), plus les positions du tiers supérieur `top`/`top-left`/`top-right` (la piste de sous-titres est centrée en bas, il ne faut pas la couvrir). `tsc` vert ; `remotion/` est hors du périmètre eslint du dépôt (`pnpm lint` = `app db tests tools types worker`).
- **Manifeste** `production/overlay-manifest.json` : 6 cartes dont **chaque valeur et chaque libellé sont relus dans la piste de textes standards** (sonde `.tmp/probe-windows-0927.cjs` → `.tmp/windows-0927.out`). Seuls les noms de modèles/benchmarks orthographiés de façon cohérente sont affichés (`Opus 5.5`, `Fable 5.1`, `GPT-6 Astra`, `GPT-6 SOL`, `Terminal bench`, `GDP Val`, `Index Artificial Analysis`, `HAProxy`) ; **le nom de la société, incohérent dans le corpus, n'apparaît sur aucune carte** — la voie des cartes reste donc découplée de la décision ouverte n° 2.
- **Rendu validé** : 6 MOV ProRes 4444, `yuva444p12le` (alpha), 1920 × 1080 @ 30, 16 s chacun ; `overlay-render-report.json` et `capcut-overlay-manifest.json` écrits. Les 6 aperçus PNG sont exposés dans `/tools` (artefacts image, HTTP 201).
- **Correction d'outil** : `--preview` ne fait plus échouer le rendu. Sur cette machine, FFmpeg n'a pas `libx264` ; le script bascule désormais sur une image PNG composée (repli validé sur les 6 scènes) puis, en dernier recours, consigne un avertissement et continue — un `.mov` valide n'est plus jamais perdu à cause de l'aperçu.
- **Deuxième lot rendu et validé (même jour)** : le manifeste passe à **14 cartes**. Nouveau kind générique `stat-big` ajouté à la composition (un seul chiffre : `15 HEURES`, `-40 %`, `733 MESSAGES`, `1956`, `24 HEURES`, `89 MINUTES`, `10 MOIS`), plus une carte `compare-bars` prix `SOL`/`LUNA` en `lowerIsBetter` + `decimals` 2. Les 8 nouvelles scènes couvrent les fenêtres non encore illustrées et **aucune ne chevauche** les autres sur la piste (contrôle de chevauchement passé). Les 14 MOV alpha + 14 aperçus PNG sont rendus et exposés dans `/tools` (HTTP 201). `tsc` vert.
- **Blocage structurel découvert** : `capcut-overlay-insert` exige une piste vidéo déjà présente et place toujours par-dessus en alpha. Le brouillon `0927` n'a **aucun média** (que des textes) → l'insertion est refusée et les cartes flotteraient sur la transparence. **Préalable obligatoire** : outiller la création d'une **piste de fond opaque de base** (rendu plein écran, `render_index` minimal, `has_alpha: false`) — aucun outil actuel ne le fait. C'est la prochaine brique, avant toute insertion réelle.
- **Reste à faire** : (1) produire les 16 plaques de fond opaques + l'outil d'insertion « piste de base » ; (2) valider une audition Edge TTS et trancher le nom de société mal transcrit ; (3) seulement alors, incruster fonds puis cartes (CapCut fermé).

## Points d'arrêt et décisions

- Décisions prises : type de contenu, durée, format et voie des images (plaques procédurales locales). L’instruction du 2026-09-30 remplace le choix vocal antérieur : Edge TTS est le moteur par défaut; Kokoro exige une demande ou autorisation explicite. Aucune voix finale n’est confirmée. Restent à trancher les points listés ci‑dessous.
- Décisions ouvertes, à traiter avec l’utilisateur avant toute narration complète ou écriture dans CapCut :
  1. **Validation auditive de la voix** : écouter l’aperçu Edge Rémy dans `/tools`; si d’autres voix sont souhaitées, les produire avec Edge TTS lorsque le service est joignable. N’utiliser Kokoro qu’après demande ou autorisation explicite. La narration complète attend la validation de la voix et la résolution des erreurs de transcription ci-dessous.
  2. **Sort des erreurs de transcription** : corriger le texte (puis les sous-titres) ou garder le corpus tel quel.
  3. Voie de production des images : **plaques procédurales locales retenues** le 2026-09-27 ; reste à écrire la composition Remotion et son script de rendu.
  4. Le bloc de fin (≈ 15:47 → 19:15, newsletter et Académie Vision IA) est conservé dans la durée ; reste à décider s’il reçoit un traitement visuel propre ou des décors de reuse.
  5. Étendre ou non `capcut-production-export` au 16:9, selon que les plans héros sont concaténés (extension requise) ou seulement incrustés à position absolue (chaîne overlay suffisante).
  6. Niche et ligne éditoriale restent « À préciser » dans `Info.md` ; l’agent ne les devine pas.
- Échelle de préproduction si la timeline devait être couverte en clips de 8 secondes : ≈ 145 clips, donc 145 fichiers de scène et 1 740 prompts image (12 par clip). Un mode hybride ou un montage sélectif réduira probablement ce besoin ; aucune génération n’est engagée sans décision confirmée.
- Lire les retours dans [users.md](./users.md) avant chaque nouvelle passe.

## Remarque utilisateur du 2026-09-30 — lecture opérationnelle

- Rôle de `users.md` : remarques rédigées par l’utilisateur, à lire avant le travail et à conserver sans reformulation ni suppression. Elles orientent le plan; elles ne remplacent pas les contrôles ni les décisions explicitement requises.
- Source confirmée par le dossier : les 609 textes standardisés sont présents dans la timeline, mais aucun média vidéo ni audio n’y est encore posé. Le texte est donc la source de départ pour cette production.
- Ordre demandé : préparer l’audio depuis les légendes, l’insérer dans la timeline, puis créer les visuels animés avec le code. Le dossier de préproduction contient déjà les six scènes et leurs 12 prompts image chacune, ainsi que les décors et 14 cartes de données rendues.
- Avant de coder les animations visuelles, s’appuyer sur les prompts couvrant les 16 fenêtres et les six plans héros. L’utilisateur peut créer des images à partir de ces prompts sur Google Flow ou Meta.ai et les fournir comme références; les plaques procédurales locales restent la voie par défaut décidée le 2026-09-27.
- Vérification du code : `/tools?tool=voice` comprend une synthèse TTS (voix françaises Rémy, Vivienne et Henri, quatre profils par génération) ainsi qu’un nettoyage audio. La commande `voice:polish` seule ne fait que le nettoyage. Le service TTS refuse un texte dépassant 20 000 caractères; la transcription du projet en compte 21 442 et doit donc être préparée par séquences, sans perdre les frontières de phrases ni la correspondance avec les sous-titres.
- Garde de montage : le bouton actuel d’ajout à CapCut crée une copie sûre et une piste de mots synchronisés; ce n’est pas l’insertion demandée dans le brouillon lié avec les textes existants préservés. Il faut une voie d’insertion audio gardée pour le brouillon courant avant cette étape.
- Prochaine séquence : l’utilisateur écoute les aperçus récupérables dans `/tools`; après son choix de voix et la correction des erreurs de transcription confirmées, générer l’audio complet par séquences puis l’insérer sur une nouvelle piste du brouillon sans toucher aux pistes existantes. Produire ensuite les fonds procéduraux et ajouter les visuels par de nouvelles pistes CapCut.

- Dernière mise à jour : 2026-09-30
