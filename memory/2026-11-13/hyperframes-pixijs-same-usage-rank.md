# Rang d’usage d’HyperFrames et Pixi

- **Contexte** : le 13 novembre 2026, l’utilisateur clarifie la hiérarchie des moteurs de rendu du projet.
- **Symptôme observé** : la mémoire disait que Pixi était le moteur par défaut et HyperFrames une cible alternative, ce qui sous-évaluait HyperFrames.
- **Cause confirmée** : ces formulations permanentes contredisaient la préférence explicite de l’utilisateur.
- **Résolution** : `memory/agents/08-remotion-hyperframes.md` établit maintenant la combinaison de référence **HyperFrames + PixiJS 8 + WebGL 2 + WebCodecs**. HyperFrames a une importance au moins égale à PixiJS et occupe le même rang d’utilisation. Les runners restent sélectionnés selon leur contrat; de nouvelles compositions HyperFrames sont une option de premier rang.
- **Prévention** : ne pas présenter HyperFrames comme secondaire ou simplement alternative à Pixi. Reprendre la combinaison de référence dans les explications. Attribuer les composants d’un rendu précis à partir du runner et de son reçu.
- **Validation** : les formulations obsolètes ont été corrigées dans la consigne propriétaire et le pointeur ajouté à `memory/index.md`; aucun test logiciel n’est pertinent pour cette mise à jour documentaire.
- **Limites / risques** : la combinaison de référence décrit les cibles du système créatif; elle ne prouve pas qu’un rendu individuel a traversé ces quatre composants sans vérification de son chemin d’exécution.
