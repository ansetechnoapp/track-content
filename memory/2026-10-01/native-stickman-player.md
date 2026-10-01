# Lecteur natif des pages Stickman — 1 octobre 2026

## Contexte

Portage des deux pages Stickman vers Track Content Desktop, avec vérification du lecteur intégré et correction de la parité du prompt des presets.

## Symptôme observé

Le lecteur natif décodait le clip de démonstration dans egui, mais le curseur autorisait une position à 4,999 s pour une vidéo de 5 s à 15 i/s. Cette position peut se trouver après la dernière image. Le prompt natif remplaçait aussi la phrase d’accent par la description générale du preset, différente du texte de la page source.

## Cause confirmée

La limite de recherche était fixée à la durée moins une milliseconde, sans tenir compte de l’intervalle d’image (environ 66,7 ms à 15 i/s). Dans `reuse_prompt`, le champ `description` du preset était utilisé à la place de l’accent précis présent dans les textes web : foulard jaune signature, aucun accessoire encre pure ou cravate rouge mini-business.

## Résolution

- Le lecteur emploie désormais une position de recherche maximale de 4,933 s, soit la dernière image à 15 i/s; le curseur n’offre pas une position après la dernière image. « Lire » repart du début après la fin, et « Recommencer » repart explicitement à zéro.
- Le lecteur intégré reste disponible sur les deux pages avec lecture, pause, reprise depuis la position conservée, recherche et rendu vidéo à 270 × 480 dans egui.
- Le lecteur rejette maintenant les images RGBA tronquées et remet correctement l’état en erreur si la création de son thread échoue.
- Le prompt natif décrit les trois accents avec les mêmes expressions que la page source.
- La page modèle indique que le MP4 exporté et aperçu reste commun aux presets; le changement de preset ajuste le prompt, pas les pixels du clip.
- La matrice de parité, le catalogue et le README signalent le lecteur intégré ainsi que l’absence de rendu vidéo personnalisé et de runtime FFmpeg empaqueté.

## Prévention

Pour un lecteur vidéo échantillonné à une cadence donnée, borner la recherche à une image valide (`durée - intervalle d’image arrondi au supérieur`) et tester une position de début, une position médiane et la dernière image. Garder séparés le texte du prompt et la description marketing du preset.

## Validation

- Lecture FFmpeg temps réel du clip source : 75 images RGBA 270 × 480 sur cinq secondes, 518 400 octets par image, code de sortie 0.
- Recherches directes à 0,000 s, 2,400 s et 4,933 s : une image complète de 518 400 octets à chaque position, empreintes SHA-256 distinctes, code de sortie 0.
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --quiet` : 69/69 tests réussis après les corrections.
- Après ajout des contrôles EOF, image tronquée et limite de recherche : la même commande passe 72/72 tests.
- `git diff --check` sur les fichiers modifiés : aucune erreur d’espacement.

## Limites / risques

Le lecteur n’a pas encore été exercé par un clic manuel dans une installation Release. Le dossier `native/track-content-desktop/runtime/` est absent et HyperFrames n’est installé ni dans `node_modules` ni dans le runtime. L’installateur autonome n’est donc pas assemblable sur l’état courant. Le sélecteur de preset adapte le prompt, mais le rendu vidéo reste le MP4 de démonstration commun; aucune scène personnalisée n’est produite.
