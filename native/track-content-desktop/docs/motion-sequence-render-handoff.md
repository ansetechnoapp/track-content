# Contrat d’intégration du rendu WebM Motion

> **Archive historique, remplacée le 7 octobre 2026.** Ce document décrit l’ancien runner Remotion et ses contrats de paquet; ne pas suivre les noms de variables ou les étapes de rendu ci-dessous. Les compositions Motion sont maintenant rendues par HyperFrames. Pour l’architecture active, consulter [le guide de production vidéo](../../../tools/video-production/README.md), `tools/motion-sequence-desktop-runner.mjs` et `tools/hyperframes-render-service.mjs`.

Le runner fournit le moteur d’export des 53 séquences historiques; la GUI native garde la création de demande, l’approbation et l’enregistrement SQLite du reçu.

## Commandes enregistrées

- `video.motion-sequence-preflight` — lecture seule, entrée requise `requestPath`, exécute `node tools/motion-sequence-desktop-runner.mjs --preflight-only --request <fichier-json>`.
- `video.motion-sequence-render` — risque `render`, confirmation Desktop obligatoire, `registerProjectArtifacts: true`, `gracefulCancellation: true`; exige `requestPath` et le `preflightRequestSha256` reçu; bail `render`, 4 096 Mio estimés, 3 threads CPU, verrou `heavy-render`; exécute le même runner sans `--preflight-only`.
- Alias pnpm : `video:motion-sequence-preflight` et `video:motion-sequence-render`.

## Demande native v1

La GUI enregistre une demande fermée dans `%LOCALAPPDATA%\TrackContent\Desktop\agent-inputs`. Le projet natif écrit uniquement des données versionnées, jamais du code ni un chemin choisi par l’agent :

```json
{
  "format": "track-content-motion-sequence-render-v1",
  "schema_version": 1,
  "request_id": "UUID-v4",
  "project_id": "projet-natif",
  "expected_revision": 1,
  "snapshot": {
    "schema_version": 1,
    "project_id": "projet-natif",
    "selected_key": "intro",
    "montage": [],
    "format": "9:16",
    "active_view": "editor",
    "drafts": {}
  }
}
```

Le snapshot est celui de `MotionSnapshot` (`motion.rs`); les champs `drafts` peuvent être produits par le modèle Rust. La CLI relit le projet approuvé depuis `TRACK_AGENT_ARTIFACT_PROJECT_ID`, vérifie `expected_revision`, contrôle le catalogue et les assets dans le dossier hashé du projet, puis refuse les champs inconnus, liens symboliques et chemins sortant de Desktop. La requête doit être un fichier ordinaire directement sous `agent-inputs`.

## Sorties et point de raccordement

Le précontrôle renvoie une ligne JSON `track-content-motion-sequence-preflight-v1`, avec `request_id`, `project_id`, `expected_revision`, `request_sha256` (empreinte exacte des octets du fichier) et `snapshot_sha256` (SHA-256 de `JSON.stringify(snapshot)`), puis `scene_keys`, `duration_seconds`, `frame_count`, `width`, `height`, `fps`, `output_directory`, ressources, estimation disque et versions/capacités locales. Il ne crée pas le WebM ni ne lance Chromium. Desktop doit garder le `request_sha256` de l’approbation et le fournir à `video.motion-sequence-render` comme `preflightRequestSha256`; le runner refuse avant le rendu si le fichier a changé, puis revérifie la même empreinte après admission au bail.

Le rendu renvoie une ligne JSON `track-content-motion-sequence-render-v1` :

```json
{
  "format": "track-content-motion-sequence-render-v1",
  "schema_version": 1,
  "request_id": "UUID-v4",
  "project_id": "projet-natif",
  "expected_revision": 1,
  "request_sha256": "...",
  "snapshot_sha256": "...",
  "scene_keys": ["intro"],
  "file_name": "motion-studio-intro.webm",
  "file_path": "...\\artifacts\\motion-sequence-renders\\<hash24>\\render-<request-id>\\motion-studio-intro.webm",
  "mime_type": "video/webm",
  "size_bytes": 123456,
  "sha256": "...",
  "width": 720,
  "height": 1280,
  "fps": 30,
  "frame_count": 45,
  "duration_seconds": 1.5,
  "started_at": "2026-10-03T12:00:00.000Z",
  "completed_at": "2026-10-03T12:00:10.000Z",
  "resources": { "profile": "render", "memoryMiB": 4096, "cpuThreads": 3, "locks": ["heavy-render"] }
}
```

## Raccord SQLite et propriétaire du reçu

Le type `SavedOutputs` déjà présent dans `native/track-content-desktop/src/motion.rs` est `{ operation: OperationRecord, artifact: ArtifactRecord, result_dir: PathBuf }`. Il sert actuellement à l’action `export_motion_configuration`, qui sauvegarde uniquement `motion-studio-projet.json`; il ne faut pas le réutiliser tel quel pour déclarer le WebM rendu. `OperationRecord` et `ArtifactRecord` viennent de `storage.rs` et `Database::save_operation_and_artifact()` enregistre l’opération et l’artefact ensemble. Le `MotionExportRequest` actuel ne représente pas cette demande runner : il n’a ni `format` ni `request_id` et refuse les champs inconnus. Ajouter un DTO de rendu dédié au lieu de le désérialiser avec `MotionExportRequest`.

