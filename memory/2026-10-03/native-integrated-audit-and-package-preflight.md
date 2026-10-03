# Audit natif intégré et précontrôle du paquet — 3 octobre 2026

## Faits vérifiés

- Le brief exige les 18 modules `/tools`, les deux pages Stickman, un installateur autonome et un flux CapCut complet. La matrice actuelle reste à **0/18 parités complètes**; aucun paquet issu de la source intégrée actuelle n’est encore qualifié.
- Handoffs web/QA/CLI/UI reçus avant validation native. Le web a rapporté la suite intégrée de contrats à 30/30, les tests persistance locale à 5/5, ESLint ciblé et `pnpm typecheck` avec code 0. La QA et le CLI ont gelé leurs fichiers.
- Sous `tools/local-process.mjs::runLocalCommand`, `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` a terminé avec **170 réussis, 0 échec, 1 ignoré**, code 0. Le test ignoré importe uniquement une sauvegarde D1 réelle via `TRACK_CONTENT_TEST_D1_SOURCE`; aucun chemin n’a été défini.
- `rustfmt --check` avait relevé un désordre d’import et des lignes trop longues dans `agent_cli.rs` et `storage.rs`. `rustfmt --edition 2024` a corrigé ces deux fichiers gelés sous un bail léger du scheduler; le contrôle ciblé sur `app.rs`, `ui_theme.rs`, `artifact_access.rs`, `agent_cli.rs`, `agent_contract.rs` et `storage.rs` passe maintenant.
- `git diff --check` global retourne 0; Git affiche uniquement ses avertissements de conversion LF/CRLF. Les 12 schémas `agent-*.schema.json` se parsènt correctement en PowerShell.
- Précontrôle runtime local : Node 22.23.3, Bun 1.3.5, Python 3.14.8; Python embarqué importe `vtracer` et Pillow 12.3.0; FFmpeg expose `libopenh264`; `whisper-cli.exe --help` démarre avec le backend CPU. Les deux modèles GGML existent sous `models/`. Le ZIP sera écrit dans un OutputRoot neuf; le relevé local indiquait 102 768 214 016 octets libres et huit processeurs logiques. Le scheduler fera la dernière admission RAM/CPU/verrous avant le build.

## Erreurs rencontrées, causes et corrections

1. Une recherche `rg` a référencé `memory/2026-10-03/native-release-package-r40.md`, chemin inexistant. Code 2, aucune écriture. Cause : nom de rapport supposé; le rapport r40 pertinent est `sites-integrated-validation.md`. Prévention : lister les chemins réels avant de préparer une commande multi-fichiers.
2. Une recherche `rg` a référencé `tools/resource-scheduler-cli.mjs`, chemin inexistant. Code 2, aucune écriture. Cause : supposition d’un fichier CLI séparé; l’API réelle `getResourceSchedulerStatus()` est exportée par `tools/resource-scheduler.mjs`. Prévention : vérifier d’abord les chemins avec `rg --files`.
3. Un précontrôle initial a essayé `import whisper, silero_vad` dans Python et a échoué avec `ModuleNotFoundError`. Ce n’est pas une dépendance du produit natif : le paquet utilise whisper.cpp (`tools/whisper/Release/whisper-cli.exe`) et ses modèles GGML/VAD; Python sert notamment à VTracer/Pillow. Cause : hypothèse prise à tort depuis le nom de capacité Speech. Correction : inspecter `Build-DesktopPackage.ps1`, puis tester les contrats réels (`import vtracer, PIL`, encodeur H.264 pris en charge et `whisper-cli --help`). Aucun paquet Python n’a été ajouté.
4. Le premier filtre FFmpeg ne recherchait que `libx264` et n’a pas montré ce nom. Cause : vérification trop étroite; le script de build accepte aussi `libopenh264`, présent dans le runtime. L’inspection complète des encodeurs a confirmé H.264, VP9 et AAC.
5. Le premier `rustfmt --check` ciblé n’était pas vert. Cause : formatage du lot CLI non vérifié avant handoff. `rustfmt` ciblé l’a corrigé; ajouter le contrôle ciblé au gel natif.

## Prévention et limites

- Pour les dépendances, lire le précontrôle du build et le chemin runtime réel avant d’essayer des imports supposés; ne pas installer de paquets ni changer de moteur pour contourner une hypothèse.
- Continuer à distinguer preuve de source, smoke de paquet antérieur, smoke du ZIP construit depuis le code actuel, interaction GUI et parcours CapCut humain.
- Le build et le smoke exact du prochain ZIP restent à faire. La validation visuelle Release, l’import réel du profil navigateur, la parité de chaque réglage/action, le parcours complet sur copie CapCut et la mesure complète restent ouverts; `/tools` ne peut pas être déclaré remplacé.
