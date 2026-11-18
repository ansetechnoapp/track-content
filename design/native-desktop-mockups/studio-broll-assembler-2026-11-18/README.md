# Habillage B-Roll Express — proposition

## Contexte

La référence est une capture de diagnostic synthétique du Studio de montage, produite par le build local avec `gui-diagnostics` et la fixture `missing-media` : `work/agent-capture-studio-broll-baseline-20261118/editing-studio-montage-video.png`. Elle ne provient pas d’une session utilisateur et ne valide pas les interactions live.

## Proposition avant code

La modale garde le contexte Studio visible sous un voile limité à la fenêtre de montage. Elle met en avant les sources vidéo sélectionnées, les trois stratégies de pacing, la piste de destination et un ruban d’implantation recalculé. La validation annonce explicitement le nombre de clips et l’action Ctrl+Z. Les couleurs et les rayons reprennent les panneaux natifs existants; le visuel reste une maquette, pas une capture de l’implémentation.

![Maquette déterministe de la modale B-Roll](studio-broll-assembler-proposal.png)

La source SVG éditable est `studio-broll-assembler-proposal.svg`. Dimensions de la maquette : 1280 × 820 px.

## État

- Baseline synthétique observée avant code.
- Proposition visuelle réalisée avant code.
- Implémentation native et retrait de l’ancien outil web terminés.
- Audit correctif terminé : sources inutilisables marquées en rouge, avertissement non dupliqué, bas de modal entièrement visible.

![Capture diagnostique post-audit de la modale Habillage B-roll](studio-broll-assembly-post-audit.png)

La capture utilise la fixture `broll-assembly`, des lignes vidéo synthétiques en mémoire (dont un avertissement de rejet synthétique) et un profil temporaire; elle ne lit aucun média utilisateur et ne démontre pas les clics ni l’insertion réelle. Le manifeste porte `visualInspectionComplete: true`, `fixtureRevisionUnchanged: true` et `actionParityTested: false` : [manifeste post-audit](studio-broll-assembly-post-audit-manifest.json). Empreinte SHA-256 du PNG : `94fc52c3ef0dd96877ad3cc6f98d46a57ea802ac7a4c342513d99510d0b0a14b`.

Le code, les validations, les corrections et les limites figurent dans le [rapport d’audit correctif](audit-correctif-2026-11-18.md). La détection de BPM et l’export optionnel vers CapCut ne sont pas réalisés; le premier point est ambigu entre le schéma de flux et la spécification détaillée.
