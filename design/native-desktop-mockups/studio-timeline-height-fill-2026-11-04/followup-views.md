# Extension aux autres vues de timeline

**Date : 4 novembre 2026.** Les captures utilisateur montrent le même espace inutilisé sous les pistes de **Texte & audio** et de la vue **Timeline** dédiée.

## Constat et corrections

- **Montage vidéo** et **Timeline** partagent `draw_timeline_panel`. Le plafond de hauteur en mode développé a été retiré : toutes les pistes existantes se partagent maintenant la zone verticale, avec un minimum de `22` points et un défilement vertical si la composition est dense.
- **Texte & audio** a un rendu distinct, `timeline_panel`. Ses sept rangées s’adaptent à l’espace sous la règle et réservent la place de la barre de défilement horizontale quand le contenu déborde. Le minimum passe à `13` points, ce qui permet aux sept rangées de rester visibles dans le viewport audité à 980 × 680; leur retrait vertical passe à `1` point sous `18` points de hauteur.

Les positions et durées des clips, l’échelle temporelle, la règle et l’ordre des pistes restent inchangés. L’affichage n’ajoute aucune donnée de composition.

## Maquettes avant code

Les captures source — [Texte & audio](user-reference/text-audio-timeline.png) et [Timeline dédiée](user-reference/dedicated-timeline.png) — montrent les rangées à hauteur fixe et le vide dessous. Les propositions déterministes conservent le chrome et le contenu d’origine : [Texte & audio](mockup/text-audio-timeline-fill-proposal.png), [Timeline dédiée](mockup/dedicated-timeline-fill-proposal.png). Le générateur est dans [render-secondary-timelines.mjs](mockup/render-secondary-timelines.mjs).

## Captures du binaire final

Ces captures `gui-diagnostics` viennent du même binaire et utilisent une composition synthétique :

- **Montage vidéo** — [large, 1920 × 1028](postbuild-audit-final-montage-video-wide/editing-studio-montage-video.png) · [compact, 980 × 780](postbuild-audit-final-montage-video-compact/editing-studio-montage-video.png)
- **Timeline** — [large, 1920 × 1028](postbuild-audit-final-timeline-wide/editing-studio-timeline.png) · [compact, 980 × 780](postbuild-audit-final-timeline-compact/editing-studio-timeline.png)
- **Texte & audio** — [large, 1920 × 1028](postbuild-audit-final-text-audio-wide/editing-studio-text-audio.png) · [compact, 980 × 780](postbuild-audit-final-text-audio-compact/editing-studio-text-audio.png)

L’audit à **980 × 680** a également révélé que le minimum initial de `18` points ne laissait apparaître qu’environ cinq des sept rangées de Texte & audio. Le minimum a été corrigé à `13` points : [capture après correction](audit-text-audio-980x680-after-fix/editing-studio-text-audio.png). La [capture Timeline à 980 × 680](audit-timeline-980x680/editing-studio-timeline.png) confirme que ses trois pistes tiennent au-dessus de la barre horizontale.

Le build `gui-diagnostics` isolé a réussi. SHA-256 de l’exécutable : `dbbcbdd5a44b150d7aef92b0adbff97b92eb482f2fd2d01b27ee40dd824fa0fa`. `rustfmt --edition 2024 --check` passe sur les deux fichiers Rust modifiés; `git diff --check` passe sur les changements concernés.

Le fixture Texte & audio dure cinq secondes et ne reproduit pas le défilement horizontal du projet utilisateur d’environ 80 secondes. Les captures vérifient l’occupation verticale; elles ne valident ni les gestes réels, ni le projet live, ni le paquet Release.
