<!-- source: track-content-desktop · section: visual_research · skill_id: web_media_research_router -->

# Routeur Recherche Multi-Sources

Décompose le script ou le passage en beats concrets, sélectionne le bon canal de recherche (stock, archives, musées, SVG, YouTube, presse) et gèle des fichiers locaux réels avec SHA-256 et placements.

## Intention

Remplacer le B-roll générique par une illustration sémantique vérifiée, diversifiée (4 à 8 actifs/min) et directement intégrée à la timeline.

## Quand utiliser

Pour orchestrer l'illustration complète d'un script ou d'un chapitre en combinant plusieurs sources gratuites sans navigateur externe.

## Quand ne pas utiliser

Ne pas utiliser si la source exacte est déjà connue (appeler directement le skill de recherche ciblé).

## Commande CLI

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research web_media_research_router
```

## Consigne agent

Applique le skill 'Routeur Recherche Multi-Sources' : lis d'abord .agents/skills/tc-domain-media-research/references/web_media_research_router.md et memory/agents/10-recherche-medias-broll.md. Décompose le passage ou les passages non illustrés en beats concrets (action + sujet + cadrage + ambiance + orientation), choisis la source la mieux adaptée sans utiliser de navigateur externe, télécharge de vrais fichiers locaux dans medias/<folderId>/01_sources/ via pnpm run video:scene-media (video.scene-media-acquire ; pour Pixabay seul, sites submit <request.json> --execute-now) (zéro fiche idea/reference vide), déduplique avec image-phash et crée les placements exacts dans Visuels et Montage vidéo.

## Procédure détaillée

# Routeur de Recherche Média & Visuels (`web_media_research_router`)

## Objectif & périmètre

Ce skill orchestre la recherche visuelle d'un script ou d'un passage vidéo. Il découpe la narration en beats visuels de 3 à 6 secondes, sélectionne la famille de sources la plus pertinente (Stock vidéo, Wikimedia Commons, Internet Archive, Musées/NASA, icônes SVG Iconify, ou YouTube/Presse) et applique les règles anti-répétition avant d'importer les fichiers réels dans le hub média du projet.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
track-content-desktop --compact editing-studio script-visuals transfer --project <id> --composition <id>
track-content-desktop --compact sites submit <request.json> --execute-now
pnpm run video:scene-media --project-id <projet-... | folderId> --query "<action sujet cadrage>" [--role b_roll|a_roll] [--prefer video|image] [--duration-sec 5]
pnpm run video:scene-media --project-id <projet-... | folderId> --scenes-file <scenes.json | shot-list.v1.json> [--batch-name <nom>]
```

## Acquisition par lot (`video.scene-media-acquire`)

`pnpm run video:scene-media` enchaîne Pixabay (via `sites submit --execute-now`, clé gardée dans le Keyring), les archives publiques, la découpe, le contrôle visuel et les crédits. Une `shot-list.v1.json` du Directeur Visuel est lue telle quelle : seuls les plans `video_broll` et `reuse_archive` sont acquis (2 à 12 s).

Une URL externe directe (`sourceUrl`) est refusée sans licence vérifiée : fournir `licenseName` et `licenseUrl`, ou `useYtdlp` sur une source CC BY (NC, ND et SA refusées). Les scènes refusées figurent dans `unresolved` avec leur motif.

## Procédure étape par étape

