# Actions de transitions CapCut dans Track Content Desktop

## Contexte

Le 1er octobre 2026, la migration native du Control Room CapCut a ajouté les commandes de plan, application, retrait général et restauration des transitions. L’objectif de cette tranche était de rendre ces actions disponibles depuis le catalogue fermé d’agents et l’écran egui, avec approbation Desktop pour toute écriture.

## Symptôme observé

Le Desktop savait auditer le brouillon CapCut lié, mais ne proposait pas encore l’application, le retrait général ni la restauration des transitions à travers le processus Rust/egui. Les opérateurs ne disposaient donc pas de ces actions dans le même parcours natif.

## Cause confirmée

Le service web Python de transitions existait, mais il n’était pas exposé par un adaptateur natif du registre, une commande CLI fermée ou les formulaires du Desktop. Le résultat métier devait aussi être vérifié et inscrit comme artefact/opération Desktop pour éviter un échec de persistance silencieux.

## Résolution

- Ajout de `tools/capcut-control-native-service.mjs` et `tools/capcut-control-native-runner.mjs` pour le plan en lecture seule, l’application d’une transition ou d’une séquence, le retrait général et la restauration d’une sauvegarde Desktop connue.
- Ajout de quatre entrées allowlistées au registre. Les écritures requièrent une approbation Desktop récente et partagent le verrou `capcut-write`; la conversion des légendes partage désormais ce verrou.
- Ajout de la commande CLI versionnée et fermée `capcut transitions-plan`. Elle ne peut pas écrire dans CapCut; les écritures passent par l’interface Desktop et son approbation.
- La résolution revalide le lien unique `projectId`/`draftId`, les titres exacts, CapCut fermé, la synchronisation des miroirs et l’empreinte affichée avant écriture. La restauration n’accepte qu’une sauvegarde enregistrée pour le projet et le brouillon actuellement liés.
- Le résultat JSON détaillé est conservé dans les données Desktop avec taille et SHA-256 contrôlés avant son enregistrement comme artefact et opération SQLite. Les erreurs d’écriture SQLite sont présentées à l’utilisateur.
- Mise à jour du catalogue, de la matrice et des consignes Desktop; le module reste partiel, car l’inspecteur par raccord avec notes et aperçus, les templates personnalisés, la reprise de l’historique web et la validation sur copie restent à faire.

## Prévention

Toute écriture de transition doit recevoir une approbation fraîche liée au script et au projet, reprendre le lien exact, refuser un CapCut ouvert ou des miroirs divergents, revalider l’empreinte immédiatement avant écriture, partager le verrou des écritures CapCut et garder une sauvegarde restaurable. Ne pas présenter le module comme complet sur la seule présence des quatre actions.

## Validation

- `node --check` a réussi sur le runner, le service natif, le pont et le registre.
- `node --test tests/capcut-control-native-runner.test.mjs` : 3 tests réussis; parsing fermé, séquence typée, paramètres refusés et approbation projet/script vérifiés.
- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 75 tests Rust réussis.
- `pnpm run scripts:doctor` : registre valide, 76 scripts, 5 alias et 60 commandes pnpm.
- `cargo run --quiet --manifest-path native/track-content-desktop/Cargo.toml -- tool capcut` a affiché les quatre actions de transitions et le précontrôle CLI.
- `git diff --check` a réussi. Aucun brouillon CapCut réel ou copie n’a été écrit dans cette validation.

## Limites / risques

La parité complète de `/tools` n’est pas atteinte. L’inspecteur de raccords, notes/aperçus, l’édition de templates, l’import d’historique web, l’essai sur une copie de brouillon et l’ouverture visuelle de la GUI ainsi que l’installateur doivent encore être validés. Les tests de contrat ne remplacent pas ces essais.
