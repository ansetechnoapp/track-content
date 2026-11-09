# Maquette — Captures vidéo du projet & Revue dans Frame sélectionnée

## Fichiers
- `mockup-video-captures-1920x1028.png` : maquette déterministe à l'échelle native 1920 × 1028.
- `render_mockup.py` : script reproductible de génération du photogramme de maquette.
- `implementation-spec.md` : spécification détaillée des états, composants et règles de cache.

## Résumé de la proposition
La maquette résout la demande utilisateur d'analyser une vidéo du projet sous forme de frames par seconde pour profiter de l'espace commentaire (`Point`, `Zone`, `Corriger`, `Refaire`, `Remarque`), tout en proposant un bouton de purge immédiat pour préserver l'espace disque de la machine et un algorithme intelligent évitant les flous de mouvement.
