# En-tête Montage vidéo — repli deux rangées — 12 novembre 2026

## Maquette pré-code

La capture de départ est le build diagnostique courant à 1280 × 720, sur la fixture synthétique `missing-media`. Le crop `mockup-1280x720-header.png` montre la barre de titre, la navigation du Studio et le début des panneaux. Il compose la première rangée depuis la capture 1280 px, puis remet **Montage multi-assets**, **Enregistrer**, **Enregistré**, le contrôle existant **Afficher ou masquer les vues du Studio** et **Exporter la timeline** sur une seconde rangée. Les libellés et icônes d’action sont repris de la même build en large afin de ne pas dessiner un nouveau contrôle.

Sous 1440 points de largeur locale, la navigation et les commandes de composition sont réparties explicitement sur deux rangées : le titre du projet reste avec les vues; nom du montage et commandes restent ensemble en dessous. À partir de ce seuil, la disposition fluide du code courant est utilisée et peut encore se renvoyer sur une seconde rangée si les libellés ne tiennent pas. Le titre long utilisé dans la capture est tronqué par ellipsis et les commandes restent accessibles. Le code ne change ni les actions, ni les états, ni les raccourcis.

## Diagnostic et critères de revue

- Capture de référence : `../post-build-shift-scroll-capcut-viewport/editing-studio-montage-video.png`, 1280 × 720; build diagnostique SHA-256 `ECAE080E11CD907206AA7E23AF2221A3B67525DA8B9FEA4AFF4E7EE67E02C7EB`.
- La capture baseline montre un chevauchement entre l’état **Enregistré** et l’icône de visibilité des vues du Studio. Avant correction, le code gardait la navigation, l’état et l’export dans le bandeau fusionné dès 1060 points.
- Captures post-build observées : deux rangées à 1280, 1439 et 1440 points; une rangée à 1463, 1464, 1600 et 1920 points. À 1439 points, le titre de projet synthétique long est tronqué avec ellipsis et toutes les commandes restent visibles.
- La source choisit la branche fluide selon `ui.available_width() >= 1440.0`; le manifeste ne consigne ni cette largeur locale ni `pixels_per_point`. Les captures bracketent donc le changement observé entre les viewports demandés 1440 et 1463 points, sans établir sa largeur exacte.
- Les captures restent des rendus diagnostiques synthétiques et ne valident ni les interactions ni WebView2. Elles ne qualifient pas non plus les tailles DPI natives ou le paquet Release.
- `render-mockup.mjs` reconstruit le crop depuis les captures post-build de référence.
