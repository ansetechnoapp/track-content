# Cartes de données 16:9 du projet `0927` : kinds `compare-bars` + `stat-big`, 14 cartes rendues, aperçu non bloquant, blocage de la piste de fond

Date : 2026-09-27. Dossier : `project/00000006`, brouillon CapCut `4BAA8E76-A93B-438a-9657-D2B1F4A18A4A`, projet Studio `projet-7ff0f8c8-f63b-4366-8a99-ba12c401958d`.

## Faits observés

- Objectif de la session : « créer la vidéo », en 16:9 conservé. La couche la plus porteuse d'une « réaction documentée » est la superposition de chiffres, pas les plans cinématographiques.
- La chaîne overlay du dépôt est déjà générique et éprouvée (`tools/render-overlay-illustrations.mjs` = `video:overlay-render`, composition Remotion `OverlayIllustrations` pilotée par props, insertion `capcut:overlay-insert` acceptant `"16:9"`/`"original"`). Le script de rendu lit n'importe quel `production/overlay-manifest.json` ; il ne fallait pas réécrire de moteur.
- La composition ne proposait que 4 kinds (`counter`, `badge`, `stairs`, `status-card`), aucun ne rendant proprement une comparaison de scores/prix/durées, et aucune position du tiers supérieur alors que la piste de sous-titres est centrée en bas (960 × 972).
- Les replis `mapKind`/`defaultElements` du script de rendu sont codés en dur sur les identifiants de scènes de `00000005` : pour un autre projet, le manifeste doit déclarer explicitement `kind` et `elements`.
- Le texte réel du brouillon a été extrait par fenêtre (sonde `.tmp/probe-windows-0927.cjs`) : chaque chiffre est associé sans ambiguïté à un modèle (`Opus 5.5` 66,4 % / `GPT-6 Astra` 57,9 % / `Fable 5.1` 55,6 % au Terminal bench ; Elo 1846,2 / 1735 / 1542 ; index 58 / 53,5 / 48 ; prix entrée 4 $ / 10 $ ; 680 000 lignes ; HAProxy 9 h 30 vs 12 h, −51 %).
- Le nom de la société reste incohérent dans le corpus (`Entropique`/`Anthropique`/`Anthropx`), décision de correction non tranchée.
- Le rendu de l'aperçu MP4 (`--preview`) levait une exception qui **interrompait tout le script** avant l'écriture du rapport et du manifeste d'insertion : FFmpeg de cette machine n'a pas `libx264` (« Unknown encoder 'libx264' »).

## Cause confirmée

- Un échec limité à l'aperçu (confort de relecture) traitait comme fatal alors que le livrable (`.mov` alpha) était déjà validé ; le `throw` empêchait la production des deux fichiers dont dépend l'étape d'insertion.
- La sémantique « la plus grande barre est mise en avant » est correcte pour un score mais fausse pour un prix ou une durée, où la victoire est la valeur basse : sans indicateur, la carte aurait inversé le message.
- Le nom d'entité incohérent ne concerne pas les cartes : seules les valeurs et les noms de modèles/benchmarks cohérents y figurent ; la voie visuelle est donc découplable de la décision sur la voix.

## Résolution appliquée

- Ajout d'un kind générique `compare-bars` à `remotion/OverlayIllustrationsComposition.tsx` : barres nommées animées, formatage `fr-FR`, `maxValue`, badge `delta`, et drapeau `lowerIsBetter` (met en avant le minimum). Ajout des positions `top`, `top-left`, `top-right` dans `scenePositionStyle`. Extension additive uniquement.
- `--preview` rendu non bloquant : tentative MP4, repli sur une image PNG composée (décodage ProRes → PNG, sans `libx264`), puis avertissement consigné dans le rapport si l'image échoue aussi ; le `.mov`, `overlay-render-report.json` et `capcut-overlay-manifest.json` sont toujours écrits.
- Manifeste `project/00000006/production/overlay-manifest.json` : 6 cartes fondées sur le texte relu, en tiers supérieur, sans nom de société.
- Rendu complet validé : 6 MOV ProRes 4444 `yuva444p12le`, 1920 × 1080 @ 30, 16 s ; les 6 aperçus PNG exposés dans `/tools` (artefacts image, HTTP 201).

## Prévention

