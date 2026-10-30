# Spécification — déplacement du bouton plein écran

## Écran et état

- Page : Studio de montage, vue **Timeline**, montage actif.
- Référence : `reference-user.png`, fixture synthétique; fenêtre visible de 1573 × 844 pixels physiques. Facteur DPI, viewport egui et empreinte du build inconnus.
- Source du comportement : `native/track-content-desktop/src/app/editing_studio_composition_ui.rs::transport_controls`.

## Composition

- Conserver la rangée de lecture en bas de l’aperçu.
- L’ordre de gauche à droite devient : Lire, Arrêter, curseur, timecode, **Passer en plein écran**, **Panneaux du montage**.
- Le plein écran est aligné verticalement sur le bouton du menu des panneaux et espacé selon la valeur de la rangée (`6` points en large, `4` points en compact).
- En mode compact, conserver les tailles déjà définies pour les deux commandes et le timecode courant. Réserver leur largeur avant de calculer celle du curseur.

## Fonction et états à préserver

- Action : envoyer `ViewportCommand::Fullscreen` avec la valeur inversée.
- Icône : `PreviewExpand` en fenêtre normale, `PreviewCollapse` en plein écran.
- Nom accessible et infobulle : **Passer en plein écran** / **Quitter le plein écran** selon l’état.
- Le bouton **Panneaux du montage** conserve le menu et son comportement existants.
- Hors vue Timeline ou sans montage actif, conserver l’emplacement existant du bouton plein écran.

## Évaluation et critères

Le déplacement regroupe les deux commandes qui agissent sur l’espace d’aperçu, au prix de leur séparation du timecode. Vérifier que le timecode reste lisible, que le plein écran précède visuellement le menu, que les cibles ne se chevauchent pas et que l’état compact ne repousse aucune commande hors panneau. La maquette ne prouve ni le focus clavier ni l’activation réelle en fenêtre.