1. **Découper le script en beats** : identifier chaque unité narrative de 3 à 6 secondes et définir le besoin visuel exact (preuve documentaire, B-roll d'ambiance, schéma vectoriel, archive historique).
2. **Router vers la bonne source** :
   - Ambiance/action moderne → `search_stock_video_public` (Pexels, Pixabay, Mixkit, Coverr).
   - Faits, cartes, portraits, schémas → `search_wikimedia_archives`.
   - Films historiques ou domaine public → `search_internet_archive`.
   - Espace, sciences, œuvres d'art CC0 → `search_open_museums_science`.
   - Pictogrammes et logos vectoriels → `search_svg_vectors_icons`.
   - Citations presse ou extraits YouTube → `search_web_factcheck_press` / `search_youtube_transcripts_clips`.
3. **Geler et importer** : stocker les fichiers réels localement avec SHA-256 et licence vérifiée, puis lancer `editing-studio script-visuals check` avant `script-visuals transfer`.

## Pièges à éviter & critères de vérification

- **Zéro image fixe prolongée** : varier les plans et sources d'un beat à l'autre.
- **Critère de validation** : `script-visuals check` passe sans média manquant ni licence ambiguë.

## Procédure opérationnelle complète

Utiliser ce skill comme point d'entrée dès qu'un agent doit illustrer un script, trouver des preuves documentaires ou préparer des médias visuels pour **VUES DU STUDIO → Visuels** et **Montage vidéo**.

### Règles non négociables

1. **Budget zéro strict** ([02-budget-automatisation.md](../../../../memory/agents/02-budget-automatisation.md)) : aucun paiement, aucune carte bancaire, aucun crédit consommé.
2. **Zéro navigateur externe** ([07-logiciel-de-bureau.md](../../../../memory/agents/07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé)) : Chrome/Edge externes, Playwright/Puppeteer/Crawl4AI autonomes sont **interdits**. Utiliser uniquement les scripts HTTP/API (`tools/media-archive-search.mjs`, `tools/web_research_py.py`, `tools/openverse-image-search.mjs`) ou le **CEF intégré (`chrome_sites`)** via `agent-control.mjs`.
3. **Fin du « papier peint »** ([10-recherche-medias-broll.md](../../../../memory/agents/10-recherche-medias-broll.md#exigences-éditoriales--diversité-correspondance-sémantique-et-anti-répétition)) :
   - **4 à 8 actifs visuels distincts par minute** de narration.
   - **Max 2 réutilisations** d'un même média dans toute la vidéo, jamais consécutives ni dans le même chapitre.
   - **Image fixe (Ken Burns)** plafonnée à **4–6 secondes** consécutives.
   - Requête sémantique concrète (**action + sujet + cadrage + ambiance + orientation**), jamais un paysage générique passif pour un fait technique ou dramatique.
4. **Fin des fiches vides (`0 placements` / `idea` / `reference`)** : toute recherche d'illustration doit aboutir à des fichiers locaux réels dans `medias/<folderId>/01_sources/{images|b-roll}/` avec `media_path`, `media_sha256`, provenance et placement calé sur `Composition`.
5. **Nouvelle recherche dans une autre chronologie** : chaque nouvelle recherche visuelle (2ᵉ, 3ᵉ passe, etc.) doit être importée et présentée dans **une autre chronologie** (`--composition-id <id>` ou `--new-chronology`), jamais mélangée dans la chronologie d'une recherche antérieure. Les pistes peuvent ensuite être copiées ou transférées d'une chronologie à une autre (et vice versa) depuis le menu d'actions de piste (`⋮`).

### Matrice de routage immédiat (quel skill charger)

| Type de beat narratif | Skill à charger | Voie principale (zéro friction) |
|---|---|---|
| Scène contemporaine générique (bureau, route, laboratoire, sport, nature, lifestyle) | [`search_stock_video_public`](search_stock_video_public.md) | `sites` API Pixabay (si `preflight` = `ready`) → CEF `broll-search`/`broll-collect` (Pexels, Pixabay, Mixkit, Coverr) |
| Lieu réel précis, portrait historique, carte, photo d'époque, schéma encyclopédique | [`search_wikimedia_archives`](search_wikimedia_archives.md) | `node tools/media-archive-search.mjs --provider wikimedia` (sans clé, licences filtrées) |
| Film d'archive, bande d'actualité, industrie/science rétro, Prelinger | [`search_internet_archive`](search_internet_archive.md) | `node tools/media-archive-search.mjs --provider internet-archive` + coupe FFmpeg HTTP directe (`-ss ... -t ...`) + `scene-detect` |
| Espace, science, fusées, tableaux/gravures CC0, photos d'art ou CC0 générales | [`search_open_museums_science`](search_open_museums_science.md) | `media-archive-search.mjs` (`nasa`, `met-museum`, `art-institute-chicago`) + `openverse-image-search.mjs` |
| Pictogramme, icône UI, logo tech, diagramme vectoriel pour Niveau 2/3 (`GraphicClip` / `gsap_local`) | [`search_svg_vectors_icons`](search_svg_vectors_icons.md) | `media-archive-search.mjs --provider iconify --output-svg ...` (inclut nettoyage `svgo`) |
| Citation vidéo, extrait parlé, transcription minutée, film/réplique de référence | [`search_youtube_transcripts_clips`](search_youtube_transcripts_clips.md) | `web_research_py.py yt-search / yt-transcript` (`youtube-transcript-api` + `yt-dlp`) ; Clip.Cafe = `reference_only` |
| Vérification d'un fait, date, article de presse, contexte avant de chercher un visuel | [`search_web_factcheck_press`](search_web_factcheck_press.md) | `web_research_py.py web-search / web-extract` (`ddgs` auto/bing + `trafilatura`) + Wikipedia API |
| Scène impossible à filmer ou illustration stylisée sur mesure (Niveau 4) | [`google-flow-images`](../../google-flow-images/SKILL.md) | Google Flow dans CEF intégré |

### Commande rapide batch A-roll & B-roll (voie recommandée zéro script jetable)

Ne **jamais** écrire un script Python jetable dans `%TEMP%` pour récupérer ou recadrer des images/vidéos. Utiliser le pipeline permanent unifié (`video.scene-media-acquire`) qui interroge Pixabay Vidéo/Photo API en CLI directe (`sites submit --execute-now`) + Wikimedia + NASA + Internet Archive + Library of Congress + Musées CC0, découpe les vidéos en `3–8 s` sans coupure interne (`PySceneDetect`), gère l'A-roll avec audio conservé (ou nettoyage de silences `clean-aroll`), vérifie le `pHash` / contraste et génère une planche-contact PNG :

```powershell
# Scène rapide (vidéo B-roll HD prioritaire, repli image libre automatique)
pnpm run video:scene-media --project-id <folderId> --query "cleanroom engineer silicon wafer macro" --role b_roll --prefer video --duration-sec 5 --batch-name test-scene

# Lot complet multi-scènes (1 à 100 scènes B-roll + A-roll) ou directement depuis plan-route
pnpm run video:scene-media --project-id <folderId> --scenes-file project/<folderId>/production/media/scenes.json --batch-name acte-01
pnpm run video:scene-media --project-id <folderId> --from-routing project/<folderId>/production/media/routing.json --batch-name acte-01
```

`--scenes-file` accepte aussi une `shot-list.v1.json` (plans `video_broll` et `reuse_archive` seulement). Une `sourceUrl` directe est refusée sans `licenseName` + `licenseUrl`, sauf `useYtdlp` sur une source CC BY.

### Pipeline obligatoire en 6 étapes

1. **Analyser le script** : découper chaque passage en beats de 2 à 6 s (`start_us` → `end_us`, `act_id`, `visual_role`, `target_medium`, `visual_brief`) via [`script_to_video_pipeline`](../../tc-domain-pipeline-and-audit/references/script_to_video_pipeline.md) et vérifier d'abord si `medias/<folderId>/` contient déjà un média réutilisable.
2. **Construire une table de routage automatique** via `node tools/script-visuals-orchestrator.mjs plan-route --input <passages.json> --output <routing.json>`.
3. **Chercher et filtrer** via le skill spécialisé : 3–5 candidats max par beat, rejeter sponsorisés/payants/NC/ND, vérifier l'orientation (`16:9` ou `9:16`) et noter les contenus générés par IA (Google Flow CEF + `flow-collect` pour `flow_image`).
4. **Acquérir et geler dans le hub** : préparer un manifeste `track-content-media-acquisition-v1` (max 20 médias par manifeste) et exécuter :
   ```powershell
   pnpm run video:media-research --manifest project/<folderId>/production/<nom>.json --local-project-id <folderId> --acquire
   ```
   puis `node tools/script-visuals-orchestrator.mjs ingest-acquired --input <acquired.json> --project-id <uuid> --expected-revision <rev> --output <import.json>`.
5. **Contrôler visuellement, animer et dédupliquer** : `ingest-acquired` vérifie SHA-256 et `image-phash` (`tools/web_research_py.py image-phash`). Aucun placement image ne peut rester fixe (`STATIC_IMAGE_FORBIDDEN`) : tout `ImageClip` transféré doit être animé (`keyframes`, `slow_zoom` ≤ 6 s ou `GraphicClip` motion superposé).
6. **Injecter, valider et prévisualiser** : exécuter `editing-studio script-visuals import`, `transfer-all --confirm`, animer via `timeline edit`, valider `editing-studio script-visuals check <project-id>` (0 erreur), puis rendre un preview borné via `editing-studio timeline preview <request.json>` (`240p` puis inspecter les images extraites) avant le 1080p final. Voir aussi [`memory/agents/13-pipeline-script-vers-video.md`](../../../../memory/agents/13-pipeline-script-vers-video.md).
