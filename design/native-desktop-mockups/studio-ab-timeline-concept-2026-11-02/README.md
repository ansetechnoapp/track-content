# Assembler A/B dans Timeline — proposition visuelle

**Date : 2 novembre 2026**  
**Périmètre : Studio de montage natif, vue Timeline seulement**  
**Statut : concept de discussion, non implémenté et non validé sur une capture live actuelle**

**Décision de placement :** le 2 novembre, l'utilisateur a retenu **Montage vidéo** comme destination. Cette exploration Timeline est conservée pour l'historique et remplacée par [la proposition Montage vidéo](../studio-ab-montage-video-concept-2026-11-02/README.md).

## Direction proposée

1. Depuis Timeline, activer **Assembler A/B**.
2. Cliquer deux clips vidéo déjà présents dans la composition : le premier devient **A**, le second **B**.
3. Confirmer avec **Créer le montage A/B**.
4. Insérer le résultat sous forme de clips A/B alternés sur un nouveau calque au curseur, en gardant les clips d'origine.
5. Lire le résultat dans l'aperçu déjà associé à la Timeline. Le moniteur montre le clip sous la tête de lecture, donc une seule vidéo à la fois.
6. Après le rendu final, retrouver la vidéo dans **Bibliothèque → Rendus**, puis l'ouvrir dans **Lecteur vidéo**.

Cette proposition n'ajoute pas de page, de formulaire **Sources**, de passage par CapCut ni de moniteur côte à côte. La sélection s'effectue directement sur la Timeline. Les durées de 3 secondes visibles dans la maquette servent seulement d'exemple; la règle de découpage reste à valider.

## Maquettes

- [État de sélection A et B](mockup/timeline-selection.png)
- [État du résultat dans la Timeline et l'aperçu](mockup/timeline-result.png)
- Script déterministe : [render-mockup.mjs](render-mockup.mjs)

Les noms Rush A.mp4, Produit B.mp4, Titre de séquence et Ambiance.wav ainsi que les images A/B dans le moniteur sont des données fictives, ajoutées uniquement pour expliquer l'interaction. Le mot IMAGE FICTIVE dans l'aperçu appartient à la maquette, pas à la vidéo exportée.

## Base observée et limites

La capture native de référence du 30 octobre est issue du build diagnostique et de la fixture synthétique documentés dans [Deux éditeurs synchronisés](../studio-dual-editors-2026-10-30/README.md). Elle sert de base visuelle datée, pas de preuve du rendu actuel. Le 1er novembre, agent-control status a répondu running: false; aucune capture live actuelle de Timeline n'a donc pu être comparée à la proposition. La maquette est volontairement une **direction conceptuelle**, pas une maquette approuvée pour implémentation.

Le code actuel expose une sélection simple avec selected_clip_id dans CompositionEditorState, une barre d'outils dans editing_studio_rush_ui.rs::toolbar, une Timeline dans editing_studio_composition_ui.rs::draw_timeline_panel et un aperçu lié au curseur dans editing_studio_composition_ui.rs::preview_panel. Il n'existe pas encore de mode de sélection A/B ni de création du montage; ces contrôles et états sont proposés.

## Spécification courte

| État | Contrôle / information | Comportement proposé |
|---|---|---|
| Repos | **Assembler A/B** dans la barre d'outils de Timeline | Active la sélection guidée des deux clips |
| Sélection | Emplacements **A** et **B** dans le bandeau de Timeline | Premier clip vidéo cliqué = A; deuxième = B |
| Sélection incomplète | Message **Choisis deux clips vidéo**; création désactivée | Aucun changement à la composition |
| Prêt | **Créer le montage A/B** | Produit des clips alternés sur un nouveau calque, à la position du curseur |
| Résultat | Calque **Résultat A/B** | Clips ordinaires et éditables; sources conservées |
| Lecture | Aperçu du montage existant | Montre le segment au curseur en plein écran; lecture enchaîne A puis B |
| Export relu | Bibliothèque → Rendus → Lecteur vidéo | Réutilise le parcours existant de revue du rendu final |

L'ordre d'alternance, les bornes source et la durée des segments doivent être confirmés avant l'implémentation. La maquette n'affirme pas que les clips d'une composition réelle auront ces noms, ces durées ou ce contenu.

## Critères de revue

- Les deux clips se choisissent depuis la Timeline sans ouvrir un écran de sources.
- A et B sont identifiables sans raccourci clavier ni sélection multiple implicite.
- Le résultat est visible dans la composition en cours et dans son aperçu existant.
- Les clips sources restent disponibles et le résultat peut être édité ou annulé par les mécanismes habituels.
- Aucun deuxième lecteur ou écran partagé n'est nécessaire pour comprendre le résultat.
