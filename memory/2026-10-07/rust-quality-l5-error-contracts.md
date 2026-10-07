# L5 — Contrats d’erreur CLI, Sites et FFprobe

## Faits observés

- La frontière CLI transformait deux préfixes de texte en codes JSON stables `task_claimed` et `invalid_task_claim`; les autres erreurs étaient `command_failed`. Le schéma `agent-cli-error.v1` et le code de sortie 2 sont restés les contrats existants.
- Sites dérivait six codes persistés de préfixes textuels et utilisait `generation_failed` en fallback. Des suppressions temporaires, la lecture pause/annulation et des mises à jour d’état pouvaient perdre leur erreur secondaire.
- `worker::inspect_media_file` renvoyait `String`, malgré des causes distinctes : entrée invalide, IO, lancement/indisponibilité FFprobe, délai, processus, limite de sortie ou JSON FFprobe invalide.
- Comparaison possède déjà une frontière d’annulation fondée sur l’état de cancellation, indépendante du texte d’erreur.

## Causes confirmées

- Les adaptateurs mêlaient choix de catégorie, conversion en chaîne et sérialisation; aucun test direct ne protégeait les codes Sites ni le JSON d’erreur CLI.
- Le lecteur FFprobe abaissait chaque défaut en texte avant que l’UI puisse distinguer timeout, IO ou sortie invalide.
- Plusieurs chemins de récupération ignoraient les erreurs secondaires avec `let _`, ou les propageaient à la place de l’erreur primaire.
- Les erreurs `reqwest` perdaient leur cause; inclure l’URL entière peut exposer des paramètres sensibles, donc les erreurs réseau utilisent `without_url()`.

## Résolution appliquée

- `main.rs` utilise maintenant `AgentCliErrorKind` pour le code et la politique `retryable`, puis construit la même enveloppe JSON versionnée. Un test compare les trois réponses complètes.
- `sites.rs` centralise les six codes dans `SiteJobFailureCode`; le JSON, les noms persistés, le fallback et le texte d’origine restent inchangés.
- Sites préserve les erreurs réseau/parsing/E/S, et ajoute les erreurs secondaires quand la lecture pause/annulation, l’écriture d’état ou le nettoyage d’un fichier échoue. `NotFound` pendant le nettoyage signifie que le fichier est déjà absent et ne masque pas l’échec primaire.
- `worker.rs` renvoie `MediaInspectionError` avec `MediaInspectionErrorKind`; les catégories distinguent entrée, IO, outil/processus, délai, limite et sortie invalide. FFprobe continue de borner sortie et durée.
- Les lecteurs stdout/stderr et l’arrêt du processus FFprobe rapportent leurs erreurs de nettoyage avec l’erreur primaire.
- Comparaison conserve le type FFprobe jusqu’à sa frontière UI et affiche un libellé de catégorie. L’annulation demeure déterminée par le drapeau utilisateur, pas par le message.
- Les consommateurs CLI et worker convertissent explicitement l’erreur typée au bord de leurs messages existants.

## Incidents de validation et enseignements

- Première compilation : E0382 car `Option::map_or` consommait l’erreur par défaut alors que sa closure réutilisait la même valeur. Remplacé par un `match` explicite; pour les valeurs non `Copy`, préférer une branche explicite si les deux chemins consomment la même valeur.
- Deuxième compilation de tests : le sous-module de tests n’avait pas importé `crate::worker`. L’import a été ajouté; les tests de module ne doivent pas supposer qu’un nom visible dans le parent est automatiquement dans leur portée.
- `cargo check` a ensuite signalé `kind` et deux méthodes comme inutilisés en production, car seule la branche de test les lisait. Les catégories servent maintenant à rendre le message UI; les constructeurs sont utilisés dans le chemin FFprobe de production. Aucun warning nouveau ne reste.

## Prévention à conserver

- Maintenir une fonction d’adaptation par contrat externe; tester l’objet JSON exact avant toute modification de code, retryabilité ou message.
- Garder le pont de préfixes CLI explicitement nommé `from_legacy_message` jusqu’à une migration typée des producteurs; ne pas élargir les chaînes sentinelles.
- Ne pas ignorer `kill`, `wait`, `join`, suppression ou persistance après échec; préserver l’erreur primaire et ajouter le diagnostic secondaire.
- Éviter d’inclure une URL brute dans les erreurs HTTP; garder la cause OS/fournisseur utile sans divulguer de secrets.

## Validation

- Précontrôle scheduler : 14 762 Mio libres, réserve minimale 8 192 Mio, plafond 4 threads et aucun bail actif.
- `cargo check --locked --jobs 2` et `cargo test --locked --jobs 2 --bin track-content-desktop -- --test-threads=2`, sous bail `rust-validation` de 4 096 Mio / 2 threads et verrou `cargo-target:native-track-content-desktop` : réussis; 214 tests réussis, 0 échec, 1 ignoré sur 215.
- `rustfmt --edition 2024 --check` sur Sites, worker, Comparaison, CLI et `main.rs` sans parcours des sous-modules : réussi.
- `git diff --check` : réussi; seuls les avertissements de conversion de fins de ligne LF/CRLF de Git sont affichés.
- Les cinq avertissements `dead_code` préexistants restent dans `dossiers.rs`, `storage.rs` et `tools_web_workspace.rs`.

## Limites

Le routage CLI conserve encore les deux sentinelles historiques comme adaptateur de compatibilité; migrer les producteurs relève du lot L6. Aucun test réseau fournisseur, timeout FFprobe réel, affichage graphique ni WebView2 n’a été exécuté. Le test D1 qui importe une sauvegarde réelle reste ignoré faute de source explicitement configurée.