Le flux à raccorder appartient au workspace Motion de `app.rs` et au domaine Motion de `motion.rs`; le runner reste propriétaire du rendu et de son reçu JSON. L’ordre doit être : (1) la GUI écrit le snapshot v1 en fichier JSON neuf avec `create_new` et `sync_all`; (2) elle exécute le préflight et garde ses deux empreintes; (3) après approbation Desktop fraîche, elle lance le rendu avec l’exact `request_sha256` précontrôlé; (4) après succès seulement, une fonction dédiée dans `motion.rs` vérifie que `request_sha256` et `snapshot_sha256` du reçu sont ceux approuvés, puis revalide le `request_id`, `project_id`, `expected_revision` courant, la racine Desktop, le type de fichier, la taille et le SHA-256 du fichier; (5) cette fonction crée l’`OperationRecord` et l’`ArtifactRecord`, puis renvoie `SavedOutputs`; (6) la GUI rafraîchit Opérations et résultats et rend le WebM consultable.

Le DTO `MotionWebmOutput` à désérialiser depuis la ligne JSON finale contient : `format`, `schema_version`, `request_id`, `project_id`, `expected_revision`, `scene_keys`, `file_name`, `file_path`, `mime_type`, `size_bytes`, `sha256`, `request_sha256`, `snapshot_sha256`, `width`, `height`, `fps`, `frame_count`, `duration_seconds`, `started_at`, `completed_at`, `output_directory`, `resources` et `estimated_disk`. Après succès de la tâche — avant d’afficher l’export comme terminé — la GUI appelle une fonction dédiée comme `motion::save_render_receipt(&output)`. Celle-ci compare les deux empreintes à celles du préflight approuvé, revalide la révision et l’identité puis crée un seul artefact WebM; `SavedOutputs` peut ensuite contenir `operation`, `artifact` et le dossier final comme pour l’export de configuration.

Pour le WebM, `OperationRecord.outputs` doit référencer l’`artifact_id`, le chemin et l’empreinte; ses `settings`/`inputs` doivent garder le `request_id`, la révision, les clés de séquences, le snapshot SHA-256, les dimensions, la cadence, le nombre d’images et la durée. L’artefact utilise `tool_id: "motion"`, `kind: "render"`, `mime_type: "video/webm"`, `storage_ref: file_path` et `sha256` du runner. Rejeter tout reçu périmé ou d’identité différente avant l’écriture SQLite. En cas d’annulation ou d’échec, ne pas écrire d’artefact; inscrire l’état terminal et l’erreur dans l’opération Desktop. Aucun reçu SQLite de succès n’existe tant que la validation du WebM n’a pas réussi.

## Contrôles du runner

Le montage conserve l’ordre des clés, le texte et la durée de chaque scène, les réglages visuels de la scène sélectionnée et son audio. Une vidéo source n’est utilisée que pour `house-5s-pro` dans la vue éditeur; les images n’étaient pas consommées par l’ancien export WebM. Les dimensions historiques sont 1280×720, 720×720 ou 720×1280, toujours à 30 i/s.

Le préflight exige les versions Remotion déclarées, FFmpeg avec VP8/VP9/Opus selon le cas, FFprobe, et le Chromium Headless Shell configuré par `TRACK_CONTENT_DESKTOP_REMOTION_CHROME_PATH`. Remotion télécharge son navigateur si `browserExecutable` vaut `null`; le runner échoue donc avant rendu si ce chemin n’est pas présent et ne déclenche aucun téléchargement. Les médias sont servis au renderer via un port loopback temporaire, une URL à jeton aléatoire et des plages HTTP; le serveur est fermé en sortie. Le rendu prend le bail partagé, inscrit les PID Chromium/FFmpeg au bail et leur transmet l’environnement du bail. Le registre active `gracefulCancellation`, qui transmet le marqueur d’arrêt du gestionnaire Desktop au runner; le runner le relie au `cancelSignal` Remotion. FFprobe contrôle codec, images réellement lues, durée, dimensions, cadence et alpha; FFmpeg décode ensuite tout le WebM, avec ses PID enregistrés au même bail. Une annulation détruit le rendu partiel et le dossier de travail.

Le test léger `tests/motion-sequence-render-core.test.mjs` valide le contrat pur. `tests/motion-sequence-render-runtime-smoke.mjs` produit un rendu de 90 images depuis un snapshot synthétique, observe un PID Chromium/FFmpeg enregistré, contrôle la sortie indépendamment avec FFprobe, puis annule un second rendu de 8 secondes et vérifie le nettoyage du reçu partiel, du dossier de travail et du bail. Le packager copie les dossiers `tools/` et `remotion/`, mais la liste `$runtimeValidationTests` de `native/track-content-desktop/packaging/Build-DesktopPackage.ps1` ne contient pas encore ce test, et `test-runtime-package.ps1` ne l’appelle pas; le propriétaire du paquet doit l’ajouter explicitement avant d’en attendre la preuve dans un ZIP. Il n’a pas encore été exécuté ici parce que ce checkout ne fournit pas le Chromium Headless Shell installé. Ne pas déclarer le module complet ou le paquet conforme avant ce smoke, le raccord SQLite et la vérification de la GUI.
