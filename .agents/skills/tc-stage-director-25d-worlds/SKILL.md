---
name: tc-stage-director-25d-worlds
description: "Orchestre une scène 2.5D native avec monde 3D/parallaxe, caméra animée, personnage riggé, lumières et plans composés. Utiliser quand : Lorsque la scène nécessite de la profondeur 2.5D, un décor World, un mouvement de caméra, un personnage riggé ou un éclairage dynamique."
metadata:
source: track-content-desktop
section: text_motion
skill_id: stage_director_25d_worlds
entry_command: "editing-studio stage compose-shot"
---

# Mise en scène 2.5D & Worlds

## Intention

Construire des plans 2.5D immersifs et réutilisables sans moteur 3D externe en pilotant le Stage Director natif.

## Quand l'utiliser

Lorsque la scène nécessite de la profondeur 2.5D, un décor World, un mouvement de caméra, un personnage riggé ou un éclairage dynamique.

## Quand ne pas l'utiliser

Ne pas utiliser pour un simple titre typographique 2D (utiliser kinetic_word_2d ou framed_card) ni pour un montage cut/B-roll classique (utiliser broll_insert).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio stage compose-shot
track-content-desktop --compact editing-studio skills show text_motion stage_director_25d_worlds
```

## Consigne agent

Appliquer la mise en scène 2.5D native : sélectionner un World, cadrer la caméra, ajuster le rig personnage et composer le plan avec éclairage cohérent.

## Procédure détaillée

# Mise en scène 2.5D & Worlds (`stage_director_25d_worlds`)

## Objectif & périmètre

Ce skill pilote le moteur de mise en scène 2.5D natif de Track Content (`Stage Director` + `Worlds`). Il permet de combiner un décor 2.5D parallaxe, une caméra animée, un personnage riggé, des lumières et des actions temporelles directement dans la composition, sans recourir à un moteur 3D externe.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio stage world-list
track-content-desktop --compact editing-studio stage world-apply --project <id> --composition <id> --world <world_id>
track-content-desktop --compact editing-studio stage camera-set --project <id> --composition <id> --shot <shot_json>
track-content-desktop --compact editing-studio stage rig-set --project <id> --composition <id> --rig <rig_json>
track-content-desktop --compact editing-studio stage rig-auto-fit --project <id> --composition <id>
track-content-desktop --compact editing-studio stage action-upsert --project <id> --composition <id> --action <action_json>
track-content-desktop --compact editing-studio stage compose-shot --project <id> --composition <id>
track-content-desktop --compact editing-studio stage light-upsert --project <id> --composition <id> --light <light_json>
```

## Procédure étape par étape

1. **Lister et appliquer le décor** : exécuter `editing-studio stage world-list` pour choisir un World adapté au ton de la séquence, puis l'appliquer avec `stage world-apply`.
2. **Installer et ajuster le rig** : configurer le personnage ou sujet riggé via `stage rig-set`, puis lancer `stage rig-auto-fit` pour caler ses proportions dans le cadre.
3. **Régler la caméra et l'éclairage** : définir le cadrage initial et le mouvement de caméra avec `stage camera-set`, puis poser les sources lumineuses via `stage light-upsert`.
4. **Chorégraphier les actions** : ajouter les poses et déplacements clés avec `stage action-upsert`.
5. **Composer le plan final** : exécuter `stage compose-shot` pour assembler le plan 2.5D sur la timeline, puis contrôler le rendu visuel via `editing-studio preview capture`.

## Pièges à éviter & critères de vérification

- **Ne pas empiler trop de lumières** : 2 à 3 sources (key, fill, rim) suffisent pour garder une lecture claire et un rendu rapide.
- **Respecter les zones de sécurité** : vérifier que le sujet riggé ne chevauche pas la zone basse des sous-titres.
- **Critère de validation** : la composition contient un World actif, un cadrage caméra valide et aucune alerte de dépassement de cadre.
