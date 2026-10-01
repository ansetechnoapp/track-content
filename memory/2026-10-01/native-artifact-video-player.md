# Lecteur vidéo intégré aux artefacts Desktop

## Contexte

Le 1 octobre 2026, Track Content Desktop a ajouté un aperçu vidéo dans Opérations et résultats pour les MP4/WebM enregistrés sous `%LOCALAPPDATA%\TrackContent\Desktop`.

## Symptôme observé

L’historique permettait d’ouvrir une vidéo dans l’application Windows associée, mais ne permettait pas de la lire ou de la parcourir dans la fenêtre Desktop.

## Cause confirmée

Le lecteur egui existant était limité aux deux pages stickman et au MP4 intégré; les lignes d’artefacts vidéo n’étaient pas reliées à ce décodeur.

## Résolution

- Ajout d’un bouton « Aperçu intégré » pour les artefacts reconnus comme vidéo depuis le stockage Desktop.
- Réutilisation du lecteur FFmpeg/egui avec lecture, pause/reprise, curseur de position et durée issue des métadonnées, bornée entre 1 et 300 secondes.
- Ajout d’un redimensionnement avec conservation des proportions vers un canevas vertical 270×480 à 15 i/s; les sources paysage sont centrées sur fond plutôt que déformées.
- Revalidation du chemin canonique par `local_desktop_artifact_path` avant le lancement de FFmpeg; le lecteur ne reçoit aucun chemin de fichier arbitraire depuis la CLI.
- Mise à jour de la matrice de parité et du README Desktop.

## Prévention

Garder la lecture dans la fenêtre Desktop limitée aux références d’artefacts validées. Les lecteurs spécialisés par module peuvent réutiliser ce composant; conserver une borne de durée afin d’éviter une session de décodage sans fin.

## Validation

- Suite Rust : 84 tests réussis, aucun échec, y compris la borne de durée et de position.
- FFmpeg embarqué : le filtre `fps/scale/pad/format=rgba` a décodé une image de la vidéo de référence avec code de sortie 0.
- `pnpm run scripts:doctor` : catalogue valide, 76 scripts, 5 raccourcis et 60 commandes pnpm.
- `git diff --check` sans erreur de whitespace; seuls les avertissements Git LF/CRLF préexistants sont présents.

## Limites / risques techniques

Le contrôle visuel de l’aperçu dans l’application installée en Release, la lecture de fichiers audio intégrée, les sous-titres, le volume et les commandes de lecture avancées restent à faire. Les artefacts incompatibles continuent d’utiliser leur action de consultation existante. Cela ne suffit pas à valider la parité totale des modules `/tools`.
