# Intégrité du module reuse empaqueté

## Faits observés

Le module `reuse` expose le préflight et l’application de conversion des légendes Pro. Les scripts étaient présents dans le paquet parce que l’assembleur copie tout `tools`, mais ils ne figuraient ni parmi les fichiers hachés ni parmi les tests runtime chargés depuis l’installation.

## Cause confirmée

`Build-DesktopPackage.ps1` maintenait une liste manuelle de fichiers critiques. Elle couvrait les autres parcours CapCut concernés, mais omettait `capcut-caption-native-runner.mjs` et `capcut-caption-conversion-service.mjs`. Le test existant de ces scripts importait les sources workspace directement; il ne vérifiait pas les fichiers installés.

## Résolution appliquée

- Ajouter le runner et le service aux empreintes `desktop-package.json` (35 fichiers critiques au total dans r22).
- Vérifier dans le smoke la présence des scripts, les actions `capcut.caption-conversion-preflight` et `capcut.caption-conversion-apply` dans `tool reuse`, puis exécuter les quatre tests avec `TRACK_CONTENT_TEST_PACKAGE_ROOT` pointant vers l’installation temporaire.
- Le statut natif du module précise que le paquet et son installateur passent sur fixtures, sans prétendre qu’un brouillon réel ni l’action visuelle GUI sont validés.

## Prévention à conserver

Toute action annoncée dans le catalogue doit être vérifiée dans le paquet final : scripts requis présents, empreintes critiques calculées, IDs allowlistés et tests exécutés depuis l’installation. Les tests d’écriture CapCut gardent une fixture isolée et exigent l’approbation Desktop; ne pas employer un draft utilisateur pour le smoke.

## Validation

- `pnpm exec node --test tests/capcut-caption-native-runner.test.mjs` : 4 réussis, 0 échec. La même suite passe avec `TRACK_CONTENT_TEST_PACKAGE_ROOT` pointant sur le dossier installé r21; le smoke r22 la répète après installation temporaire.
- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 115 réussis, 0 échec, 1 ignoré.
- Paquet r22 : 7-Zip, `test-runtime-package.ps1` et `test-installers.ps1` passent. Les tests couvrent parser fermé, conversion idempotente, refus d’écriture sans approbation, sauvegarde avec hash et refus d’écrasement.
- Aucun brouillon CapCut réel n’a été utilisé. Conversion sur copie réelle et vérification visuelle egui restent à faire.
