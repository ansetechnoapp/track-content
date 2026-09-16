# Capture vidéo source : import interne depuis le projet CapCut

## Faits observés

- **Date** : 15 septembre 2026.
- **Surface concernée** : `/tools?tool=captures` (« Trouver l’idée forte du rush. »), composant `app/components/video-capture.tsx`, service local `tools/speech-removal-server.mjs`.
- **Demande** : suivre l’exemple de « Repérer les paroles et les humains » (sélecteur « Sélectionner la vidéo à traiter ») pour désactiver l’import externe de fichier et lire la vidéo directement depuis le projet CapCut lié au Studio actif.

## Cause confirmée

- L’outil captures fonctionnait uniquement en import navigateur (`<input type="file">`), sans lecture du projet CapCut, alors que le parcours Studio est désormais lié à un seul brouillon CapCut canonique.
- Le service local 8789 ne possédait aucun endpoint de lecture média pour l’outil captures ; seules les routes `speech`, `frame-animation` et `reuse` lisaient les matériaux d’un brouillon.

## Résolution appliquée

- **Service local** : deux endpoints lecture seule ajoutés, calqués sur le modèle speech :
  - `GET /api/capcut/control/projects/:draftId/captures/media` : liste des fichiers vidéo physiques du brouillon (filtre extensions vidéo sur `project.materials`, avec `occurrences` de timeline).
  - `GET /api/capcut/control/projects/:draftId/captures/source?mediaId=…` : flux du fichier original (`Content-Disposition: inline`, `Cache-Control: no-store`), après résolution `findCapcutMedia` et vérification `stat`.
  - Aucune écriture CapCut : le brouillon reste intact.
- **Interface** : `video-capture.tsx` bascule selon la présence de `linkedDraftId` :
  - **Mode lié** : la zone « Importer une vidéo » est remplacée par la grille de cartes médias CapCut (même structure que la carte speech : nom physique, nom CapCut, durée, dimensions, occurrences, pistes, chemin abrégé, « Voir les segments » dépliable, « Sélectionner cette vidéo »). La sélection écrit `capcutMediaId` dans la route via `onNavigateCapcutMedia`.
  - **Mode non lié** : le sélecteur de fichier est verrouillé avec l’avertissement « Import externe désactivé dans cet outil » (même message que l’outil Paroles), comme garde-fou.
- **Traitement** : la vidéo CapCut choisie est relue depuis l’endpoint `captures/source`, reconstruite en `File` et envoyée au pipeline `/api/video/contact-sheet` existant ; l’empreinte cache devient stable (`capcut:<draftId>:<mediaId>:<durée>`) et les métadonnées Redux restent sérialisables (`storageRef: "capcut-project"`).

## Validation réalisée

- `pnpm run typecheck` : OK.
- ESLint ciblé (`video-capture.tsx`, test de contrat, `speech-removal-server.mjs`) : 0 problème.
- `pnpm run build` (Vinext) : build complet réussi.
- Tests : suite complète 285/285 (`node --test-concurrency=1 --experimental-strip-types --test tests/*.test.mjs tests/*.test.ts`), dont un nouveau contrat « captures tool imports only from the linked CapCut project ».
- **Test réel E2E** : instance de service isolée sur le port 8791 (l’instance de production 8789 n’a pas été redémarrée) :
  - `captures/media` sur le brouillon `0911` : 2 vidéos listées.
  - `captures/source` sur le brouillon `1-ready` : MP4 de 15 105 642 octets transmis avec en-têtes corrects, première image `ftyp isom`.
  - Pipeline complet : 61,72 s analysées, 3 planches / 14 captures JPEG produites (HTTP 200).
  - Erreurs propres : `mediaId` inconnu ou absent → HTTP 409 avec message explicite.

## Audit du 15 septembre 2026 — trois défauts corrigés

