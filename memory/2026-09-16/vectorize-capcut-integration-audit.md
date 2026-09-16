# Audit senior vectorize / hyperframes — 404 projet Studio, source interne CapCut, export en nouvelle piste

Date : 2026-09-16
Surface : `/tools?tool=vectorize` (routes API vectorize + hyperframes, service local 8789, interface)

## Contexte observé

- `/tools?tool=vectorize` affichait systématiquement « Le projet Studio demandé est introuvable ou ne vous appartient pas. » dès l'import d'une image, alors que le projet Studio actif (`projet-94977067-2ce0-42be-b851-7652086e5392`) existe et est lié au brouillon CapCut `19387F50-FC56-4318-894A-AC07814E3BC5` (titre « 1-ready---diagnostic-export-copie-1789079576008-4d284d6b »).
- L'utilisateur exige en outre : aucune importation externe (uniquement les ressources déjà présentes dans le projet CapCut), et l'export du résultat dans une nouvelle piste de la timeline du projet courant sans perturber les pistes existantes.

## Faits observés

- Les routes `app/api/vectorize/source`, `app/api/vectorize/jobs` et `app/api/hyperframes/render` validaient le projet avec `getStudioProject` (table D1 `studio_projects`, ancien flux de plan Studio).
- Les projets réels de l'espace de travail vivent dans `content_production_projects` via `getContentProductionProject(owner, projectId)` ; l'ancienne table n'est plus alimentée, donc la validation échouait à 404 pour tout projet réel.
- Les routes qui fonctionnent (dynamic-text, quiz-video) ne valident pas du tout la table, d'où la divergence de comportement entre outils.
- Le service local 8789 (`tools/speech-removal-server.mjs`) n'avait aucun endpoint pour lister les médias d'un brouillon en vue d'une vectorisation, ni pour insérer un rendu dans la timeline du brouillon courant.
- Le pattern d'écriture sûre existe déjà dans `tools/capcut-caption-conversion-service.mjs` : verrou par brouillon, empreinte avant/après, snapshots, restauration automatique, écriture atomique, idempotence.

## Cause confirmée

Double magasin de projets : les routes des outils validaient contre l'ancien magasin (`studio_projects`) au lieu du magasin réel (`content_production_projects`). Le projet de l'utilisateur n'a jamais existé dans l'ancien magasin, d'où un 404 systématique. Bug latent identique présent sur `/api/hyperframes/render`.

## Résolution appliquée

1. **Nouveau résolveur partagé** `app/server/studio-content-project.ts` : `getStudioContentProject(owner, projectId)` lit `content_production_projects`, retourne null si absent/étranger, lève 422 si l'invariant de liaison CapCut (un seul draftId, titre identique) est violé. Les 3 routes corrigées l'utilisent (`vectorize/source`, `vectorize/jobs`, `hyperframes/render`).
2. **Source interne CapCut uniquement** :
   - `tools/capcut-track-export-service.mjs` expose `listCapcutDraftImages(draftId)` : images (`materials.photos`) et vidéos du brouillon lié, avec disponibilité disque réelle.
   - Nouvelle route Next `app/api/vectorize/source-capcut` : le chemin du média n'est jamais reçu du client ; il est résolu côté serveur depuis la timeline du brouillon, relu, borné (10 Mo, PNG/JPEG/WebP) puis converti en source vectorize standard.
   - L'interface (`vectorize-workspace.tsx`, prop `linkedDraftId` passée par le shell) liste les images du brouillon et les propose comme source ; le brouillon de test ne contenant aucune photo, le message « Aucune image dans ce brouillon » s'affiche, l'import fichier reste disponible.
3. **Export en nouvelle piste** :
   - `appendVectorizeTrackData` (fonction pure) ajoute exactement une piste vidéo nommée `Track Content · Vectorisation <jobId8>` à la fin de la timeline, matériau vidéo ajouté, `render_index` = max + 1, aucune autre piste/segment/matériau modifié.
   - `exportVectorizeToCapcutTrack` orchestre : résolution du MP4 depuis `work/vectorize-jobs/<jobId>/job.json` (garde `projectId`, statut `completed`), copie du MP4 dans `<draft>/track-content-vectorize/` (ressource interne CapCut, jamais externe), garde CapCut fermé, verrou par brouillon, empreinte avant/après, snapshots + restauration en cas d'échec, écriture atomique, mise à jour `draft_meta_info.json`, idempotence par nom de piste.
   - Routes 8789 : `GET /api/capcut/vectorize/projects/:draftId/images` et `POST /api/capcut/vectorize/projects/:draftId/export-track`.
   - RTK Query : `vectorizeDraftImages` (query), `exportVectorizeTrack` (mutation), `createVectorizeSourceFromCapcut` (mutation) ; bouton « Exporter dans une nouvelle piste CapCut » affiché quand le job est terminé et le projet lié.

## Prévention à conserver

