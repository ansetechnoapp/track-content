---
name: tc-match-cut-transition
description: "Enchaîne deux plans partageant une même direction de mouvement ou un même vecteur d'action pour une transition invisible. Utiliser quand : Changement de lieu, ellipse temporelle, passage d'une idée à sa concrétisation, dynamisation d'enchaînement."
metadata:
source: track-content-desktop
section: video_montage
skill_id: match_cut_transition
entry_command: "editing-studio timeline"
---

# Raccord dans le mouvement (Match Cut)

## Intention

Projeter le spectateur dans la suite du récit avec une continuité cinétique parfaite sans artifice lourd.

## Quand l'utiliser

Changement de lieu, ellipse temporelle, passage d'une idée à sa concrétisation, dynamisation d'enchaînement.

## Quand ne pas l'utiliser

Ne pas utiliser pour appliquer une transition shader WebGL 2 ou une LUT (utiliser webgl2_transitions_luts_grade).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio timeline
track-content-desktop --compact editing-studio skills show video_montage match_cut_transition
```

## Consigne agent

Applique le skill de montage 'Raccord dans le mouvement (Match Cut)' entre les deux plans adjacents. Observe leurs directions et vitesses de mouvement, puis propose un raccord compatible avec les médias présents. N'ajoute pas de whip-pan ni de modification audio sans nécessité ou demande explicite.

## Procédure détaillée

# Skill Montage Vidéo : Raccord dans le mouvement (Match Cut)

## Intention artistique
Le match cut exploite la mémoire visuelle immédiate du spectateur. En reliant deux plans dissemblables par une trajectoire, une vitesse ou une silhouette identique, la coupe devient fluide, organique et surprenante sans nécessiter d'effets visuels superflus.

## Méthode d'alignement et de coupe
1. **Identification du vecteur de mouvement :** Repérer la direction principale (gauche -> droite, haut -> bas, zoom avant, rotation) du plan entrant et du plan sortant.
2. **Point de raccord cinétique :** Couper le plan A au moment où la vitesse du mouvement est maximale (souvent au milieu d'un geste ou d'un travelling rapide).
3. **Reprise sur le plan B :** Faire débuter le plan B exactement au même point relatif de vitesse et dans la même direction.
4. **Conservation de l'échelle perçue :** Veiller à ce que la taille relative des deux sujets ou masses en mouvement soit compatible pour tromper agréablement l'œil.

## Règles de mise en œuvre pour l'agent
- Aligner les mouvements observés avec un raccord réalisable par les outils présents. Ne pas inventer de flou directionnel, de transition ou de média.
- Préserver les clips audio; ne faire un J-cut ou L-cut que si le montage le demande et si la composition permet de l'éditer.
- Produire un raccord principal. Ajouter une variante seulement sur demande ou pour une comparaison utile.
