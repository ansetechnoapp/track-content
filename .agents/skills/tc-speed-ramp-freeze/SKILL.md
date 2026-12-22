---
name: tc-speed-ramp-freeze
description: "Module la vitesse de lecture (accélération fluide puis ralenti ou arrêt figé) pour dramatiser un instant clé. Utiliser quand : Geste technique, mouvement dynamique, révélation de détail, transition d'impact narratif."
metadata:
source: track-content-desktop
section: video_montage
skill_id: speed_ramp_freeze
entry_command: "editing-studio timeline"
---

# Speed Ramp & Arrêt sur image (Freeze)

## Intention

Attirer l'attention sur un détail microscopique, un mouvement rapide ou suspendre le suspense avant résolution.

## Quand l'utiliser

Geste technique, mouvement dynamique, révélation de détail, transition d'impact narratif.

## Quand ne pas l'utiliser

Ne pas utiliser pour une simple coupe de silence (utiliser jump_cut_silence).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio timeline
track-content-desktop --compact editing-studio skills show video_montage speed_ramp_freeze
```

## Consigne agent

Applique le skill de montage 'Speed Ramp & Arrêt sur image' sur ce passage. Choisis une courbe et une durée à partir du geste observé et du rythme de la scène, puis vérifie que le mouvement reste lisible et que l'audio reste cohérent. Une variante n'est utile que si elle est demandée.

## Procédure détaillée

# Skill Montage Vidéo : Speed Ramp & Arrêt sur image (Freeze)

## Intention artistique
Le remappage temporel (speed ramp) et l'arrêt sur image (freeze frame) sculptent le temps perçu. Ils permettent d'accélérer les phases de transition banales pour s'attarder avec intensité sur l'instant décisif, apportant une dynamique cinématographique forte.

## Méthode de remappage et de calage
1. **Courbe de vitesse :** Construire une variation à partir du mouvement observé et des contrôles réellement disponibles; éviter les sauts brusques qui nuisent à la compréhension.
2. **Durée du freeze :** Choisir une durée lisible en fonction du récit; éviter un arrêt qui ressemble à un défaut de lecture.
3. **Traitement de l'arrêt figé :** Pendant l'arrêt, appliquer éventuellement un micro-zoom lent continu (1% à 2%) ou un léger effet de mise en valeur pour maintenir le vivant.
4. **Synchronisation sonore :** Associer la rampe à un effet sonore de montée en fréquence (riser ou whoosh) et l'arrêt à un impact feutré ou un silence total.

## Règles de mise en œuvre pour l'agent
- **Maintien de la cadence :** Respecter la cadence déclarée par la composition lors du rendu.
- Produire un traitement principal et ne préparer une variante que si elle est demandée ou utile à une comparaison.
