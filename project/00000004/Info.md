# Informations du projet — dossier 00000004

## Identité enregistrée et liaison observée

- Identifiant local du dossier : `00000004`
- Titre exact du projet : `Formation Codex — prise en main en 1 minute`
- Identifiant Studio (`projectId`) : `projet-d68a16ea-7372-4d4e-aaef-eb17a6561668`
- Identifiant CapCut (`draftId`) : `FB9D2FFD-4FD3-48BF-8838-41C894F49AEA`
- Titre CapCut vérifié lors de la liaison initiale : `Formation Codex — prise en main en 1 minute`
- État de la liaison : Studio archivé/D1 confirme l’archivage; le brouillon CapCut est absent de l’inventaire local au 2026-10-04. Identité conservée, aucun brouillon de remplacement créé; remplacement en attente d’une décision explicite.
- Date de liaison connue : 2026-09-25T13:36:40.836Z
- Dernier contrôle : 2026-10-04; état archivé confirmé dans Studio/D1 et draftId historique absent de l’inventaire CapCut local

## Production

- Sujet confirmé : formation courte sur la prise en main de Codex · vidéo de formation
- Type de contenu : Tutoriel
- Durée cible confirmée : 60 secondes
- Style confirmé : dynamique, captivant, avec des illustrations pédagogiques
- Langue de travail proposée : français, d’après la demande formulée en français
- Public proposé : personnes qui découvrent Codex; à préciser si la vidéo vise un autre niveau
- Format observé dans le brouillon CapCut : vertical 9:16, 1080 × 1920, 30 i/s; destination non précisée
- Éditeur final : CapCut
- Réalisation visuelle : huit animations graphiques originales construites par script avec Remotion; les fenêtres d’application portent la mention « ILLUSTRATION »
- Génération vidéo IA : non utilisée; les prompts image/vidéo restent des documents de préproduction
- Narration : français, synthèse locale Piper `fr_FR-siwis-medium`, intégrée à chaque clip
- Musique : aucune; la voix reste seule sur les clips
- Canal de diffusion : à préciser

## Direction visuelle réalisée

Graphisme éditorial vertical sur fond graphite, avec accents turquoise, lavande, corail et citron. La vidéo alterne huit schémas animés de fichiers, de demandes, de planification, de changements de code et de relecture. Les écrans d’application sont des maquettes explicitement signalées comme illustrations, pas des captures de Codex.

- Palette : graphite, blanc cassé, turquoise, lavande, corail et citron.
- Rythme : huit scènes avec animations de cartes, surlignages, progression et coupes franches.
- Source réelle d’interface : aucune; maquettes illustratives utilisées.
- Musique : aucune; narration locale intégrée aux huit vidéos.
- Aperçu MP4 : [codex-formation-60s-preview.mp4](../../public/demos/codex-formation-60s-preview.mp4).
- Manifeste de la piste CapCut : [capcut-manifest.json](./production/capcut-manifest.json).

## État technique observé

- Brouillon CapCut lié : 6 pistes au total; les cinq pistes système d’origine restent vides et une nouvelle piste `Track Content · Codex · Formation 60 s` contient huit clips consécutifs de 8, 8, 8, 8, 8, 8, 8 et 4 secondes.
- Durée CapCut observée : 60 secondes; canevas 1080 × 1920, 30 i/s. Chaque clip vidéo inclut sa narration et ses médias sont copiés dans le dossier du brouillon.
- CapCut installé : version 9.5.0.4035, schéma 360000. `capcut_split.py inspect` ne trouve pas d’adaptateur d’édition 9.5; l’exporteur dédié contrôle le schéma 360000, le titre et les identifiants exacts, CapCut fermé et le canevas 9:16. Il sait préparer d’autres productions à partir de manifestes et ajouter une nouvelle piste après la timeline sans changer les pistes existantes; il vérifie les miroirs et restaure les snapshots en cas d’échec.
- Les quatre miroirs de la timeline sont identiques après insertion; l’inspection rapporte zéro erreur. L’audit Studio/CapCut conserve 4 dossiers, 4 projets Studio et zéro erreur.
- L’aperçu MP4 est rendu par Remotion et sert à visionner le montage. Aucun export MP4 natif depuis CapCut n’a encore été réalisé; le projet CapCut est prêt à être relu et exporté.
- L’interface de production est prioritaire à /tools. Les documents du pack sont organisés dans Prompts/ et Prompts/Scenes/ pour lecture, copie et téléchargement.

## Documents

- Progression et plan complet : [plan.md](./plan.md)
- Page d’entrée des prompts : [Prompts.md](./Prompts.md)
- Narration et références : [Prompts/01-narration-fr.md](./Prompts/01-narration-fr.md)
- Retours de l’utilisateur : [users.md](./users.md), lu avant la spécialisation et toujours vierge.
