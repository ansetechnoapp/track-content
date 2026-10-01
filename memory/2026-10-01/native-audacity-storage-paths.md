# Stockage des runs Audacity dans Track Content Desktop — 1 octobre 2026

## Faits observés

- Le runner natif démarrait `speech-removal-server.mjs` avec `TRACK_CONTENT_DESKTOP_DATA_DIR`, mais `audacity-pipeline-service.mjs` ignorait cette variable.
- Le registre des watchers, les fichiers des runs et les exports Audacity étaient donc calculés sous `process.cwd()/work/audacity-pipeline`. Dans un paquet installé, ce chemin pointe vers le dossier du programme et peut être en lecture seule ou partagé entre utilisateurs.
- Le serveur speech possédait déjà un routage Desktop vers `%LOCALAPPDATA%/TrackContent/Desktop/speech`; la voie Audacity était incohérente avec ce contrat.

## Cause confirmée

La racine du pipeline Audacity était figée à l’import du module à partir du répertoire courant. La route d’export Audacity reconstruisait séparément ce même chemin, sans passer par le service du pipeline.

## Résolution

- `audacity-pipeline-service.mjs` choisit `%LOCALAPPDATA%/TrackContent/Desktop/artifacts/audacity-pipeline` quand `TRACK_CONTENT_DESKTOP_DATA_DIR` est défini; le produit web garde `work/audacity-pipeline`.
- Le serveur exporte vers la racine retournée par `audacityPipelineRoot()` au lieu de reconstruire son chemin.
- Le contrat vérifie les deux racines avec des imports séparés et un dossier temporaire Desktop.

## Prévention

Les services appelés depuis Desktop doivent dériver leurs fichiers persistants du répertoire utilisateur transmis par `TRACK_CONTENT_DESKTOP_DATA_DIR`, jamais du répertoire d’installation. Les routes d’export doivent réutiliser le résolveur du service plutôt que dupliquer le chemin.

## Validation

- `pnpm exec node --test tests/audacity-pipeline-contract.test.mjs` : 6/6 réussis, dont le contrôle des racines natives et web.
- `node --check` via `pnpm exec` sur le service, le serveur et le test : réussite.
- `git diff --check` sur les fichiers modifiés : réussite; Git affiche uniquement ses avertissements de normalisation LF/CRLF.

## Limites

Ce changement corrige le stockage futur, mais ne migre ni ne déplace les anciens fichiers éventuellement présents sous `work/audacity-pipeline`. La surveillance continue, les variantes/transcriptions, leurs contrôles dans egui, l’application CapCut native et l’installateur restent à porter ou à valider.