- Toute nouvelle route d'outil `/tools` doit valider le projet avec `getStudioContentProject` (jamais `getStudioProject`).
- Aucun chemin de média ne doit traverser le client : résoudre côté serveur depuis le `jobId`/`draftId`.
- Toute écriture dans un brouillon CapCut passe par les garde-fous du pattern caption-conversion (verrou, empreinte, snapshots, rollback, idempotence) et exige CapCut fermé.
- Les ressources importées doivent venir du brouillon CapCut lié ou d'un fichier choisi par l'utilisateur, jamais d'une source externe automatique.

## Validation réalisée

- `pnpm typecheck` : OK.
- ESLint ciblé (routes, services, UI, tests) : 0 erreur.
- Contrats : 18/18 (`capcut-track-export-contract` 6, `vectorize-tool-contract` 8 mis à jour vers `getStudioContentProject`, `vectorization-test-contract` 4).
- **Ré-audit senior complet (même jour)** — relecture ligne à ligne de toutes les modifications, avec 6 correctifs supplémentaires :
  1. **Résidus de test dans le brouillon réel détectés et nettoyés** : la 1ʳᵉ tentative E2E avait crashé sur `release is not a function` APRÈS l'écriture des timelines ; la restauration d'alors ne couvrait que les fichiers racine, laissant une piste résiduelle dans la racine (6ᵉ piste) et deux dans le miroir imbriqué `Timelines/3F32911D-…/` (7 pistes). Nettoyage complet effectué (5 pistes d'origine partout, durée 64,93 s, 0 résidu, dossier média supprimé).
  2. **Miroirs imbriqués `Timelines/`** : le brouillon réel contient des timelines imbriquées ; `timelineFiles` les couvre déjà, mais l'audit post-écriture vérifie désormais explicitement que tous les miroirs ont le même nombre de pistes et les mêmes identifiants d'export (`timelineMirrorCount` dans l'audit retourné).
  3. **Identifiants déterministes** : les UUID aléatoires (différents à chaque miroir et à chaque relance) sont remplacés par des IDs dérivés SHA-1 de `draftId|jobId` (piste, matériau, segment, entrée de méta) — pattern caption-conversion ; plus aucun `randomUUID` dans le service.
  4. **Champ non standard supprimé** : `material_path_ref` (inconnu de CapCut) retiré du segment ; l'idempotence résout le média via `material_id` → `materials.videos[].path` + durée.
  5. **Snapshot méta + garde d'unicité** : `draft_meta_info.json` fait partie du snapshot/rollback ; un média embarqué ne peut plus être référencé par deux brouillons différents (`ensureMediaNotSharedAcrossDrafts`) ; entrée de méta idempotente par ID déterministe.
  6. **Sécurité et fiabilité réseau** : l'export exige désormais le propriétaire (`ownerUserId` transmis par l'en-tête `X-Track-Owner` du proxy, refus « ne vous appartient pas » testé réellement) et les deux appels client (`images`, `export-track`) passent par le proxy même origine `/api/capcut/…` au lieu de 8789 direct (fiabilité CORS, mémoire 2026-09-13) ; la course de la chaîne de verrous a été simplifiée en verrou séquentiel sans reset destructeur.
- **Re-test E2E réel post-correctifs** (brouillon lié réel, CapCut fermé, sauvegarde exhaustive racine + Timelines + méta) : garde propriétaire effectif (intrus refusé), export → piste insérée à 64,93 s (fin de timeline d'origine), 4/4 miroirs synchrones avec IDs identiques, pistes d'origine intactes, second appel idempotent, méta à une entrée d'ID déterministe, puis brouillon **restauré à l'octet près (0 différence sur 38 fichiers)** et artefacts de test supprimés (`work/vectorize-jobs` revenu à son état initial).
- Incident corrigé pendant le premier test réel : `release is not a function` dans la chaîne de verrous (assignation perdue lors d'une réécriture) — corrigé puis remplacé par le verrou séquentiel du ré-audit.

## Leçon de méthode

Un test E2E qui « restaure » doit être lui-même vérifié par comparaison octet pour octet AVANT de conclure à la restauration, et la sauvegarde doit être exhaustive (miroirs imbriqués compris) AVANT le premier appel d’écriture — c'est l’absence de cette double vérification qui a laissé un résidu dans le brouillon réel entre les deux audits.

## Correction d’interface CapCut-only

Après inspection de l’écran `/tools?tool=vectorize`, un bouton « Importer une illustration » permettait encore de choisir un fichier externe, malgré la chaîne CapCut-only déjà présente en dessous.

- **Résolution** : suppression du sélecteur de fichier et de la mutation RTK Query d’import externe ; l’interface affiche uniquement les ressources image du brouillon CapCut lié. En l’absence de liaison ou d’image disponible, la vectorisation est bloquée avec un message explicite.
- **Garde serveur** : l’ancienne route `/api/vectorize/source` reste fermée et répond 410 ; seule `/api/vectorize/source-capcut` peut créer une source, après résolution serveur par `draftId`/`mediaId`.
- **Validation** : typecheck, ESLint ciblé et 14 contrats passent ; le contrat vérifie l’absence de `input type=file`, la présence du catalogue CapCut et la conservation du bouton d’export dans une nouvelle piste.

## Synchronisation de la source CapCut en temps quasi réel

Le message initial « ajoute la ressource puis recharge » pouvait devenir faux immédiatement après l'ajout d'une image dans CapCut, car l'interface ne relisait le brouillon qu'au chargement.

- **Résolution** : `listCapcutDraftImages` relit le fichier du brouillon à chaque requête et renvoie `checkedAt` ainsi qu'une empreinte des ressources. La route locale répond sans cache ; RTK Query interroge automatiquement l'état toutes les 5 minutes, réinterroge au retour du focus/réseau et expose aussi `Actualiser maintenant`.
- **Vérité de l'affichage** : l'état vide est désormais formulé comme « aucune image détectée lors de la dernière lecture », avec l'heure de cette lecture. Pendant une lecture, l'interface affiche « Synchronisation avec CapCut… ».
- **Limite réelle** : il ne s'agit pas d'un événement push CapCut. La page voit l'état que CapCut a écrit dans son brouillon local ; si CapCut garde une modification uniquement en mémoire, il faut enregistrer le brouillon pour qu'elle devienne lisible par le service local.
- **Validation** : `pnpm exec tsc --noEmit`, ESLint ciblé et 14 contrats passent.

## Correction du catalogue photo CapCut non visible

Le brouillon lié `19387F50-FC56-4318-894A-AC07814E3BC5` contenait bien `download.png`, mais cette ressource n'était pas dans `draft_content.json.materials.photos`. CapCut la conservait dans `draft_meta_info.json.draft_materials[].value[]` avec `metetype: "photo"` et `file_Path`.

- **Cause confirmée** : le lecteur ne consultait que la timeline (`materials.photos` et `materials.videos`), alors que le panneau Média de CapCut peut contenir une ressource importée avant son dépôt sur une piste.
- **Résolution** : `listCapcutDraftImages` lit maintenant aussi le catalogue `draft_meta_info.json`, déduplique les chemins et vérifie la disponibilité réelle du fichier.
- **Validation réelle** : le service local et le proxy `/api/capcut/vectorize/projects/:draftId/images` renvoient maintenant `download.png` (`380×680`, `available: true`). Contrat CapCut 6/6 et typecheck validés.

## Correction du 503 à l'import de la source CapCut

Après redémarrage, le clic sur `download.png` appelait `/api/vectorize/source-capcut` et recevait 503 avec le message générique de sauvegarde durable.

- **Cause confirmée** : la route web validait bien le projet D1, mais essayait ensuite de lire/copier directement le fichier CapCut depuis son propre runtime Node. L'accès fiable aux fichiers CapCut est le service local `8789`, déjà utilisé pour le catalogue.
- **Résolution** : ajout de `readCapcutDraftImage` et d'un endpoint local `POST /api/capcut/vectorize/projects/:draftId/source`. La route web conserve la validation D1 et transmet uniquement `projectId`/`mediaId` avec `X-Track-Owner`; le service local résout le chemin, vérifie le type, la taille et la disponibilité, puis crée la source vectorize.
- **Validation réelle** : le POST via `http://localhost:3100/api/vectorize/source-capcut` retourne maintenant `201 Created` pour `download.png` (`465232` octets, `image/png`). Typecheck, ESLint ciblé et 14 contrats validés.

## Correction du 503 à la création du job de vectorisation

- **Contexte** : après l'import réussi de `download.png`, le bouton `Vectoriser` appelait `/api/vectorize/jobs` et recevait `503` avec le message de sauvegarde durable indisponible.
- **Symptôme observé** : la source CapCut existait dans `work/vectorize-jobs/_sources`, mais le POST web échouait et le GET web retournait une liste de jobs vide.
- **Cause confirmée** : les routes web importaient directement `tools/vectorize-service.mjs` dans le runtime Vinext/workerd, alors que la source et le traitement s'exécutaient dans le service local Node `8789`. Ces deux runtimes ne partageaient pas la carte mémoire ni le stockage de jobs attendu ; l'exception interne était transformée en 503 générique.
- **Résolution** : création des endpoints locaux `/api/capcut/vectorize/jobs`, `/jobs/:jobId` et `/jobs/:jobId/file`. Les routes web valident toujours l'utilisateur et le projet Studio dans D1, puis délèguent création, lecture, suivi et fichiers au service local avec `X-Track-Owner`. Les chemins d'artefacts sont en outre ancrés sur le dossier du module, et non sur `process.cwd()`.
- **Prévention** : tout traitement de vectorisation nécessitant des fichiers ou un job asynchrone doit rester dans le service local partagé ; l'API web ne doit pas maintenir une seconde copie du stockage.
- **Validation** : POST web réel `202 Accepted`, GET web du job `200 OK`, fichier `source.png` servi en `200 OK`, puis job photo refusé proprement avec `255 couleurs distinctes` conformément au filtre illustration plate. Typecheck, ESLint ciblé et 14 contrats : OK.
