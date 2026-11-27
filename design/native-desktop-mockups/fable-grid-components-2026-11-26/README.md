# Pilote Fable CSS Wave Card — 26–27 novembre 2026

## État vérifié — 27 novembre 2026

Les manifests actifs sont en **v3** et épinglent `fable-kinetic-tech` **1.4.2**, SHA-256 `689c58ad185682c832bd36b6555a39b84798881fdd017c229088f75b4cd09b63`. La scène `Fable CSS Wave Card 7×7` applique **3 `GraphicClip` + 6 `TextClip` + 0 `VideoClip` source**, pour 1,6 s. La CLI a modifié puis relu un texte, et `template show` retourne les composants avec leur vrai type de clip et vérifie le skill lié.

Le [playbook v3](../../../templates-hub/playbooks/fable-5-2-reel-playbook.v3.json) assemble sept scènes v3 sur 28 s : l’application synthétique rapporte **13 graphismes, 30 textes et 0 vidéo source**. Il condense volontairement la vidéo de référence de 47,55 s; ses scènes de 4 s ne reproduisent pas le minutage original.

Le [rendu v3](visual-review/fable-css-wave-card-preview-60fps-v3/preview.mp4), son [reçu](visual-review/fable-css-wave-card-preview-60fps-v3/receipt.json), son [manifeste](visual-review/fable-css-wave-card-preview-60fps-v3/manifest.json) et sa [planche de revue](visual-review/fable-css-wave-card-preview-60fps-v3/contact-sheet.png) sont enregistrés localement. HyperFrames 0.8.41 a produit un MP4 H.264 de **1,6 s, 1080 × 1920, 60 i/s, 96 images**, SHA-256 `65727eb33191f30069583ab381d82e5c92ae673cc9bd6d0eec0b479f79e0cd76`; FFprobe a décodé 96 images, toutes différentes, sans répétition exacte d’une image à la suivante. Le reçu indique `sourceAssets: []` et `videoClipVariations: []` : le MP4 original n’est pas utilisé comme fond.

La revue des planches et des images décodées confirme que l’onde ne se fige plus, mais **pas la parité visuelle**. Le fond reste plus uniforme que la source et les poses/rythmes de la grille ne sont pas une reproduction image à image. La lecture intégrale à vitesse réelle n’a pas été faite; ce contrôle n’est donc pas une validation créative finale. Les clips natifs autonomes pour HTML/CSS/JavaScript animé, GSAP, Three.js, GIF et les rôles A-roll/B-roll restent à concevoir. Le projet utilisateur `0927` n’a pas été modifié; l’application de template et le rendu ont utilisé une composition synthétique isolée.

