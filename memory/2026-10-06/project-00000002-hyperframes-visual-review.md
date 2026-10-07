# Composition HyperFrames et audit visuel — projet 00000002

## Contexte

Le 6 octobre 2026, après l’approbation de la narration française du projet `La discipline bat la motivation`, préparation de sa composition verticale HyperFrames, contrôle des dépendances Desktop et correction des défauts visibles.

## Symptômes observés

- Le premier contrôle de composition montrait un titre final trop large, des légendes imbriquées dans la composition principale et une rotation du repère circulaire qui faisait déborder son centre.
- Les captures ont ensuite révélé que plusieurs légendes sur deux lignes étaient rognées en bas, même quand le contrôle de débordement ne remontait aucun problème.
- Une ligne décorative horizontale croisait le titre de clôture.
- Le précontrôle lancé à la main sans variables runtime cherchait par défaut dans `native/track-content-desktop/resources/`; il indiquait alors que le moteur et Chromium manquaient, bien qu’ils soient livrés dans `runtime/`.

## Causes confirmées

- Les légendes étaient des clips enfants de la composition racine; leur zone, située trop bas, rognait visuellement la dernière ligne.
- La deuxième ligne du titre de clôture était trop grande pour la largeur utile, et le trait décoratif partageait sa hauteur.
- Le runner ne choisissait le runtime du dépôt que si `TRACK_CONTENT_DESKTOP_RUNTIME_DIR` était renseigné. L’appel CLI isolé ne fournissait pas cette variable.
- Le contrôle de layout automatisé ne détectait pas le rognage visible des légendes; l’inspection des captures était nécessaire.

## Résolution

- Déplacement des dix légendes dans `compositions/caption-track.html`, sur une piste dédiée et à une position explicite dans le tiers inférieur.
- Réduction du titre final, suppression du trait qui le traversait et remplacement de la rotation du repère par l’animation de décalage de ses pointillés.
- Attribution d’identifiants stables aux pistes-scènes, retrait de transformations SVG redondantes et verrouillage des commandes locales sur HyperFrames `0.8.41`, la version fournie avec Desktop.
- `resolveRuntime()` choisit maintenant le runtime `native/track-content-desktop/runtime` du dépôt lorsque le moteur empaqueté y existe et qu’aucun chemin explicite n’est fourni. Un chemin explicite reste prioritaire; en son absence, le moteur de `resources/` reste le repli si le runtime du dépôt n’existe pas.
- Mise à jour du plan de production pour refléter la composition achevée, l’aperçu non rendu et la validation vidéo encore attendue.

## Prévention

- Lancer HyperFrames avec le runtime Desktop livré et éviter un CLI `pnpm dlx` récent pour valider une composition destinée au moteur `0.8.41`.
- Inspecter visuellement au moins une image par scène, en plus des contrôles automatiques de layout et de contraste; les captures peuvent montrer un rognage qui échappe aux diagnostics.
- Lors d’un appel local sans configuration Desktop, laisser le runner sélectionner le runtime embarqué; ne pas interpréter l’absence dans `resources/` comme une panne tant que `runtime/` n’a pas été inspecté.
- Garder le rendu et l’insertion CapCut derrière les approbations Desktop correspondantes; conserver les pistes CapCut existantes intactes.

## Validation réalisée

- HyperFrames `0.8.41` : `check --no-browser-gpu --snapshots --at=1.2,8.7,14.6,18.7,24.9 --json` terminé avec 0 erreur, 0 avertissement, 0 constat de layout et 10/10 contrôles de contraste réussis. Les cinq images ont été inspectées; les légendes sont entières et le titre final ne chevauche plus de trait.
- Le précontrôle `hyperframes.preflight` passe sans configuration supplémentaire : projet exact `00000002`, audio présent, moteur `0.8.41`, polices hors ligne, Chromium, FFmpeg/libopenh264 et destination Desktop prêts.
- `pnpm exec node --test tests/hyperframes-native-runner.test.mjs` : 5 réussis, 0 échec. Le test couvre le choix automatique du runtime empaqueté et un chemin explicite absent.
- `pnpm run project:registry-audit` confirme 7 dossiers, 7 projets Studio/Desktop, 6 actifs et 1 archivé, état synchronisé. `git diff --check` termine avec le code 0; Git signale des conversions de fin de ligne LF/CRLF sur les fichiers modifiés.
- Le fichier audio préparé dans la composition mesure 25,968 s et 155 808 octets, avec le SHA-256 déjà établi lors de l’approbation. Le SRT contient 77 entrées.

## Limites

- Aucun MP4 d’aperçu ou final n’a été rendu et aucune piste CapCut n’a été modifiée. La composition reste à approuver pour le rendu aperçu dans Track Content Desktop.
- Les vérifications de précontrôle et les captures sont réalisées; l’interface Desktop et son dialogue d’approbation n’ont pas été observés en fenêtre pendant cette tâche.
