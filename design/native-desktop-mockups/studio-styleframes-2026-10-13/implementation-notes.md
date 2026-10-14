# Notes d’implémentation — Frames de conception

Ces maquettes sont des repères d’interface synthétiques, pas des captures du Studio ni des images de production. La planche, les textes, les annotations et les rendus dessinés sont des exemples. Elles servent à vérifier la hiérarchie, la place des descriptions, l’état des retours et le comportement compact avant de toucher au code UI.

## Modèle d’interaction

- La planche inférieure remplace la timeline par onglet; elle conserve la timeline de lecture et ne prétend pas être un montage éditable. Les cartes suivent l’ordre des scènes, gardent une sélection visible et indiquent la révision ainsi que son état.
- L’onglet central `Frame sélectionnée` présente l’image exacte de la révision choisie, sa description complète et ses contrôles d’ajustement. Un clic sur une carte ouvre cette image sans déplacer ni remplacer la carte sélectionnée par une arrivée asynchrone.
- Le panneau de droite est lié au couple scène/révision d’image, pas aux numéros de frames vidéo. Une annotation peut être un commentaire, un point ou une zone. `Corriger` est le type préselectionné; `Publier` expédie le retour. Le brouillon est sauvegardé séparément.
- Une image corrigée crée une nouvelle révision. La vue comparaison affiche l’ancienne et la proposition côte à côte; l’utilisateur accepte la correction, l’agent ne peut pas valider la planche.
- La barre d’action globale autorise l’animation seulement quand toutes les scènes ont une image courante vérifiée et qu’aucun retour correctif n’est à traiter. Son autorisation référence la révision exacte de la planche.

## États préparés

`styleframes-board-1920x1080.png` montre une planche remplie avec plusieurs images ordonnées par scène, la description de l’image sélectionnée et des états mixtes. `styleframes-annotation-1600x1000.png` montre l’ancre de zone/point, les choix Corriger/Refaire/Remarque et la publication. `styleframes-correction-1600x1000.png` montre une proposition agent comparée à la version précédente, en attente de décision humaine. `styleframes-compact-980x680.png` vérifie que l’aperçu et les commentaires restent simultanément visibles et que la planche conserve ses cartes.

## Décisions de disposition

- À largeur compacte, la bibliothèque disparaît derrière son tiroir existant; l’image et les retours gardent la priorité. La planche se réduit à une rangée de cartes défilante au lieu de réduire l’image à une vignette illisible.
- L’explication reste sous l’image et commence par intention, choix et mouvement/raccord. La carte n’en répète qu’une justification courte.
- Les états « En attente de prise en charge », « En cours » et « À vérifier » ne sont affichés qu’à partir d’événements persistés correspondants; l’absence de worker laisse la correction en attente.
- Les commentaires visent une révision immuable. Le zoom transforme le point d’écran vers des coordonnées normalisées de l’image source afin de garder l’ancre correcte.

## Revue de l’implémentation

Après intégration, comparer une capture du build natif courant à ces PNG sur le même état et la même résolution. Vérifier notamment le débordement de description, le défilement des cartes à 980 px, l’alignement des annotations après zoom, et l’absence de remplacement de sélection sur arrivée de version. Une capture du framebuffer ne prouve ni la lecture vidéo ni l’audio du lecteur WebView2.
