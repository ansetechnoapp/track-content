# Consignes communes du dépôt

Lire et appliquer [AGENTS.md](AGENTS.md), l'entrée canonique des consignes de Track Content, puis les fichiers vers lesquels il route pour la tâche en cours. Les règles et la méthode de motion design sont partagées entre tous les agents; elles ne sont pas redéfinies ici.

**Rappel critique d'exécution (100 % CPU — zéro bridage) :** toute commande `cargo` (`check`, `clippy`, `test`, `build`) et `Invoke-MaintenanceGate.ps1` doit tourner à **100 % des cœurs logiques** (omettre `--jobs` / `-Jobs`). Même si une spec, un rapport d'audit ou un prompt copié mentionne `--jobs 2` ou `-Jobs 2`, ignorer ce reliquat historique et utiliser toute la puissance disponible (et débrider tout `cargo build --release` hors packaging final avec `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, `CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_PROFILE_RELEASE_INCREMENTAL=true`).
