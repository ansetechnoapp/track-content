# Pistes mixtes du Studio de montage — 26 octobre 2026

La capture utilisateur dans [`baseline/`](baseline/studio-user-capture.png) sert d’état de départ; elle n’inclut pas d’identité de build. La proposition applique la demande textuelle : une piste peut contenir plusieurs types d’assets, et le glisser-déposer vise la rangée et l’instant sous le pointeur.

## Maquettes de l’interaction

- [Pistes génériques avec vidéo, image, texte et audio](proposal-mixed-tracks.png)
- [Dépôt d’une image depuis Médias vers la timeline](proposal-asset-drop.png)
- [Déplacement d’un clip d’une piste vers une autre](proposal-track-drop.png)

Les contenus de clips de ces images sont synthétiques; la fenêtre et les zones existantes suivent la capture fournie. La [spécification](implementation-spec.md) distingue faits observés, comportements proposés et contrôles encore requis. Le rendu déterministe peut être recréé avec `node design/native-desktop-mockups/studio-mixed-tracks-dnd-2026-10-26/render-proposal.mjs`.
