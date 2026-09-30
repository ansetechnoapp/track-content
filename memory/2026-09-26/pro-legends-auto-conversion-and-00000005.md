# Conversion automatique des légendes Pro et création du projet 00000005 — 26 septembre 2026

## Contexte

Démarrage du projet `00000005` (titre exact `0925`) sur un brouillon CapCut existant déjà chargé (timeline prête). L’utilisateur a demandé : (1) d’appliquer l’outil « Transformer les légendes automatiques en textes standards », (2) d’inscrire une règle durable — dès qu’un agent détecte des légendes Pro dans CapCut, il doit automatiquement lancer la conversion en textes standards si elle n’a pas encore été appliquée, (3) de faire le montage dynamique avec illustrations et animations Remotion illustrant les propos en direct, sans jamais utiliser le navigateur, avec des scripts réutilisables.

## Faits observés

- Brouillon CapCut `0925` : `draftId AC58AB6D-0E56-48b5-AF45-E4E7A58BF8CD`, 133,9 s, 30 fps, canevas 1920 × 1080 (ratio `original`, horizontal 16:9), schéma 360000, CapCut 9.5.0.
- Avant conversion : 2 pistes — 1 vidéo (1 segment, MP4 `Ma stratégie_orie_….mp4`) + 1 texte de 84 segments.
- Les 84 textes portaient tous les marqueurs de légendes automatiques Pro : `recognize_task_id`, `group_id`, `language` (84/84). Aucun matériau `subtitles` : la détection par matériaux seuls aurait raté ce brouillon ; ce sont les marqueurs sur les textes qui confirment les légendes Pro.
- Contenu de la narration (extrait) : « dans cette vidéo je vais vous expliquer en détail et surtout vous montrer ma stratégie pour obtenir mes 1000 premiers utilisateurs sur mon application Reneau » — explainer 2 min 14 sur la croissance d’une app.

## Cause confirmée (blocage de création)

Le `preview`/`create` de `tools/project-dossier-manager.mjs` exécute un audit bloquant. L’audit refusait : « 00000004: le nom CapCut diffère du titre Studio. » Le brouillon CapCut lié au projet `00000004` (draftId `FB9D2FFD-4FD3-48BF-8838-41C894F49AEA`) avait été renommé sur disque en `Formation-Codex-prise-en-main-en-1-minute-1790343400326-b9dea66d` (visible dans l’inventaire CapCut sous le libellé « Formatio…b9dea66d »), alors que le titre Studio restait `Formation Codex — prise en main en 1 minute`. C’est exactement le cas « liaison à corriger » décrit dans `memory/2026-09-07/studio-capcut-link-integrity.md` : aucun contournement automatique autorisé.

## Résolution appliquée

1. **Règle durable ajoutée** dans `AGENTS.md` (section « Règles CapCut et vidéo », numérotée « 2 » lors de cette intervention et devenue « 3. Règles CapCut et vidéo » après l’ajout de la section « 1. Communication honnête et raisonnée », nouvelle sous-section « Légendes Pro et conversion automatique ») : détection des légendes Pro (matériaux `subtitle` avec `recognize_task_id` ou textes portant ces marqueurs) → conversion automatique obligatoire via le service `tools/capcut-caption-conversion-service.mjs` (`/tools?tool=reuse`), sauf si déjà appliquée (piste `Track Content · Textes standards ·` présente et `needsSimpleTextRepair: false`).
2. **Conversion réelle sur `0925`** : pré-contrôle vert (CapCut fermé, 84 légendes, schéma supporté), puis `POST /api/capcut/caption-conversion/projects/AC58AB6D-…/apply` avec `operationId: caption-conversion-0925-20260926-auto`. Vérifié sur disque : 3 pistes après opération — vidéo d’origine intacte (visible), légendes Pro d’origine 84 segments masqués (données conservées), nouvelle piste `Track Content · Textes standards · c6dd97c5c20a` avec 84 textes standards visibles sans marqueurs Pro. Idempotence revalidée par second pré-contrôle (`existingTrackId` renseigné, `needsSimpleTextRepair: false`).
3. **Réparation approuvée par l’utilisateur** du renommage `00000004` : snapshot préalable dans `work/backups/capcut-00000004-rename-20260926/`, remplacement des 50 occurrences de l’ancien nom dans 7 fichiers (`draft_content.json`, `.bak`, `draft_meta_info.json`, `template-2.tmp` + miroirs `Timelines/7C013633-…/`), renommage du dossier CapCut vers le titre exact Studio, `draftId` inchangé, zéro occurrence résiduelle.
4. **Création du projet** : `preview` (identifiant annoncé `00000005`, brouillon exact `0925` détecté pour liaison) puis `create` — dossier `project/00000005/`, Studio `projet-2152ed50-75a9-479e-91f4-1517190770c9` lié à `AC58AB6D-0E56-48b5-AF45-E4E7A58BF8CD`. Audit final : 5 dossiers ↔ 5 projets Studio, zéro erreur.

## Prévention à conserver