La planche de référence WebP de 65 406 octets est visible sur [ImageKit](https://ik.imagekit.io/lzhljqklj/track-content-boards/cb07446740393b664bf51b784c162601780094640506fc6c4128f5a8dacb2337.webp?tr=orig-true). Le dernier inventaire documenté (26 novembre) indique un seul upload, sur ImageKit; Publitio et Cloudinary sont à zéro. Le rendu v3 et le MP4 source n’ont pas été téléversés.

La refonte de l’inspecteur du playbook est implémentée et documentée dans [inspector-refonte-v1](inspector-refonte-v1/README.md).

La séparation entre MP4 source, publication d’origine et planche hébergée est documentée dans [la fiche provenance v1](provenance-reference-v1/README.md).

## Ce que j’ai compris

La demande porte sur un gabarit qui apprend d’une référence et transforme sa scène en composants que l’agent peut déplacer, modifier et réutiliser. La vidéo source et sa planche sont des références d’analyse; la vidéo ne doit jamais être utilisée comme fond de la reproduction.

La capture vidéo de l’utilisateur confirme le défaut initial : des calques de scène apparaissaient comme du texte dans la timeline. Le pilote choisi est le carton CSS `Fable CSS Wave Card 7×7`, repéré à `00:13.400` dans la vidéo d’environ 48 secondes. La fiche Skillry attribue la vidéo à @iamwesleysmits, la classe comme motion graphics et rapporte que le créateur l’a faite en code avec Fable 5.2 dans T3 Code; elle ne fournit pas son prompt exact ([fiche source](https://skillry.dev/ai-videos/fable5-2/iamwesleysmits-599912)).

## État du pilote

- Le manifeste crée trois `GraphicClip` — fond, cadre et grille 7×7 — et six `TextClip` éditables — kicker, titre, nom de fichier, mot-clé CSS, reste du code et signature — chacun sur sa piste dédiée. Aucun clip de la scène ne contient la vidéo originale.
- La composition synthétique CLI contient trois graphismes, six textes et zéro clip vidéo source. L’interface native classait déjà le fond, le cadre et la grille comme **Graphisme** et les copies comme **Texte**; les anciennes captures du 26 novembre ne reflètent pas encore les six textes de la composition actuelle.
- Le renderer natif, PixiJS et la scène HyperFrames savent rendre les nouveaux clips graphiques. `VectorRig.Grid` accepte maintenant une couleur qui suit l’onde et une couleur de centre; le texte natif se réduit pour tenir dans la largeur de son bloc.
- Le manifeste relie le template au skill `fable-kinetic-tech`, au hash local de la planche et à son URL ImageKit. La fiche du template affiche le skill, le pêle-mêle, la vignette et les actions **Ouvrir** / **Copier**.
- Côté agent, `editing-studio template show <id>` renvoie `linked_skill.markdown`, ses règles, le hash du pêle-mêle, son chemin local et ses URL; la propriété `components` décrit les vrais clips de la recette (`graphic`, `text`, rôle, piste et contenu) au lieu de présenter les pistes comme des composants. `template apply` n’injecte pas le skill automatiquement : le skill d’entrée HyperFrames impose maintenant à tout agent d’appeler `show`, de vérifier le hash du skill et d’inspecter la source et la planche avant d’appliquer.
- L’usine `tools/template-factory.mjs` écrit maintenant une fiche de provenance versionnée avec l’empreinte SHA-256 du MP4 et son poids, puis la relie au manifeste. Les métadonnées créateur, plateforme et pages source sont facultatives; les droits démarrent à `unverified`. Les manifests ne sont plus écrasés quand le même slug est réutilisé.
- L’option agent `Stockage en ligne du pêle-mêle` est reliée à `--sync-cdn`. Elle envoie seulement le WebP; elle ne téléverse pas la vidéo. Le pool configure actuellement ImageKit, Publitio et Cloudinary; le registre contient une seule planche distante sur ImageKit.
- La factory produit désormais un clip `graphic` pour son fond vectoriel et des clips `text` pour les libellés. Un widget HTML/CSS sécurisé peut être intégré au style d’un `GraphicClip`, mais la timeline n’en fait pas un clip de code autonome; aucun JavaScript n’est exécuté. La factory ne reconstitue pas encore fidèlement l’animation : elle extrait des repères, une palette et une grille d’images, puis produit un gabarit procédural à affiner.

## Preuves visuelles

Les PNG `graphic-reviewed`, `template-reviewed` et `graphic-clean-verified` sont des captures historiques de builds antérieurs. La [capture native actuelle de la timeline](captures/graphic-v3-current-2026-11-27/editing-studio-montage-video.png) et son [reçu](captures/graphic-v3-current-2026-11-27/snapshots.json) proviennent du build isolé `gui-diagnostics`, SHA-256 exécutable `0D81F2907BB7B6418EC6F2D79378B03BE20811177A06DE1EE877EDA6DAA7A0E3`. La capture affiche le manifeste v3 `Fable CSS Wave Card 7×7`, 1,6 s, avec trois pistes `Graphisme` et six pistes `Texte`; aucun clip vidéo source n’est présent. Le projet est une fixture synthétique isolée, sans médias utilisateur.

Le clip `Graphisme · Cadre de fenêtre` est sélectionné et le panneau expose seulement `Position X` et `Position Y`. Le lecteur affiche encore `Préparation…`; cette image confirme donc les types de clips et l’état visuel de cette fixture, pas la lecture intégrale, les interactions souris, le paquet de production ou la parité créative avec la source. Le projet utilisateur `0927` et la fenêtre Desktop déjà ouverte n’ont pas été utilisés ni remplacés. La capture plus ancienne `graphic-versioned-verified-2026-11-27` conserve son reçu historique et ne prouve pas le chargement du manifeste v3.

## Stockage

La planche WebP content-addressed fait **65 406 octets**. Son URL ImageKit répondait **HTTP 200** le 27 novembre avec `Content-Type: image/webp` et une taille de 65 406 octets : [ouvrir la planche de référence](https://ik.imagekit.io/lzhljqklj/track-content-boards/cb07446740393b664bf51b784c162601780094640506fc6c4128f5a8dacb2337.webp?tr=orig-true). Le dernier inventaire fournisseur (26 novembre) indique zéro upload Publitio et zéro upload Cloudinary; le rendu v3 est local et le MP4 source n’a pas été téléversé.

Pour des milliers de gabarits, la recommandation est de garder les manifests et skills versionnés dans Git, puis de stocker chaque planche une seule fois dans le CDN choisi, avec son SHA-256, son URL, son type MIME, sa taille et un reçu d’upload. Le hash du contenu sert de clé de dédoublonnage; les identifiants propres à un fournisseur restent des métadonnées. ImageKit possède une API d’upload de fichiers ([référence officielle](https://imagekit.io/docs/api-reference/upload-file)); Cloudinary distingue son identifiant d’asset immuable du `public_id` utilisé pour les URL ([référence officielle](https://cloudinary.com/documentation/ts_asset_id_vs_public_id)); Publitio expose aussi des versions dérivées de médias ([référence officielle](https://publit.io/docs/)). Ce sont des capacités documentées, pas une raison de répliquer chaque planche sur les trois services. Cette règle de stockage proposée n’est pas encore un registre fournisseur universel.

Le 26 novembre, une récupération HTTP de l’URL ordinaire a renvoyé un JPEG optimisé de 198 012 octets, différent du WebP local. Avec [`?tr=orig-true`](https://ik.imagekit.io/lzhljqklj/track-content-boards/cb07446740393b664bf51b784c162601780094640506fc6c4128f5a8dacb2337.webp?tr=orig-true), ImageKit a renvoyé un WebP de 65 406 octets dont le SHA-256 est exactement `cb07446740393b664bf51b784c162601780094640506fc6c4128f5a8dacb2337`. Cette vérification ne téléverse rien. Le comportement d’optimisation et l’option de récupération de l’original sont décrits par [ImageKit](https://imagekit.io/docs/core-delivery-features).

## Écarts à résoudre avant de dupliquer le modèle

- Le rendu v3 a été regardé sur neuf images réparties sur 1,6 s et décodé en entier : les 96 images décodées diffèrent, sans répétition exacte d’une image consécutive. La comparaison visuelle par planches montre encore un fond plus uniforme, des poses et un rythme de grille différents et aucune transition intégrée vers la carte rouge suivante. La parité créative image à image reste ouverte.
- La fonte, les espacements, les silhouettes des cases et le minutage doivent encore être réglés en comparant des mêmes instants de la source et du rendu. Les 96 empreintes distinctes prouvent que la séquence ne reste plus figée; elles ne prouvent pas sa fluidité ni sa fidélité esthétique.
- `TemplateManifest` reconnaît cinq clips natifs : texte, graphisme, image, vidéo et audio. `VectorRig` et le widget HTML/CSS paramétré sont stockés dans le style d’un `GraphicClip`; le widget accepte HTML/CSS sans JavaScript, script intégré ni ressource réseau. Il reste donc un clip graphique éditable, pas une nouvelle sorte de clip de code.
- Timeline sait importer les images fixes JPG/JPEG, PNG, WebP et SVG; un GIF animé est reconnu par certains importeurs, mais le décodeur et l’aperçu Timeline ne sont pas livrés. Le manifeste de template a un champ générique `role`, mais le `VideoClip` inséré ne porte pas de champ sémantique A-roll/B-roll dédié. Les pistes audio distinguent déjà voix, musique et effets.
- Le Desktop de production déjà ouvert n’a pas été remplacé. La capture native actuelle montre le build `gui-diagnostics` isolé, pas le paquet de production ni l’état de la fenêtre utilisateur.
- Le build sur `target/debug` a compilé la source mais n’a pas pu remplacer son `.exe`, utilisé par un processus Desktop déjà ouvert. Le build `gui-diagnostics` a ensuite réussi dans `target/codex-gui-diagnostics-2026-11-27` sans toucher à ce processus; deux avertissements `dead_code` préexistants subsistent. Le chargeur du hub conserve maintenant le manifeste de numéro de version le plus élevé par identifiant, avec un ordre de lecture stable; les anciens fichiers restent présents.

## Architecture recommandée pour les prochaines briques

Garder les cinq clips natifs comme base de la timeline. Ajouter les moteurs de dessin et de code comme capacités versionnées d’un `GraphicClip` — HTML/CSS sécurisé d’abord, puis GSAP ou Three.js avec rendu déterministe et inspecteur adapté — au lieu d’afficher leur code comme texte. Porter le rôle A-roll/B-roll en métadonnées explicites d’un `VideoClip`. Prendre en charge les GIF animés comme média image temporel avec décodage par frame, plutôt que d’introduire un clip distinct si ses contrôles restent ceux d’une image. Chaque capacité devra avoir son aperçu, ses paramètres modifiables, ses dépendances/hashes et la même sortie dans l’aperçu natif et le rendu exporté.

## Contrôles historiques

Les notes de compilation et les nombres de clips ci-dessous décrivent les états du 26 novembre. Ils ne remplacent pas les vérifications datées du 27 novembre ci-dessus. `node --check` avait réussi pour `composition-renderer.js` et `studio-hyperframes-scene.mjs`; le manifeste parse en JSON. Aucun nouveau test automatisé n’a été lancé pour la continuation visuelle.

### Continuation provenance + factory

Le contrat source accepte maintenant les métadonnées manquantes, enregistre l’empreinte et le poids du fichier étudié, et garde un même identifiant sous des versions immuables. La factory réutilise une fiche identique, crée une nouvelle version si ses métadonnées changent, et attribue une version supérieure au manifeste plutôt que d’écraser l’ancien fichier. L’index FTS5 demeure une commande explicite après fabrication : `editing-studio template index`.

Le pool vérifié le 26 novembre 2026 déclare les trois fournisseurs configurés. Son registre ne contient qu’un upload ImageKit de 65 406 octets; Publitio et Cloudinary sont à zéro. Cette vérification de statut n’a effectué aucun upload. Le MP4 source de ce pilote reste sur `media.skillry.dev` et l’URL ImageKit désigne uniquement le WebP.

`node --check` passe sur `template-reference-store.mjs`, `template-factory.mjs` et `agent-script-registry.mjs`; `rustfmt --edition 2024 --check` passe sur les deux modules Rust changés; le JSON des schémas et de la fiche pilote parse; `git diff --check` passe. Une ancienne tentative de build avait échoué sur des erreurs de modules sans rapport; la nouvelle compilation diagnostique du 27 novembre est consignée après son résultat final.

### Reprise de la factory

Le téléchargement utilise maintenant un pont entre le flux Web renvoyé par `fetch` et les flux Node, et supprime le fichier temporaire même si le téléchargement échoue. La variable de version du manifeste peut être incrémentée lors d’une collision. Les cinq tests existants `tests/template-factory-and-pool.test.mjs` passent; ils ne couvrent pas une ingestion vidéo complète. Une vérification Cargo antérieure avait attendu le verrou partagé; l’état actuel est établi par la compilation de continuation consignée ci-dessous.


## Inspecteur playbook — build source-parité et maquettes — 26 novembre 2026

Le build diagnostique a finalement réussi après l’observation historique d’échec consignée plus haut. Le bundle `ef40971011940174c1999c2f9f1a6e7b1f088bb9cb5e44d2fe25a57b1d76dab9` contient l’exécutable SHA-256 `87a6ebaf24f96e7cb0842a4d7c24d8e835a09736953b35e9165d132fe06a4368` et le feature `gui-diagnostics`. La fixture `playbook` sélectionne désormais explicitement le manifeste Fable complet. La capture diagnostique synthétique 1920 × 1028 et son reçu sont dans `captures/template-playbook-diagnostic-baseline.png` et `captures/template-playbook-diagnostic-baseline-manifest.json`; `fixtureRevisionUnchanged` est vrai. Trois avertissements morts-code préexistants, aucune erreur.

Les deux compositions de l’inspecteur, sur ce framebuffer de référence, sont dans [`inspector-refonte-v1`](inspector-refonte-v1/README.md). Elles restent des propositions à confronter au rendu post-implémentation. La fenêtre Desktop déjà ouverte n’a pas été remplacée.


La refonte de l’inspecteur du playbook est implémentée et capturée après build; voir [`inspector-refonte-v1`](inspector-refonte-v1/README.md) et la [capture post-implémentation](captures/template-playbook-inspector-post-implementation.png).
