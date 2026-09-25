# Production de la formation Codex dans CapCut

## Contexte

Le 25 septembre 2026, l’utilisateur a demandé de réaliser de manière autonome la vidéo de formation Codex de 60 secondes du projet `00000004` et de laisser le montage prêt dans CapCut. Le brouillon lié est `FB9D2FFD-4FD3-48BF-8838-41C894F49AEA`, titre exact `Formation Codex — prise en main en 1 minute`.

## Symptôme observé

Le projet ne contenait auparavant que son plan, sa narration écrite et ses prompts. Le brouillon CapCut avait cinq pistes système vides et aucun segment. Les adaptateurs CapCut de découpe ne répertoriaient pas la version installée 9.5.0.4035, schéma 360000.

## Cause confirmée

Les documents de préproduction avaient été préparés sans créer de médias ni de montage. Aucune capture réelle de Codex n’était présente dans le brouillon. L’inspecteur `capcut_split.py` n’a pas d’adaptateur d’édition 9.5; le service d’export natif exact reste indisponible.

Lors du premier lancement du nouvel exporteur de production, son manifeste pointait les huit clips depuis le mauvais niveau de dossier. Le contrôle des fichiers a refusé l’export avant toute écriture dans CapCut. Le chemin du manifeste et le script de rendu ont été corrigés avant la reprise.

## Résolution

- Création de huit scènes de motion design vectoriel avec Remotion; les maquettes d’interface portent la mention « ILLUSTRATION ».
- Génération locale de la narration française avec Piper `fr_FR-siwis-medium`; chaque clip MP4 possède son audio.
- Création d’un aperçu MP4 vertical 1080 × 1920, 30 i/s, 60 secondes dans `public/demos/codex-formation-60s-preview.mp4`.
- Ajout du script `tools/render-codex-training.mjs`, de l’entrée `video.codex-training-render` au registre des scripts agents et de la commande `pnpm run video:codex-training`.
- Ajout initial du service transactionnel `tools/capcut-production-export.mjs`, de la commande `pnpm run capcut:production-export` et de l’entrée `capcut.production-export`. Sa première version a servi à assembler les huit clips dans le brouillon vide.
- Assemblage dans CapCut sur `Track Content · Codex · Formation 60 s` : scènes 01–07 de 8 secondes et scène 08 de 4 secondes. Les cinq pistes préexistantes sont conservées.
- Mise à jour du dossier projet, de sa narration, des consignes CapCut et du registre des scripts.

### Réutilisation pour les prochains projets

À la suite de la demande du 25 septembre, l’exporteur a été généralisé pour accepter un nombre variable de clips et des durées différentes. Il vérifie maintenant les flux réels avec `ffprobe`, le format vertical du manifeste et le canevas du brouillon. Une piste nouvelle est ajoutée après la fin de la timeline existante, les données préexistantes sont comparées aux snapshots et CapCut doit rester fermé.

Le script `tools/create-capcut-manifest.mjs` (`pnpm run video:capcut-manifest`) construit le manifeste à partir des MP4 du dossier d’un projet et de l’identité confirmée dans `Info.md`. Les entrées `video.capcut-manifest` et `capcut.production-export` sont dans `tools/agent-script-registry.mjs`; le parcours est documenté dans `tools/video-production/README.md` et un exemple réutilisable se trouve dans `tools/video-production/manifest.example.json`. Les composants et durées de narration propres à une vidéo restent dans son projet.

## Prévention

- Pour les clips rendus par script, utiliser `video.capcut-manifest`, puis `capcut.production-export`; ne pas modifier les fichiers de timeline avec une commande ad hoc.
- Garder `manifest.clips[].file` relatif à la racine de `project/00000004`, pas au sous-dossier `production/`.
- L’exporteur refuse toute identité imprécise, canevas ou média non conforme, CapCut ouvert, conflit de nom de piste ou miroir divergent; ne jamais contourner ces gardes.
- Pour une autre production, générer un nouveau manifeste depuis son propre dossier `Info.md`; ne jamais recycler les IDs ou les chemins d’un manifeste d’un autre projet.
- Ne jamais présenter l’aperçu Remotion comme un export natif CapCut. L’export final natif doit encore être fait depuis l’éditeur.

## Validation

- Aperçu 1080 × 1920, 30 i/s, 60 secondes, flux audio présent; la planche de contrôle des huit scènes a été examinée visuellement et l’espacement de la scène finale corrigé.
- Inspection CapCut sans erreur de validation : 6 pistes, 8 segments sur la nouvelle piste, timeline 60 secondes; les quatre miroirs ont le même SHA-256.
- Les huit médias internes existent, contiennent l’audio et ont un SHA-256 identique à leur clip source.
- Audit de parité Studio / dossiers : 4 dossiers, 4 projets Studio, zéro erreur.
- Réutilisation : contrôles de syntaxe Node réussis pour les scripts modifiés; un `--dry-run` sur `00000004` a mesuré huit clips 1080 × 1920 à 30 i/s, une durée vidéo exacte de 60 s et les IDs de `Info.md`, sans écrire le manifeste. L’inventaire CapCut confirme le canevas 9:16 de 1080 × 1920. Le projet CapCut n’a pas été réexporté ni modifié pendant cette généralisation.

## Limites

Le rendu MP4 montré dans le chat est l’aperçu Remotion utilisé pour fabriquer les éléments et vérifier le montage. L’export MP4 final depuis CapCut n’a pas été lancé, et le projet n’a pas encore été relu visuellement dans la fenêtre native de CapCut. La chaîne réutilisable exige actuellement des clips verticaux 1080 × 1920 à 30 i/s et le schéma CapCut 360000.