- **Étendre la chaîne existante plutôt que créer un second moteur** : `video:overlay-render` est déjà générique ; le besoin était une donnée (manifeste) et un kind de plus, pas un script.
- **Ne jamais rendre fatal un échec d'aperçu** : un livrable validé ne doit jamais être jeté parce qu'un fichier de confort a échoué ; prévoir un repli (PNG) et un avertissement non bloquant.
- **Vérifier la sémantique visuelle d'une métrique** : pour prix/durée, la valeur basse gagne → prévoir `lowerIsBetter`, sinon la carte ment à l'écran.
- **Ne jamais mettre un nom non tranché à l'écran** : découpler les cartes de la décision sur les noms en n'utilisant que les entités cohérentes (modèles, benchmarks).
- **Toujours relire le texte source avant de composer une carte chiffrée** : les valeurs seules ne suffisent pas, il faut la phrase qui les associe au bon modèle.

## Validation réalisée

- `pnpm exec tsc --noEmit` : `TSC_EXIT=0`. `pnpm exec eslint tools/render-overlay-illustrations.mjs` : `LINT_TOOLS=0`. `remotion/` est hors du périmètre eslint du dépôt (`pnpm lint` = `app db tests tools types worker`) ; ses composants sont typés en TS, `react/prop-types` ne s'y applique pas.
- `node --check` du script de rendu : OK. Rendu réel des 6 scènes : toutes `✓ prores/yuva444p12le 1920x1080 16.00s`, rapport + manifeste d'insertion écrits, repli PNG déclenché pour les 6 (aucun échec bloquant).
- Contrôle visuel des aperçus : `compare-bars` (gagnant en cyan), `lowerIsBetter` (prix 4 $ et durée 9,5 h mis en avant), badge `−51 %`, compteur `680 000` en format `fr-FR`, placement en tiers supérieur ne couvrant pas la zone des sous-titres.
- Aucun fichier CapCut modifié : `capcut:overlay-insert` (qui exige CapCut fermé) n'a pas été lancé ; le brouillon reste inchangé. Aucune dépense, aucun service payant.

## Deuxième lot (même jour) : kind `stat-big`, 14 cartes, et blocage de la piste de fond

- **Nouveau kind générique `stat-big`** ajouté à `remotion/OverlayIllustrationsComposition.tsx` : un seul chiffre animé (`kicker`, `value`, `prefix` pour un `-`, `unit`, `decimals`, `suffix`, `caption`), plus sobre que `counter` (pas d'anneaux ni silhouettes) et adapté aux pourcentages signés et aux nombres isolés. Aiguillage ajouté ; `tsc` vert.
- **Manifeste porté à 14 cartes** : 8 nouvelles scènes (`auto-evolution` 15 h, `opus-vs-fable` −40 %, `messages-733`, `dijkstra-1956`, `lm-training-24h`, `reponse-89-min`, `sol-luna-prix` en `compare-bars` `lowerIsBetter`+`decimals` 2, `opus45-dix-mois`). Chaque valeur relue dans `.tmp/windows-0927.out`. **Contrôle de non-chevauchement** ajouté (les segments d'une même piste CapCut ne doivent pas se recouvrir) : les 14 fenêtres sont disjointes.
- **Rendu** : 14 MOV alpha 1920 × 1080 @ 30 + 14 aperçus PNG, tous exposés dans `/tools` (HTTP 201). Validation visuelle de `stat-big` (chiffre + unité alignés, soulignement accent) et de `sol-luna-prix` (LUNA 0,10 $ mis en avant, virgule décimale `fr-FR`).
- **Blocage structurel confirmé en lisant `tools/capcut-overlay-insert.mjs`** : l'insertion exige `source.tracks.some(type === "video")` et force `render_index + 1` + `has_alpha: true` (toujours par-dessus, jamais en base). Le brouillon `0927` ne contient **aucun média** (que des textes) : (a) l'insertion des cartes est refusée en l'état, (b) sans fond, les cartes alpha flotteraient sur la transparence. **Prévention** : avant d'incruster quoi que ce soit dans un brouillon sans vidéo, il faut un outil qui crée une **piste de fond opaque de base** (`render_index` minimal, `has_alpha: false`) — à écrire sur le même modèle de sécurité (verrou, empreinte, 4 miroirs, snapshots, aucune écriture manuelle des JSON).
