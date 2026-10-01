# Track Content Desktop — lecture native des images CapCut Vectorize — 1 octobre 2026

## Contexte et faits observés

- La route `/tools?tool=vectorize` utilise les ressources du brouillon CapCut lié comme seules sources d’image.
- `tools/capcut-track-export-service.mjs` expose déjà `listCapcutDraftImages(draftId)`. Cette fonction résout le projet depuis l’identifiant CapCut, rassemble les photos déclarées dans `draft_meta_info.json` et `draft_content.json`, puis vérifie les fichiers locaux et calcule une empreinte.
- Le catalogue Desktop impose une liaison persistante unique entre `projectId` et `draftId`, avec égalité exacte des titres Studio/CapCut.
- Le module natif ne proposait jusque-là aucun sélecteur ni aperçu de ses images CapCut.

## Résolution appliquée

- Le pont Node Desktop expose une seule requête interne `vectorize.sources` qui délègue à `listCapcutDraftImages`. Elle renvoie une erreur si le `projectId`, le `draftId` ou le titre exact manque, et revalide le titre retourné par CapCut.
- La GUI résout `draftId` depuis le projet natif actif; elle refuse l’appel si la liaison persistante, l’identifiant actif ou l’égalité des titres ne concordent pas.
- L’écran permet d’actualiser l’inventaire, de choisir une image photo et de l’apercevoir. Il n’affiche pas le chemin local; les noms et identifiants média peuvent être copiés.
- Le décodage d’aperçu accepte uniquement une image renvoyée par l’inventaire CapCut, plafonne la taille à 10 Mio et 24 millions de pixels, et ne copie ni ne modifie de média CapCut.
- Chaque inspection réussie est inscrite dans `operations` pour le `projectId`, avec métadonnées sans chemin local.
- La CLI fermée `vectorize sources <project-id>` utilise la même liaison de la base Desktop et retourne la liste inspectée.

## Prévention

- Ne jamais accepter un chemin libre ou un `draftId` arbitraire pour Vectorize; résoudre l’identifiant depuis le projet Desktop explicitement choisi.
- Vérifier l’égalité exacte des titres avant de lire le brouillon.
- N’exposer comme sources que les photos déclarées par le catalogue du brouillon CapCut.
- Toute future écriture CapCut devra passer par le garde de fermeture, les sauvegardes, l’audit des miroirs et l’ajout append-only sur une copie vérifiée.

## Validation

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 63 réussis, 0 échec.
- `node --check native/track-content-desktop/script-bridge.mjs` : réussi.
- `git diff --check` : réussi; Git rapporte uniquement ses avertissements LF/CRLF.
- Aucun brouillon CapCut réel n’a été ouvert ou modifié pendant cette tranche.

## Limites

- Le profil, le prompt, la copie de source dans la bibliothèque Desktop, la vectorisation SVG, l’aperçu MP4, la persistance des médias générés et l’export dans une piste CapCut restent à raccorder.
- L’installateur utilisateur autonome et la validation visuelle sur un projet de test CapCut restent à faire.

## Vérification complémentaire du 1 octobre 2026

- La compilation complète du binaire a découvert que l’écran vérifiait l’identité du prompt dans le préflight mais pas le champ `promptSha256` du reçu de rendu; le contrôle d’empreinte du prompt a été ajouté.
- Le test catalogue recensait des commandes Vectorize réellement enregistrées sans les inclure dans sa liste de vérification; `vectorize.preflight`, `vectorize.run` et `vectorize.export` y sont maintenant inclus.
- Suite native actuelle : 67 tests réussis. Ce complément ne valide toujours pas l’exécution sur un brouillon réel ni la parité du module.

## Runtime natif autonome — 1 octobre 2026

- Le runner Vectorize ne choisit plus `.venv-video-tools` dans le dépôt. Il fixe Python à `<installation>/runtime/python/python.exe`, le même dossier runtime que Node/FFmpeg/FFprobe; le pont natif transmet explicitement cette racine.
- `vectorize-runtime-requirements.json` décrit les dépendances Python (`vtracer`, `Pillow`), Node (SVGO/Remotion), les fichiers moteur et l’interdiction de téléchargement/installation au lancement. Le préflight existant vérifie toujours leur disponibilité avant le rendu.
- Les modes Release du pont agent et du superviseur refusent maintenant l’absence de `runtime/node.exe`; seul le build debug peut utiliser `node` du PATH. Cela évite qu’une installation semble fonctionner grâce à Node installé ailleurs.
- Validation : test ciblé Vectorize 4/4; tests Rust 69/69; `node --check` et lecture JSON du manifeste réussis.
- Limite confirmée : le runtime autonome et l’installateur n’ont pas encore été construits. Ces changements rendent leurs contrats explicites, mais ne prouvent pas la parité du module ni le fonctionnement sur un compte sans dépôt.

## Vérification de reprise — 1 octobre 2026

- Après les changements partagés au runner, au service de rendu et à l’écran Desktop, `pnpm exec node --check` a réussi pour `vectorize-native-runner.mjs`, `vectorize-service.mjs` et `agent-script-registry.mjs`.
- `pnpm exec node --test tests/vectorize-native-runner.test.mjs tests/agent-script-manager-contract.test.mjs` : 15 réussis, 0 échec. Ces tests couvrent aussi les contrats du gestionnaire, pas uniquement Vectorize.
- `cargo test -j 2 --manifest-path native/track-content-desktop/Cargo.toml` : 69 réussis, 0 échec.
- Le poste a Node 22.23.3 et FFmpeg/FFprobe 8.1.2 accessibles globalement, mais aucun dossier `runtime/` n’est fourni à l’application. Le Python installé est 3.14 avec Pillow; `vtracer` n’y est pas installé. Les outils Inno Setup, NSIS et WiX n’ont pas été trouvés.
- Aucun rendu Vectorize, export CapCut, build Release de livraison ni test d’installation sur compte isolé n’a été réalisé. Ces vérifications restent des conditions de livraison, pas des validations acquises.
