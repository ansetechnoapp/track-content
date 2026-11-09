# Skill Audio : Synchronisation d'effets sonores (SFX)

## Intention artistique & fonctionnelle
Ce skill traite du placement intentionnel d'effets sonores courts (bruitages d'interface, whooshes cinématiques, impacts subtils, textures analogiques) pour souligner la dynamique visuelle de l'image. Le son doit soutenir le regard sans saturer l'espace acoustique réservé à la voix.

## Typologie des effets sonores
1. **Whoosh / Swoosh** :
   - Usage : Accompagne les entrées/sorties rapides d'éléments textuels, transitions latérales, zooms punch-in.
   - Calage : Le pic sonore du whoosh doit arriver exactement 2 images (33 ms à 60 i/s) *avant* l'arrêt complet de l'animation graphique.
2. **Impact / Thud doux** :
   - Usage : Arrivée d'un chiffre clé, pose d'une carte encadrée, fin d'un compte à rebours.
   - Calage : Exactement sur la première frame d'impact visuel (`scale: 1.0` ou rebond).
3. **Clics / Taps UI** :
   - Usage : Défilement d'éléments de liste, sélection d'options, surlignage de mots.
   - Calage : Aligné sur l'horodatage (`word_cues`) de chaque mot ciblé.

## Niveaux et mixage recommandés
- Niveau de crête maximal : **-16 dB à -20 dB FS**.
- Ne jamais laisser un SFX masquer la consonne d'attaque d'une voix off simultanée.
- Ajuster les égalisations pour retirer les infra-basses inutiles (< 80 Hz) sur les bruitages graphiques.
