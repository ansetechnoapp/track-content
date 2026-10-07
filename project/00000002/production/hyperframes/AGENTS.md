# Production HyperFrames — projet 00000002

Le `AGENTS.md` à la racine du dépôt et `project/AGENTS.md` priment. L’identité canonique est le dossier `project/00000002` : titre `La discipline bat la motivation`, `projectId` `projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952`, `draftId` `DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84`.

## Décisions confirmées

- La narration Edge TTS Vivienne de 25,97 s est approuvée. `assets/narration-v1.mp3` et `assets/narration-v1.srt` proviennent de l’artefact approuvé; ne pas les régénérer ni les remplacer.
- La construction de cabane présente dans le brouillon CapCut n’illustre pas le thème sportif. Ne pas la reprendre ni modifier la timeline existante.
- La direction visuelle de cette composition est documentée dans `BRIEF.md`, `STORYBOARD.md` et `frame.md`.

## Autorités et commandes

- La composition source reste dans ce dossier canonique, lié au dossier Studio du projet par le gestionnaire existant.
- Employer `pnpm` pour les dépendances Node; le pin de composition est `hyperframes@0.8.138`. Le moteur de rendu intégré à Desktop doit toutefois rester celui validé par son précontrôle (version 0.8.41 selon le runner actuel).
- Le contact sheet peut être généré avec les commandes `check`/`snapshot` de HyperFrames. Le rendu final se lance uniquement via le catalogue d’agents Track Content et attend l’approbation fraîche dans Desktop; conserver le bail `heavy-render` partagé.
- Aucun script de ce dossier ne lance directement `render` ou `publish`. Toute sortie finale doit conserver la voix, être enregistrée dans la bibliothèque Desktop partagée, puis être contrôlée avant une insertion dans une nouvelle piste CapCut.

## Composition déterministe

- Les visuels sont des SVG originaux locaux et le son approuvé. Aucun média distant ni requête réseau n’est requis.
- Respecter les contrats HyperFrames : attributs de durée, clips visuels, un seul timeline GSAP en pause par composition et identifiant correspondant, sélection/seek déterministe.
- Le fichier MP3 reste une piste audio de la composition avec `data-start="0"` et durée `25.97`; ne pas exporter une vidéo silencieuse.
- Tout résultat à écouter ou valider doit être exposé dans l’interface Track Content avec un état explicite de validation attendue.
