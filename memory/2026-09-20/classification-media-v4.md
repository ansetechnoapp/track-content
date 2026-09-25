# Refonte v4 : classification média par enregistrement

## Contexte

Le 20 septembre 2026, la production v3 portait une `contentOrigin` globale (`original`/`reused`/`mixed`/`unclassified`), sans Axe 2 ni workflow adapté aux traitements. La consigne était de remplacer cette classification globale par un catalogue persistant de médias (`ContentMediaRecord`), de calculer automatiquement la classification du projet et son workflow adaptatif, d'ajouter une projection D1 par média avec filtres, une réinitialisation locale sûre, et de tout tester. Contrat porté en `schemaVersion: 4`.

## Symptôme observé

Une grande partie de l'implémentation v4 était déjà écrite mais **ne compilait pas** (`pnpm typecheck` remontait ~20 erreurs : imports aux profondeurs incorrectes, `value.contentOrigin` inexistant sur le type v4, `MediaOriginSummary` « hybrid » non assignable à `ContentOrigin`, paramètre `media` masquant la prop, `db` hors portée dans `projectionStatements`, colonne `segment_details` absente). Le test de filtres de projection retournait **tous** les médias au lieu du seul média filtré.

## Cause confirmée

- Code v4 rédigé sans passage en typecheck/lint ; tests de projection absents.
- **Défaut réel** dans `app/server/content-production-project-service.ts` `listMedia` : les filtres `detail` et `treatment` utilisaient `INSTR(','||col||',', ?)>=0`. En SQLite, `INSTR` renvoie `0` quand la sous-chaîne est **absente**, et `0 >= 0` est VRAI → le filtre correspondait à toutes les lignes.

## Résolution

