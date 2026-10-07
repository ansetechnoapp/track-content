# Commande CLI pour appliquer l’import métier D1

## Faits observés

- Le binaire natif exposait `import-d1-preview <sqlite>` et le domaine `Database::apply_d1_import` était déjà utilisé par l’interface Desktop.
- Il n’existait pas de chemin CLI pour appliquer l’aperçu; le guide disait à tort que les imports étaient confirmés uniquement dans la GUI.
- Le domaine d’import ouvre la source SQLite en lecture seule, revérifie l’empreinte attendue, écrit dans une transaction Desktop et conserve un reçu idempotent.
- Le périmètre de cet import est la base métier D1 entière; la commande n’accepte pas de sélection d’un seul projet. Ce flux est distinct de l’import documentaire `dossiers` et de l’aperçu d’export navigateur.

## Cause

La CLI s’arrêtait à l’aperçu alors que l’application réutilisable et transactionnelle existait déjà. La séparation d’interface avait laissé une capacité métier disponible à la GUI mais non appelable depuis les scripts d’agent.

## Résolution

- Ajout de `import-d1-apply <readonly-sqlite-file> <source-fingerprint> --confirm` à la CLI fermée.
- Le refus est explicite si `--confirm` manque; une empreinte mal formée est rejetée et une source modifiée depuis l’aperçu est refusée par le domaine.
- La commande appelle `Database::apply_d1_import`, le même chemin que Desktop, et renvoie le rapport JSON d’application.
- Ajout des deux commandes D1 au catalogue `dossiers` et mise à jour du guide agent-first, de l’index, du README natif et des consignes de packaging.

## Prévention

Quand une capacité possède déjà une fonction de domaine commune, exposer une commande CLI fermée vers cette fonction au lieu de dupliquer la logique d’import. Toute écriture D1 doit conserver l’aperçu lié à l’empreinte, une confirmation explicite, la transaction existante et le reçu d’idempotence; ne jamais importer une base réelle pendant la création de la commande.

## Validation

- Relecture des changements et des contrats documentation/catalogue effectuée.
- `cargo build --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit sous scheduler partagé (4 096 Mio estimés, 2 threads, verrou `cargo-target:native-track-content-desktop`); cinq avertissements `dead_code` préexistants restent sans rapport avec l’import.
- Aucun import réel n’a été lancé.
- Aucune suite de tests n’a été exécutée; le parcours d’application réel reste à valider sur le profil Desktop choisi.
