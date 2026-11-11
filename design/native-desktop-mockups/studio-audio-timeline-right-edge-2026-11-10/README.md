# Correction du bord droit de la timeline Audio — 10 novembre 2026

## Demande et périmètre

Dans les captures fournies, **Montage vidéo** et **Timeline** remplissent leur largeur disponible. Dans **Audio**, une bande vide subsiste à droite du canevas; la capture `baseline/audio-annotated.png` l’encadre en rouge. L’objectif est que la timeline Audio utilise toute la largeur après la colonne des pistes et que son défilement horizontal puisse atteindre la fin du contenu.

Le périmètre couvre les timelines **Montage vidéo**, **Timeline**, **Texte** et **Audio** pour comparaison. Le changement attendu est dans le propriétaire de la timeline Audio; les trois autres vues gardent leur géométrie et leurs contrôles.

## Preuves de départ

- `baseline/montage-video.png` et `baseline/timeline.png` : captures fournies par l’utilisateur où le canevas atteint le bord droit disponible.
- `baseline/audio.png` : capture Audio sans annotation; `baseline/audio-annotated.png` est la même vue avec la zone signalée.
- La capture Desktop live n’a pas pu être obtenue : la demande `snapshot` a expiré et le statut suivant n’a trouvé aucune session active. Les images ci-dessus restent donc les seules preuves visuelles de l’état utilisateur.
- Le code actuel donne `HEADER_WIDTH = 120` et calcule le canevas en retirant cette largeur, mais attache le `ScrollArea` au début de l’UI au lieu du début du canevas. Les lignes et la règle sont peintes 120 points plus à droite. Le viewport perd donc ces 120 points sur son bord droit. Les formes sont peintes à la main sans enregistrer leur largeur comme taille du contenu du `ScrollArea`; le défilement ne peut donc pas se baser de façon fiable sur toute la durée.
- **Montage vidéo** et **Timeline** passent par `draw_timeline_panel`, dont le viewport part après la colonne de libellés et occupe déjà la largeur du panneau. **Texte** place aussi son `ScrollArea` après sa colonne fixe. Ces implémentations n’ont pas le même décalage que **Audio**.

## Proposition pré-code

![Proposition de timeline Audio pleine largeur](mockup/audio-timeline-full-width.png)

Cette proposition repart de la capture Audio fournie. Elle conserve le shell, les libellés, les quatre rangées et le clip visible; elle prolonge le fond et la grille dans la bande libre. Les repères 20,5–21,5 s sont une extrapolation visuelle de l’échelle, pas une mesure de la durée du clip utilisateur.

Implémentation visée : garder fixes les libellés à gauche, placer le viewport horizontal juste après eux et lui donner toute la largeur restante; déclarer la largeur du contenu à partir de la durée et du zoom, puis peindre depuis l’origine effective du contenu afin que le défilement déplace aussi règle, clips et playhead. Aucun bouton ni style de timeline n’est ajouté ou renommé.

Le rendu déterministe est reproductible avec `mockup/render-proposal.ps1`. La proposition est une correction fonctionnelle ciblée, sans refonte visuelle.

## Points de revue

- À largeur 1920, la règle et les rangées occupent toute la largeur après la colonne des pistes; aucun vide fixe de 120 points ne reste à droite.
- Si la durée à l’échelle dépasse la largeur visible, le contenu garde sa largeur complète et le défilement horizontal peut atteindre son extrémité.
- Les libellés de pistes restent fixes et les positions temporelles des clips, graduations et playhead restent cohérentes pendant le défilement.
- À largeur compacte, le défilement reste limité au canevas Audio; les vues **Montage vidéo**, **Timeline** et **Texte** ne changent pas.

## Implémentation et contrôle — 10 novembre 2026

Dans `native/track-content-desktop/src/app/editing_studio_audio_ui/timeline.rs`, le viewport horizontal commence maintenant après les libellés fixes et s’étend jusqu’au bord droit du panneau. Sa taille de contenu est déclarée à partir de la durée de la composition et du zoom; règle, clips et playhead sont peints en tenant compte du défilement. La hauteur des quatre rangées réserve aussi l’espace complet de la barre horizontale lorsqu’elle apparaît. La largeur minimale egui du viewport est ramenée à zéro pour respecter le canevas réel, même dans un panneau exceptionnellement étroit.

La vérification `git diff --check` passe pour le correctif. Le build diagnostique avec `gui-diagnostics` n’a pas abouti : le compilateur signale des erreurs dans d’autres fichiers actuellement modifiés du dépôt (`local_voice_sync_request` non résolu dans `visual_variation_ui.rs`, `voice_paths_valid` absent dans `script_ui.rs`, et `VoiceUiState` absent de `app_state`). Aucun de ces fichiers n’a été modifié pour cette correction. Aucun test automatisé n’a été lancé.

Aucune capture post-build ni vérification interactive du défilement n’a pu être faite tant que le build reste bloqué par ces erreurs. La capture utilisateur et la proposition ci-dessus restent les seules preuves visuelles; elles ne démontrent pas le comportement compilé. Le diagnostic de géométrie et le correctif source sont consignés, mais la validation visuelle finale reste à faire après rétablissement d’un build compilable.