- Correction des profondeurs d'import (`app/api/content-production/media/route.ts`, `app/api/tools/reset-local-db/route.ts` : `../../../../` → `../../../`).
- `content-production.ts` : `mediaFromLegacyContentOrigin(value, legacyOrigin)` reçoit désormais l'origine v3 en paramètre (calculée depuis la valeur brute) au lieu de lire un champ inexistant.
- Variation visuelle : types `app/store/api.ts` et `visual-variation-studio.tsx` migrés de `ContentOrigin` vers `MediaOriginSummary` ; le service CapCut accepte `hybrid` (`MIRROR_ORIGINS` + `EXPLICIT_SELECTION_ORIGINS`).
- `content-media-classifier.tsx` : paramètre `deriveFrom(parentMedia)` renommé (évite l'ombre de la prop `media`) ; titre d'en-tête utilisant `projectTitle` ; import `saveProject` redundant supprimé.
- Service D1 : `projectionStatements(db, owner, project, now)`, `createProjectRepository` exporté, colonne `segment_details` ajoutée (CREATE + INSERT + SELECT + `db/schema.ts`), `ALTER TABLE` en try/catch hors du batch atomique, filtre `detail` pointing sur `segment_details`.
- **Fix du bug INSTR** : `>=0` → `>0` dans les deux conditions `detail`/`treatment`.
- Nettoyage lint : `GENERATION_STAGES` réellement utilisé (branche `derivative-generation`), `SESSION_STORAGE_KEYS` câblé via `matchesSessionKey`, import `ContentMediaRecord` inutilisé retiré, doublon `segmentDetails` supprimé dans `db/schema.ts`.
- Suppression du fichier de test obsolète `tests/content-media-v4.test.mjs` (importait des symboles inexistants `requirementsForMedia`/`normalizeTreatmentPipeline`, appelait `capcutReportToMediaRecords` sans l'importer, littéraux corrompus `true: undefined`, assertions contradictoires), entièrement supersédé par les tests v4 autoritatifs.

## Prévention

- **SQLite `INSTR(a,b)` renvoie 0 quand `b` n'est pas trouvé, et 0 quand la chaîne est vide.** Pour tester l'appartenance dans une liste séparée par virgules, toujours écrire `INSTR(...)>0`, jamais `>=0`.
- Ne jamais déclarer une implémentation « terminée » sans `pnpm typecheck` **et** `pnpm lint` : le code v4 compilait mal et traînait du code mort.
- La classification d'un média est **recalculée depuis ses segments** (`parseContentMediaRecord`) ; le résumé de projet est lu-seul (`computeProjectClassification`). Aucune origine globale manuelle ne doit réapparaître.
- Le reset local (`tools/reset-local-db.mjs`) refuse toute base hors dépôt et exige une cible Miniflare D1 identifiée ; `work/` et CapCut ne sont jamais touchés.

## Complément du jour : filtres de la liste des projets

L'écart restant à la consigne (« Ajouter des filtres API sur la liste des projets **et** des médias ») a été comblé : la liste des projets n'exposait que `includeArchived`.

- `listContentProductionProjects(owner, { includeArchived, origin, classification })` : filtre appliqué en lecture seule sur `classificationSummary`, jamais sur une classification manuelle globale.
- Sémantique alignée sur l'axe par média : `classification=classified` ⇒ au moins un média classé (`classifiedCount > 0`), `unclassified` ⇒ aucun.
- `GET /api/content-production/projects?origin=…&classification=…` avec validation `422` des valeurs hors catalogue.
- Tests : `liste des projets : filtres origin et classification depuis le résumé calculé` (comportement réel sur le dépôt SQLite, incl. non-contournement du filtre d'archivage) et contrat source `tests/content-production-list-filters.test.mjs` (aucun résidu `contentOrigin`).
- Piège rencontré : comparer l'axe `origin` (résumé `unclassified|original|reused|hybrid`) avec la valeur `classified` de l'axe `classification` — deux axes distincts, l'un résumé d'origine, l'autre statut de classement des médias.

## Validation

- `pnpm typecheck` : OK.
- `pnpm lint` : OK (0 erreur).
- Tests v4 ciblés : 47/47 (classification 25, projection 8, graphe v4 + workflow + filtres liste).
- `pnpm run build` : exit 0.
- `pnpm test` complet : 380/380, exit 0.

## Audit contradictoire et corrections finales

La comparaison avec les textes d'état des lieux a révélé plusieurs décalages
qui n'étaient pas détectés par les premiers tests verts : la taxonomie Axe 2
était partiellement ancienne, `IA trouvée ailleurs` était classée comme
originale, les assets/workflow/outils n'étaient pas tous enregistrés, la
sélection manuelle du miroir ignorait un choix explicite, et un ancien projet
v3 `mixed` inventait une origine réutilisée pour tous ses médias.

Corrections appliquées :

- 16 identifiants de traitement exacts et règles adaptatives corrigées ;
- catalogue automatique des assets, médias workflow, `MediaAsset`, artefacts
  médias outils et vidéos/photos/audios CapCut ;
- filtres UI par origine, classement, détail, surface et traitement, en plus de
  l'API D1 ;
- ancien `mixed` conservé à `unclassified` jusqu'à une classification explicite
  par média, car le JSON v3 ne portait pas la sélection détaillée ;
- workflow conservateur dès qu'un média reste non classé ;
- reset D1 déplacé hors des routes web vers `pnpm db:reset:local`.

Validation finale après ces corrections : typecheck OK, lint OK, build OK,
suite complète 380/380.

Le reset D1 local a ensuite été exécuté avec `pnpm db:reset:local` : la base
était déjà vide, les 12 tables métier ont été vérifiées vides et le schéma a
été conservé. Aucun projet CapCut ni `work/` n'a été touché.

## Limites / risques

Règles de workflow codées et versionnées (`WORKFLOW_RULES_VERSION = 1`), non configurables depuis l'interface dans cette version. Aucune migration v3→v4 des anciennes données : le parseur v3 reste disponible uniquement pour restauration/import explicite. Les médias CapCut sont (re)enregistrés à la sélection du draft, pas synchronisés en continu.
