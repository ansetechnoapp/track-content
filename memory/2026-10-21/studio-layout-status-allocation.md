# Studio de montage — saut du conteneur lors des actualisations

**Contexte :** le 21 octobre 2026, l’utilisateur signale la persistance du mouvement après un premier correctif annoncé comme appliqué. Sa deuxième vidéo est `20261020-2242-50.9276290.mp4`.

**Symptôme observé :** onglets et commentaires descendent ensemble de 14 pixels pendant l’apparition du statut d’actualisation, puis remontent. Le changement de hauteur disponible redimensionne aussi l’image de l’aperçu.

**Cause confirmée :** le premier correctif demandait une taille à `egui::Ui::allocate_ui_with_layout` en supposant qu’elle serait conservée à vide. Le code egui 0.33.3 précise que seul le `min_rect` effectivement occupé est alloué. Un test exécutant le composant réel reproduit la variation avant correction. La compilation et une maquette fixe n’avaient pas vérifié cet invariant.

**Résolution :** `review_status_ui`, dans `native/track-content-desktop/src/app/editing_studio_ui.rs`, alloue explicitement le rectangle parent avant de dessiner le statut dans un enfant limité à celui-ci. L’erreur et l’actualisation restent sur une ligne; le bouton de reprise et l’infobulle sont conservés.

**Prévention :** pour un incident de mouvement de mise en page, mesurer le contenu suivant à travers les états et observer le binaire reconstruit. Une taille disponible demandée à un conteneur n’est pas nécessairement une réservation. Ne pas présenter la compilation seule comme validation visuelle.

**Validation :** test d’abord rouge puis vert sur 120 états à quatre largeurs; build réel, rustfmt et diff check réussis. Binaire reconstruit lancé, empreinte `c4fcaca6dd5d931bd6b0cf3e0e8b73e5594534f3bd1c50077a849a848f5b12e3`. Seize captures de Frame sélectionnée, dont statut visible et masqué, conservent la géométrie; dix captures supplémentaires couvrent les autres vues et le retour. Logiciel laissé ouvert sur Frame sélectionnée.

**Preuves et limites :** voir la [fiche canonique de suivi](../../design/native-desktop-mockups/studio-stable-status-slot-2026-10-20/README.md). Les captures live qualifient les conteneurs natifs. L’erreur longue est couverte par le test de géométrie; aucun échec métier live n’a été provoqué.
