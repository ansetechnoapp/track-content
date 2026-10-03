# Conservation du schéma IndexedDB dans l’import natif

## Contexte

Le 3 octobre 2026, reprise de l’import de l’export localStorage/IndexedDB du web vers SQLite dans Track Content Desktop.

## Symptôme observé

L’export Web contenait le numéro de version de chaque base IndexedDB ainsi que `keyPath` et `autoIncrement` pour chaque objectStore. SQLite ne conservait que les enregistrements et leurs valeurs; les bases sans stores et les stores vides disparaissaient entièrement de la copie native.

## Cause confirmée

`browser-storage-export.ts` sérialise les bases/stores et leurs métadonnées, mais `migration.rs` ne parcourait que les entrées. `browser_storage_entries` ne permettait pas de représenter les bases ou stores sans entrée et ne possédait aucun champ pour le schéma IDB.

## Résolution

Ajout de `browser_storage_databases` (fingerprint source, nom, version) et `browser_storage_stores` (fingerprint source, base, store, keyPath JSON, autoIncrement) avec clés composées et relation parent. Le DDL `CREATE TABLE IF NOT EXISTS` s’exécute à chaque ouverture de SQLite; les anciennes bases reçoivent les tables au prochain démarrage sans remplacement de leurs données. L’import valide les versions, noms, keyPaths et booléens, puis écrit toutes les bases/stores avant les entrées, y compris les bases sans objectStore et les stores vides. L’aperçu expose le nombre de stores; le rapport/reçu JSON compte les bases et stores réellement ajoutés. Un reçu browser déjà présent déclenche un rattrapage metadata-only sans rejouer les données et conserve ses anciens compteurs.

Les tests source couvrent version DB, keyPath chaîne/tableau/null, autoIncrement vrai/faux, base vide, stores vides, rejeu idempotent et backfill d’un reçu ancien sans réimport de lignes/projets, avec vérification du reçu SQLite.

## Prévention

Conserver les métadonnées structurelles séparément des lignes de contenu. Les compteurs doivent suivre les insertions SQLite effectives (`INSERT OR IGNORE`) et les tables doivent être associées au même fingerprint que l’archive pour garder le replay idempotent. Un reçu antérieur ne doit pas empêcher de compléter les nouvelles tables de métadonnées; le rattrapage reste limité à ces tables et à la mise à jour du reçu.

## Validation

Tests source ajoutés dans `native/track-content-desktop/src/migration_tests.rs`; `git diff --check` passe. Cargo et les tests ne sont pas lancés tant que le bail `ff82` est détenu.

## Limites / risques

L’écran n’a pas été modifié dans cette tranche; le coordinateur prendra l’affichage des compteurs dans `app.rs`. Les clés primaires sont propres au fingerprint d’archive afin de conserver les snapshots d’import comme historique distinct, même quand les schémas de plusieurs archives sont identiques.
