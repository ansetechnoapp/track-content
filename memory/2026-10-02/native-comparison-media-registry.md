# Sélection du registre média dans Comparaison

## Contexte

Le 2 octobre 2026, le portage Desktop du module Comparaison a reçu un sélecteur des médias vidéo du registre, limité au projet actif.

## Symptôme observé

La suite Rust a révélé qu’une référence de registre non-fichier telle que `workflow:clip-a` devenait le nom de fichier affiché de la source A/B, alors que son chemin local restait correctement vide.

## Cause confirmée

`PathBuf::file_name()` découpe aussi des chaînes de référence logique non absolues; le code utilisait ce résultat comme nom de fichier, même quand `source_ref` n’était pas un chemin de fichier local.

## Résolution

- La sélection parcourt uniquement les entrées `video` du catalogue déjà chargé pour le `projectId` courant; la recherche couvre le libellé, l’identifiant et la référence.
- Le choix conserve le `mediaId`, invalide les mesures/hash antérieurs, et ne transforme une référence en chemin local que si elle est absolue.
- Le nom affiché provient de la base du chemin uniquement pour une référence absolue; sinon, il reste le libellé média.
- Le catalogue et les documents de parité indiquent maintenant que cette sélection est faite et conservent les intégrations manquantes distinctes.

## Prévention

Ne jamais inférer un chemin local ou un nom de fichier depuis une référence d’artefact/logique. Les références non locales doivent rester des identifiants jusqu’à sélection explicite d’un fichier local.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 113 réussis, 0 échec, 1 ignoré. Le test de référence `workflow:clip-a` confirme un chemin local vide et le libellé `Clip A`.
- Aucun média utilisateur ni projet CapCut n’a été modifié. Le sélecteur n’a pas encore été essayé dans l’interface Release.

## Limites

La sélection/liaison média est implémentée, mais l’aperçu audio/intro, l’écriture append-only CapCut, l’historique complet du module et la parité `/tools` restent à traiter. Le sélecteur d’images ne remplace pas l’import explicite avant l’aperçu.
