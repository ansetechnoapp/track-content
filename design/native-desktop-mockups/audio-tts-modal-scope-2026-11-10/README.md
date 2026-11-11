# Périmètre de la fenêtre TTS — 10 novembre 2026

Cette maquette traite le défaut visible dans la capture jointe : la fenêtre TTS et son voile sont centrés sur toute la fenêtre Desktop, alors qu’ils appartiennent à la zone centrale du Studio Audio.

## Décision de conception

- La zone propriétaire est le rectangle CentralPanel transmis par le Studio. Il commence sous le menu et les onglets globaux, et s’arrête avant le panneau latéral droit.
- Le voile couvre uniquement ce rectangle. Le menu, les onglets et le panneau latéral restent visibles et utilisables.
- La fenêtre TTS reste centrée dans cette zone propriétaire, avec une largeur et une hauteur contraintes à l’espace disponible.
- Les contrôles et le flux TTS ne changent pas.

La capture de la fenêtre TTS provient de `source-live.png`. Le cadre Desktop a été reconstruit à partir de la capture pour isoler le changement de périmètre; la position de la fenêtre correspond au centre de la zone Studio de 927 × 750 px visible dans la capture 1280 × 820.

## Fichiers

- `source-live.png` — capture fournie avec le signalement.
- `shell.svg` — cadre synthétique du menu global, des onglets, du Studio et du panneau latéral.
- `render.ps1` — régénère la maquette avec ImageMagick.
- `scope-corrected.png` — aperçu à examiner avant la modification de l’interface.

## Vérification visuelle

La fenêtre est recentrée dans le Studio. Le voile s’arrête aux bords de sa zone centrale; l’en-tête global et le panneau latéral droit gardent leur luminosité d’origine.