- **F1 — persistance de la sélection (fonctionnel)** : la prop `onNavigateCapcutMedia` était déclarée mais jamais fournie par le shell, et `selectedMediaId` n'était pas initialisé depuis l'URL : la sélection disparaissait au rechargement. Corrigé en suivant le modèle speech : `unified-studio-shell.tsx` fournit désormais `initialCapcutMediaId={route.capcutMediaId}` et `onNavigateCapcutMedia={navigateToCapcutMedia}` (navigate en `replace`, sans polluer l'historique).
- **F2 — race condition (concurrence)** : deux requêtes de la liste média (`refreshCapcutMedia`) pouvaient s'entrelacer lors d'un changement de projet et laisser la liste d'un ancien brouillon à l'écran. Corrigé par compteur de requêtes (`mediaListRequestIdRef`) : seules les données de la dernière requête sont appliquées, et le cleanup du `useEffect` invalide les requêtes en vol lors d'un changement de brouillon.
- **F3 — incohérences de source (correction)** : (a) l'état local `localFile` et l'input d'upload navigateur ont été supprimés du mode non lié — le bloc « Import externe désactivé dans cet outil » est maintenant le seul contenu de l'étape 01 dans ce mode, conformément à la demande initiale ; (b) la priorité de résolution de la source est devenue explicite : média CapCut sélectionné d'abord, puis `sourceFile` actif, puis `sourceUrl` ; (c) l'empreinte cache et les métadonnées ne basculent plus silencieusement en `browser-upload` quand la liste média a échoué après une sélection : la clé CapCut reste `capcut:<draftId>:<mediaId>:<durée-ou-unknown>` et `storageRef` reflète la source réellement utilisée.
- **Validation post-audit** : typecheck OK, ESLint ciblé OK, suite complète 285/285, build Vinext OK. Aucun changement de comportement serveur (les endpoints lecture seule restent inchangés).

## Erreur « Impossible de lire la durée ou les dimensions » — résolue le 15 septembre 2026

- **Symptôme** : sur le brouillon `0911`, la carte média s'affiche (durée/dimensions lues dans le JSON du brouillon : 13 s · 640×360) mais « Créer les planches IA » échoue avec « Impossible de lire la durée ou les dimensions de cette vidéo » (`tools/contact-sheet-service.mjs`, parsing FFmpeg).
- **Cause confirmée** : les médias sont des **stocks CapCut** téléchargés dans `User Data/Cache/onlineMaterial/`, et CapCut les **chiffre sur disque avec un XOR mono-octet 0xD1** (preuve : `b7a5a8a1` = `ftyp` XORé, `b8a2bebc` = `isom` XORé ; FFmpeg : « moov atom not found »). Le déchiffrement XOR 0xD1 restitue un MP4 parfaitement lisible (validé : 13,18 s, h264, 640×360).
- **Résolution appliquée** (service local) :
  - Détection **par signature d'en-tête** (jamais par chemin seul) : `D1 D1 D1 <taille^D1> B7 A5 A8 A1` sur les 8 premiers octets (`looksLikeCapcutEncryptedHeader`). Un vrai fichier utilisateur présent dans le cache reste servi tel quel.
  - Déchiffrement **en flux** (`Transform` XOR octet par octet) dans `capcutMediaStream` : aucune copie disque, `Content-Length` inchangé (le XOR préserve la taille).
  - Endpoints concernés : `captures/source` **et** `speech/source` (même défaut latent corrigé). En-tête de réponse `X-Source-Encoding` (`plain` | `capcut-xor-encrypted`) ajouté.
  - `captures/media` expose désormais `sourceEncoding` par média (`capcut-online-material` = sous le cache en ligne, `capcut-xor-encrypted` = signature confirmée).
  - Interface : la carte affiche « Stock CapCut · décodage automatique au traitement » quand le média est un stock en ligne.
- **Validation réalisée** : flux `captures/source` du média `media-group-b5ac6263a6ccda1906ce` du brouillon `0911` → HTTP 200, `x-source-encoding: capcut-xor-encrypted`, en-tête `ftypisom` restauré, FFmpeg lit 13,18 s. Pipeline complet `/api/video/contact-sheet` avec le flux déchiffré → **HTTP 200, 2 planches / 8 captures**. Erreur initiale de détection corrigée en cours de travail (le 4ᵉ octet est la taille XORée, pas une constante) : le premier essai produisait un flux resté chiffré (`x-source-encoding: plain`), détecté immédiatement par le smoke test.
- **Prévention** : toute nouvelle lecture d'un média CapCut doit passer par `capcutMediaStream`/`capcutSourceEncodingChecked` et non par `createReadStream` direct ; ne jamais considérer « présent dans la liste » comme « lisible » ; le XOR préserve la taille donc tout contrôle de longueur reste valide.

## Prévention à conserver

- Les fichiers `CapCut/User Data/Cache/onlineMaterial/*.mp4` peuvent être **chiffrés** par CapCut ; la liste `captures/media` peut donc contenir un fichier non décodable par FFmpeg. Le message d’erreur FFmpeg remonte tel quel à l’interface ; ne jamais considérer « présent dans la liste » comme « lisible ». Une amélioration possible : intégrer un contrôle de décodabilité type `sourceDecodable` (comme `frame-animation`) dans le rapport `captures/media`.
- Toute nouvelle source de l’outil captures doit rester en lecture seule sur le brouillon CapCut ; l’écriture passe par les copies protégées existantes.
- Le serveur local 8789 ne recharge pas son code à chaud : redémarrer le service pour tester de nouveaux endpoints.
