**Ce fichier contient des remarques très importantes pour vous aider à mieux réaliser le montage vidéo de ce projet, mais aussi d'autres projets à l'avenir.**

## Pipeline de production — contenu à voix off

Applicable à ce projet et à tout contenu narré (motivation, storytelling). Pour un tutoriel logiciel ou une démo, l'artefact premier est la capture d'écran, pas le texte : ce pipeline ne s'applique pas tel quel.

### Étape 1 — Type de contenu (prioritaire)

- Identifier le type de contenu **avant tout le reste**. C'est primordial.
- Ici : contenu de motivation (sportive), angle « la discipline bat la motivation ».

### Étape 2 — Texte de narration

- Rédiger le texte complet.
- **Portillon utilisateur :** la génération audio n'est lancée qu'après validation explicite du texte.

### Étape 3 — Audio

- Générer l'audio à partir du texte validé (Edge TTS par défaut).
- **Portillon utilisateur :** les étapes suivantes n'avancent qu'après validation explicite de l'audio.

### Étape 4 — Texte minuté (légendes)

- Établir le contenu timecodé du texte / sous-titres / légendes **à partir de l'audio effectivement validé**, jamais d'une estimation sur le texte.
- Précision exigée : à la seconde près. Exploiter les *word boundaries* fournis par le TTS (granularité plus fine que la seconde) plutôt que de les jeter.

### Étape 5 — Analyse rythmique et émotionnelle (avant tout visuel)

- Écouter attentivement l'audio validé et relire le texte pour **repérer les tons, les rythmes et les moments forts** (pics, ruptures, accélérations, silences).
- Cette cartographie est la base de toutes les décisions visuelles : elle détermine combien de moments distincts existent et ce que chacun exige.

### Étape 6 — Stratégie visuelle : imagination et diversité

- **Ne jamais rester figé sur une seule technique** (le duo « génération d'image + HyperFrames » ne suffit pas). Pour chaque moment repéré, choisir le traitement le plus juste, et les combiner quand c'est pertinent :
  - une **image générée** seule ;
  - une **illustration** seule (existante ou créée) ;
  - **image + illustration ensemble** à certains moments ;
  - une **vidéo recherchée librement sur internet**, ou une **partie précise d'une vidéo existante** ;
  - tout autre traitement à inventer selon le sujet (titres, formes, schémas et transitions natifs CapCut).
- Consigner chaque média externe avec sa source et son repérage (instant exact) ; les recherches de médias passent par les surfaces contrôlées du projet (Sites : Pexels, Pixabay), pas par un navigateur libre.
- Si des clips image-vers-vidéo de 8 s sont retenus : 12 prompts image + 1 prompt vidéo par clip. Cette règle ne s'applique pas à une animation HyperFrames faite d'illustrations fixes animées.

### Étape 7 — Mouvement continu de début à fin

- La vidéo doit être **animée de début à fin** (aucun plan figé type diaporama), **quel que soit le moyen** : mouvement d'une image générée, rythme propre d'un clip trouvé, montage CapCut, animation HyperFrames.
- HyperFrames reste un outil privilégié pour composer les mouvements, mais pas un carcan : la diversité des traitements prime sur l'outil unique.

### Étape 8 — Assemblage final (CapCut)

- Tout introduire dans CapCut : les éléments préparés ailleurs y sont importés et **CapCut reste l'éditeur de montage final**.
- Importer le résultat sur une **nouvelle piste** de la timeline courante, sans modifier les pistes existantes.
