# Skill Audio : Nettoyage des silences & Pauses de diction

## Intention artistique & fonctionnelle
Ce skill permet d'automatiser la détection des silences, hésitations et respirations prolongées dans les pistes audio de voix afin d'optimiser le rythme global d'une vidéo courte ou d'un explicatif. Il préserve le naturel de l'élocution tout en éliminant les temps morts qui favorisent le décrochage du spectateur.

## Paramètres de détection recommandés
1. **Seuil de bruit (Noise Threshold)** :
   - Voix studio propre : **-42 dB à -48 dB**.
   - Enregistrement ambiant ou micro-cravate : **-36 dB à -40 dB**.
2. **Durée minimale de silence qualifié** :
   - Tout silence supérieur à **450 ms** est considéré comme une pause réductible.
3. **Durée cible après resserrement** :
   - Vidéo courte (Shorts / Reels / TikTok) : **180 ms à 240 ms**.
   - Vidéo explicative YouTube : **260 ms à 350 ms**.
   - Récit dramatique ou documentaire : **400 ms à 550 ms**.
4. **Micro-fondus d'entrée/sortie (Crossfade padding)** :
   - Appliquer impérativement un fondu enchaîné de **8 ms à 15 ms** à chaque coupe pour éviter tout clic numérique audible.

## Directives pour l'agent
- Respecter les repères script : veiller à ce que les coupes ne désynchronisent pas les passages texte ou sous-titres associés.
- Ne pas couper les consonnes douces finales (comme les « s », « ch », « f ») qui peuvent descendre sous le seuil de détection.
