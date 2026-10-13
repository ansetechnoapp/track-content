# Intégration et acquisitions réelles Openverse / Coverr — 13 octobre 2026

## Contexte

L’utilisateur a demandé de continuer la préparation du dépôt afin que les futurs agents puissent chercher, vérifier et récupérer efficacement des B-rolls et images. Les essais antérieurs Pexels/Pixabay/Mixkit/YouTube/Clip.Cafe restent consignés dans le [rapport initial du 12 octobre](../2026-10-12/broll-real-acquisition-and-transcripts.md). Budget dépensé pendant cette mise à jour : zéro. Aucun compte, abonnement, clé ou MCP fournisseur n’a été créé.

## Résultats réels

### Openverse — image fixe, API anonyme

Une requête réelle à `https://api.openverse.org/v1/images/` avec `q=blue ocean waves`, `license=cc0,pdm` et `page_size=5` a répondu HTTP 200 sans authentification et annoncé 240 correspondances. Le résultat choisi est **Blue Ocean Waves**, UUID `1e49f93c-3bd9-499c-8340-9f19c7b54fd0`, attribué à « Image Catalog », source Flickr, licence API déclarée CC0 1.0. La page source est [Flickr](https://www.flickr.com/photos/132795455@N08/20545162514); la page de licence indiquée est [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).

Le proxy d’image pleine taille `https://api.openverse.org/v1/images/<UUID>/thumb/?full_size=true` a répondu `image/jpeg`. Le pipeline a créé et inspecté [l’image locale](../../work/media-research-tests/2026-10-13/media/1e49f93c-3bd9-499c-8340-9f19c7b54fd0.jpg) : 199 296 octets, 1024 × 683, JPEG/MJPEG, SHA-256 `99982c776d0a5e9d67a0a1cec4c58dfde2fd8ab6ac1e548cb0e22510658fcddd`. Le manifeste, le reçu, l’aperçu et la galerie sont dans [`work/media-research-tests/2026-10-13`](../../work/media-research-tests/2026-10-13/).

Cette réussite prouve le chemin API et le téléchargement d’une image, pas la vérité juridique de ses métadonnées : Openverse indique qu’il ne vérifie pas les licences ni l’attribution des œuvres. Les conditions Openverse réservent également la possibilité de frais commerciaux ou d’utilisation intensive. Le script avertit maintenant les agents, stocke l’attribution et le fait que le droit reste « unreviewed », et exclut par défaut les licences NC/ND. Avant tout usage régulier/commercial, vérifier les conditions à jour et la page source.

### Coverr — vidéo, page publique

La page publique [Ocean waves](https://coverr.co/videos/ocean-waves-jolwnczjml) affiche **Free Commercial Rights**. La [licence publique Coverr](https://coverr.co/license) indique un usage gratuit commercial/non commercial; elle ne rend pas obligatoire l’attribution des téléchargements gratuits, mais les droits liés aux personnes, marques et propriétés visibles restent distincts.

Le lecteur public observé fournit `https://cdn.coverr.co/videos/coverr-ocean-waves-3953/720p.mp4`. Le MP4 a été récupéré puis contrôlé via le manifeste commun : H.264, 1280 × 720, durée 27,152148 s, 8 580 613 octets, SHA-256 `8735f1c6eb8bcc880f56362e7c28d925b1be09a8acd2e82f8a83adda7e74cb93`. Le résultat est un flux vidéo 720p déjà lisible; ne pas l’étiqueter comme le téléchargement 1080p décrit par certaines pages.

Le bouton **Download** a affiché le message de succès puis une proposition facultative de création de compte; le clip était accessible sans créer de compte. Le MCP Coverr n’a pas été connecté. Sa [page MCP](https://api.coverr.co/docs/mcp/) requiert une API key; les anciennes [conditions d’accès API](https://api.coverr.co/docs/start/) interdisent l’usage commercial alors que la page développeurs actuelle le dit autorisé. Cette divergence reste un risque non résolu : utiliser le parcours page publique testé pour les vidéos et ne pas présenter le MCP API comme autorisé pour une publication commerciale.

La vérification API la plus récente confirme le point à arbitrer avant un MCP de production : le nouveau portail Coverr annonce un palier démo gratuit de 50 appels/heure et le commercial avec attribution, tandis que la documentation API historique limite l’accès gratuit au personnel, aux loisirs et au staging. Le MCP demande une clé sur chaque appel; ses outils de génération requièrent en plus un abonnement actif et dépensent des crédits. Le dépôt documente un bloc `env_http_headers` prêt à copier dans le guide agent, mais le serveur n’a pas été activé ni appelé. Aucun compte, aucune clé et aucun crédit n’ont été créés/utilisés.


## Changements intégrés

- `tools/openverse-image-search.mjs` : recherche anonyme avec CC0/PDM par défaut, filtrage maturité/format/liens morts, limite de 20 résultats, JSON de candidats et génération d’un manifeste pour une sélection UUID.
- `tools/media-research-core.mjs` : acquisition Openverse limitée au proxy officiel d’images pleine taille; acquisition Coverr limitée aux MP4 360p–2160p observés sur `cdn.coverr.co`; hôtes externes non admis et paramètres contenant des jetons refusés.
- `tools/media-research-review.mjs` : l’attribution Openverse et le statut de vérification des licences apparaissent dans la galerie locale.
- `package.json` : commande `video:openverse-search`.
- `tools/agent-script-registry.mjs` : commande `video.openverse-image-search`, utilisable en recherche seule ou en préparation de manifeste.
- `tests/openverse-image-search.test.mjs` : filtres, métadonnées, routes et chemins Coverr testés.
- `memory/agents/10-recherche-medias-broll.md` et `tools/video-production/README.md` : procédures et limites mises à jour.

## Erreur rencontrée et correction

La première assertion de test Coverr attendait un diagnostic propre au fournisseur pour une URL contenant `token=secret`. Le validateur commun la rejette plus tôt comme URL contenant un secret; cette garde générale est plus forte et correcte. Seule l’assertion a été corrigée pour vérifier le diagnostic réellement émis. Aucune URL avec jeton n’a été téléchargée.

## Prévention pour les agents

Pour une image, rechercher `pnpm run video:openverse-search --query "..." --license cc0,pdm --limit 8`, ouvrir la source originale, puis reprendre l’UUID dans une génération de manifeste et lancer `video:media-research --manifest <fichier> --acquire`. Ne publier qu’après vérification source/licence/droits de tiers. Dans ce dépôt avec pnpm 10, les options se passent directement après le nom du script; un séparateur `--` additionnel est transmis au script et invalide cette recherche.

Pour Coverr, partir de la page précise, noter la licence de la page et la vidéo réellement affichée, enregistrer le `currentSrc` public dans le manifeste avec `sourceUrl`, date et empreinte, puis laisser le validateur/bilan inspecter la vidéo. Ne pas confondre l’API/MCP à clé avec ce parcours public; ne pas sélectionner une résolution de meilleure qualité sans l’avoir réellement récupérée et inspectée.

## Validation

- `node --test tests/openverse-image-search.test.mjs` : 4 tests réussis, 0 échec.
- Recherche Openverse anonyme : HTTP 200, liste de candidats vérifiée.
- `node tools/media-research-review.mjs --manifest work/media-research-tests/2026-10-13/openverse-blue-ocean.json --acquire` : une image acquise, FFprobe/FFmpeg réussis.
- `node tools/media-research-review.mjs --manifest work/media-research-tests/2026-10-13/coverr-ocean-waves.json --acquire` : une vidéo acquise, H.264 et dimensions inspectés.
- Tests finaux de typecheck/build général non relancés; les validations pertinentes du pipeline média sont ciblées.

## Galerie complète des tests

Les manifestes Pexels, Pixabay, Mixkit, Sintel/Blender et Clip.Cafe du 12 octobre, ainsi que les acquisitions Openverse et Coverr du 13 octobre, ont été réunis dans [`work/media-research-tests/all-providers-review.json`](../../work/media-research-tests/all-providers-review.json). Le contrôle commun a inspecté neuf médias, créé leurs aperçus, vérifié les fichiers locaux et analysé deux SRT; la transcription YouTube exportée est également liée depuis la page.

La [galerie de tous les résultats](../../work/media-research-tests/review/gallery.html) est ouverte dans le navigateur Codex à `http://127.0.0.1:3777/`. Son serveur local tourne dans la session de cet essai. Clip.Cafe reste explicitement marqué `reference_only`; la galerie ne confère aucun droit de publication.

La syntaxe pnpm a été vérifiée en lançant directement les options après le nom du script, par exemple `pnpm run video:openverse-search --query "ocean" --limit 1`. Ajouter un autre `--` transmet ce séparateur au programme et fait échouer son analyse d’options; l’aide CLI et les guides agents ont été corrigés en conséquence.

## Recontrôle des connexions — 13 octobre 2026

Le précontrôle Sites a été relancé sans lire ni afficher les secrets : Pixabay répond `ready` avec zéro bloqueur; Pexels répond `blocked` parce qu’aucune clé n’est enregistrée. La page d’aide officielle Pexels, consultée le 13 octobre, indique que l’émission de nouvelles clés reste suspendue. La route publique Pexels déjà testée ne dépend pas de cette clé.

Le plugin vidIQ est proposé dans l’application mais le contrôle d’état indique `installed: false`; aucun MCP YouTube dédié n’est donc connecté dans cette session. Le parcours navigateur de transcription YouTube reste testé et documenté. La galerie complète répond HTTP 200 sur `http://127.0.0.1:3777/`. Le téléchargement API Pixabay éprouvé concerne la vidéo 1028; l’endpoint photo authentifié Pixabay n’est pas déclaré prêt faute d’essai réel. Aucun frais ni abonnement n’a été engagé.
