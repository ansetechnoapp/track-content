# Alignement du registre d’artefacts sur le catalogue natif — 1 octobre 2026

## Contexte

Continuer la migration intégrale de `/tools` vers Track Content Desktop et vérifier les contrats transversaux du catalogue des 18 modules.

## Fait observé et cause

`native/track-content-desktop/src/tool_catalog.rs` recense 18 modules. Le service partagé `tools/tool-artifact-service.mjs` n’acceptait jusque-là que 15 identifiants; les modules natifs `scripts`, `dossiers` et `media` échouaient donc à l’enregistrement des résultats avec « Outil d’origine invalide ».

## Résolution

- Autoriser `scripts`, `dossiers` et `media` dans le registre partagé des artefacts.
- Étendre le test API à 18 identifiants et lui faire lire `tool_catalog.rs` pour comparer les deux ensembles.
- Ajouter un contrôle confirmant qu’un identifiant de module inconnu reste refusé.

## Prévention

Le test de contrat garde désormais le registre d’artefacts aligné avec les modules du catalogue Rust. Toute modification de leur liste doit mettre à jour le contrat testé; les identifiants inconnus restent bloqués.

## Validation

`pnpm exec node --test tests/tool-artifact-catalog.test.mjs tests/tools-cockpit-contract.test.mjs tests/capcut-media-source.test.mjs` : 11/11 réussis, dont l’acceptation des 18 modules, leur égalité avec le catalogue natif et le rejet d’un module inconnu. La suite a aussi révélé une assertion cockpit qui cherchait la constante XOR dans le serveur après son extraction vers `tools/capcut-media-source.mjs`; le contrat lit maintenant cet adaptateur et son intégration. `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml -- --skip imports_real_project_production_to_a_temporary_desktop_copy_when_configured` : 95 réussis, 0 échec, 1 ignoré, 1 filtré.

## Limites

Ce test valide l’API d’artefacts web partagée et son alignement d’identifiants. Il ne valide pas les fonctions métier de tous les modules, l’interface visuelle, la compilation Rust ni l’installateur. Aucun projet ou brouillon CapCut n’a été modifié.
