# Accès aux résultats du module Animation des captures

## Faits observés

- Le runner natif enregistre l’empreinte SHA-256, le format MIME, la référence Desktop et le projet pour les captures JPEG et rendus MP4.
- L’écran egui d’Animation des captures lisait la capture entière et la décodait sur le fil UI lors de l’affichage; sa copie utilisait `std::fs::copy` après un test séparé d’existence. Cette copie ne consommait pas l’empreinte du runner et le contrôle d’existence pouvait perdre une course avec la création d’un autre fichier.

## Cause confirmée

L’écran utilisait une implémentation locale d’aperçu/export, au lieu du worker commun des artefacts vérifiés.

## Résolution

- Conversion des résultats du runner en références d’artefact liées au `projectId`, avec obligation d’une référence, d’un type MIME et d’un SHA-256 hexadécimal valide.
- Aperçu image délégué au worker partagé : chemin canonique sous le stockage Desktop, empreinte vérifiée avant décodage borné à 20 Mio et 24 mégapixels, puis retour egui asynchrone.
- Copie déléguée à l’export par blocs de 64 Kio du worker, avec empreinte SHA-256 et création exclusive pour empêcher tout écrasement, y compris en cas de course.
- Les changements de projet ou de capture écartent l’aperçu arrivé en retard. Les résultats des autres écrans ne sont pas affectés.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 110 réussis, 0 échec, 1 ignoré; comprend le rejet d’un projet divergent et d’une empreinte absente ou invalide.
- `git diff --check` passe pour les fichiers de cette correction.
- Aucun brouillon CapCut réel n’a été ouvert ou modifié.

## Limites et prévention

Le paquet r16 inclut cette correction et son installation temporaire, son démarrage GUI/SQLite, sa CLI et sa désinstallation passent. Le smoke n’exerce pas les boutons de cet écran et la GUI n’a pas été inspectée visuellement; le module Animation des captures reste partiel et la matrice `/tools` n’est pas complète.