- La détection des légendes Pro ne doit pas se limiter aux matériaux `subtitles` : lire aussi les marqueurs sur les textes de la piste texte.
- Un audit bloquant du gestionnaire de dossiers est un signal de divergence réelle : diagnostiquer, demander la décision de l’utilisateur, puis corriger avec snapshot — jamais contourner.
- Toute écriture dans un brouillon CapCut exige CapCut fermé, snapshot, écriture ciblée et vérification des 4 miroirs.
- Le renommage d’un brouillon lié doit couvrir dossier + `draft_name` + toutes les occurrences internes (50 occurrences dans 7 fichiers pour `00000004`).

## Validation réalisée

- Pré-contrôle et second pré-contrôle de conversion : `ready: true`, puis `existingTrackId: 510B9065-4184-5C22-80FC-9B5AC08D5FCA`, `needsSimpleTextRepair: false`.
- Lecture directe de `draft_content.json` : 168 textes au total = 84 légendes Pro masquées + 84 textes standards sans marqueurs (0 `recognize_task_id`/`group_id`/`language` côté conversion).
- `bun tools/project-dossier-manager.mjs audit` : `{ localDossierCount: 5, studioProjectCount: 5, errors: [] }`.
- Restauration possible : snapshot complet des 7 fichiers modifiés dans `work/backups/capcut-00000004-rename-20260926/`.

## Complément — montage overlay livré (même journée)

### Faits observés et livrés

- Narration extraite : 84 segments horodatés → [project/00000005/production/narration-timeline.json](../../project/00000005/production/narration-timeline.json).
- 4 scènes d’illustration Remotion (compteur 1000 utilisateurs, badge jour 20/90, escalier 5/100/1000+, carte Apple en attente) rendues en ProRes 4444 alpha réel (`yuva444p12le`), positions latérales basses validées sur frames composées (visage jamais couvert).
- Insertion CapCut protégée réussie : nouvelle piste `Track Content · 0925 · Illustrations dynamiques`, 4 segments aux positions absolues 0,4 / 7,9 / 17,8 / 94,8 s, médias MOV copiés dans le brouillon, 4 miroirs synchronisés, pistes existantes intactes (`existingTracksUntouched: true`). CapCut rouvert ensuite par l’utilisateur sans altérer l’état disque (relecture confirmée).
- Aperçu composé livré : `public/demos/00000005-overlay-preview.mp4` (133,87 s, 0 erreur de décodage, incrustations visibles uniquement dans leurs fenêtres).

### Scripts réutilisables créés et inscrits (package.json + registre + README)

- `video.overlay-render` → `pnpm run video:overlay-render -- --project <id>` : rend Remotion des scènes du manifeste en MOV alpha, vérifie ffprobe, génère le manifeste d’insertion (fusion par scène).
- `capcut.overlay-insert` → `pnpm run capcut:overlay-insert -- --manifest <chemin>` : insertion positionnée protégée (verrou, empreinte, snapshots, miroirs, rollback) — extension du pattern production-export aux placements absolus et aux MOV.
- `video.overlay-preview` → `pnpm run video:overlay-preview -- --project <id>` : aperçu composé (segments par fenêtre + concat par filtre).

### Causes confirmées (leçons techniques)

- ProRes alpha Remotion : sans `imageFormat: "png"` ET `pixelFormat: "yuva444p10le"` explicites, le rendu sort en `yuv422p12le` sans alpha (défaut écrasant) — l’incrustation aurait tout masqué.
- Un MOV alpha se valide par extraction du canal (`ffmpeg -vf alphaextract`) : contenu visible = alpha correct.
- Le demuxer `concat` de ce build ffmpeg casse (NAL units) sur l’accumulation de segments MP4 découpés longs ; le FILTRE `concat` en une seule commande fonctionne — à condition que les étiquettes de flux soient exactement `[index:v][index:a]` avec l’index réel d’entrée.
- ffmpeg-static de la machine : pas de `libx264` (utiliser `libopenh264`), pas d’encodeur JPEG (utiliser PNG).
- La vidéo source `0925` est réellement en 1280×720 à 25 i/s sur disque (F:) alors que le canevas CapCut est 1920×1080 30 i/s : les overlays sont rendus au format canevas.

### Prévention

- Toute nouvelle production overlay suit la chaîne manifeste → rendu → insertion → aperçu documentée dans `tools/video-production/README.md`.
- Ne jamais concaténer des segments découpés avec le demuxer ; préférer le filtre `concat` en une commande.

### Complément — liaison Studio de `00000004` rétablie

Après la réparation du nom CapCut, l’audit signalait encore deux écarts : la liaison Studio (`capcutDrafts`) avait été vidée côté D1 (le dépôt détache la liaison quand le nom réel diverge, conformément à la réparation de démarrage). Rétablie via l’API officielle (`PUT /api/content-production/projects/<id>` avec `capcutDrafts` restauré, label = titre exact, même titre Studio, revision serviteur — le serveur incrémente lui-même). Le premier essai échouait en `409 RevisionConflict` car le payload incrémentait `revision` en plus. Audit final : 5 dossiers ↔ 5 projets Studio, zéro erreur, prochain identifiant `00000006`.
