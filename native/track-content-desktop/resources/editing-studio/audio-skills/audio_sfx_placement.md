# Skill Audio : Synchronisation d'effets sonores (SFX)

## Intention artistique & fonctionnelle
Ce skill traite du placement intentionnel d'effets sonores courts (bruitages d'interface, whooshes cinématiques, impacts subtils, textures analogiques) pour souligner la dynamique visuelle de l'image. Le son doit soutenir le regard sans saturer l'espace acoustique réservé à la voix.

## Typologie des effets sonores
1. **Whoosh / Swoosh** :
   - Usage : Accompagne les entrées/sorties rapides d'éléments textuels, transitions latérales, zooms punch-in.
   - Calage : Synchroniser le pic sonore avec le geste visuel observé et la cadence de la composition.
2. **Impact / Thud doux** :
   - Usage : Arrivée d'un chiffre clé, pose d'une carte encadrée, fin d'un compte à rebours.
   - Calage : Placer l'impact sur le repère visuel observé.
3. **Clics / Taps UI** :
   - Usage : Défilement d'éléments de liste, sélection d'options, surlignage de mots.
   - Calage : Utiliser un repère mot uniquement s'il est présent et fiable; sinon caler l'effet sur l'événement visuel ou le beat vérifié.

## Niveaux et mixage recommandés
- Régler le niveau à l'écoute selon la voix, la musique et le bruitage; ne pas appliquer un niveau fixe à tous les effets.
- Ne jamais laisser un SFX masquer la consonne d'attaque d'une voix off simultanée.
- Ne modifier l'égalisation que si l'outil est disponible et si l'écoute révèle un besoin.

## Pack SFX CC0 local natif (prioritaire)

Avant tout téléchargement externe, utiliser le **Pack SFX CC0 local natif** intégré au Studio :

```text
track-content-desktop --compact editing-studio catalog search --query <whoosh|hit|riser|ui>
track-content-desktop --compact editing-studio sfx preview --id <sfx_id>
```
