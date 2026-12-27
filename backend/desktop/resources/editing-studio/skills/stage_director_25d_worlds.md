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
