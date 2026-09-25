# Production vidéo réutilisable par les agents

Ce guide accélère l’assemblage de clips locaux dans CapCut. Les animations, captures, séquences générées, vidéos déjà disponibles et narrations restent des choix propres à chaque projet; le manifeste et l’export CapCut sont communs.

## Parcours rapide

1. Lire `AGENTS.md`, `project/AGENTS.md`, `project/Index.md`, `memory/index.md` et la mémoire vidéo correspondante.
2. Préparer les MP4 dans le dossier du projet, par exemple `project/00000008/production/capcut-media/`. Le manifesteur trie les noms naturellement (`scene-2.mp4` avant `scene-10.mp4`). Garder les clips verticaux 1080 × 1920, 30 i/s.
3. Générer le manifeste depuis l’identité déjà vérifiée dans `Info.md` :

   ```powershell
   pnpm run video:capcut-manifest -- --project 00000008 --media-dir production/capcut-media --track-name "Track Content · Sujet · Montage"
   ```

   `--project` est l’identifiant local du dossier. Le dossier média est relatif à ce projet. Le script mesure chaque flux vidéo avec `ffprobe` et crée `project/00000008/production/capcut-manifest.json`. Pour raccourcir volontairement un clip, diminue `durationSeconds` en conservant `sourceDurationSeconds`; le segment sera coupé à cette durée depuis son début. Ajoute `--dry-run` pour prévisualiser les valeurs sans écrire. Si le manifeste existe déjà, l’outil s’arrête; après contrôle, `--replace` permet explicitement de le régénérer.

4. Fermer CapCut puis lancer l’assemblage protégé :

   ```powershell
   pnpm run capcut:production-export -- --manifest project/00000008/production/capcut-manifest.json
   ```

5. Lire le rapport JSON de sortie, puis ouvrir le brouillon CapCut du projet et relire la nouvelle piste avant l’export final natif.

## Contrôles pris en charge

- Titre exact, `projectId` et `draftId` tirés de `Info.md` et comparés au brouillon CapCut sélectionné.
- De 1 à 100 MP4, ordre de scène et durées variables; le total doit correspondre au manifeste.
- Résolution, cadence, durée et présence audio vérifiées sur les fichiers réels avec `ffprobe`.
- CapCut fermé, schéma 360000 pris en charge, canevas vertical 9:16 correspondant, piste au nom unique.
- Copie dans le dossier média interne du brouillon, une seule nouvelle piste ajoutée après la fin de la timeline existante, contrôle des miroirs, snapshots et restauration en cas d’échec.

Le workflow actuel vise les clips 1080 × 1920 à 30 i/s. Les scènes visuelles et les outils employés pour les produire restent adaptables au sujet; cette chaîne n’impose pas de générer toute la vidéo avec un modèle.

## Rendre les outils plus rapides pour les prochains agents

- Appeler les scripts répertoriés au lieu de reconstruire les mêmes étapes à la main.
- Garder les scripts génériques pilotés par manifeste. Les identifiants et décisions créatives propres au projet restent dans son dossier.
- Pour ajouter une étape commune, l’ajouter à `package.json`, à `tools/agent-script-registry.mjs` et à ce guide.
- Ne jamais écrire directement dans les JSON CapCut avec un script ad hoc; étendre l’exporteur protégé et mettre à jour ses consignes si un cas d’usage réutilisable manque.
- Ne jamais utiliser le navigateur. Piloter les outils avec des scripts, API et CLI déjà installés.
