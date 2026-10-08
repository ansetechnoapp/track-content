# Gestionnaire de favoris — libellés de réorganisation

**Écran :** Sites et médias → Gérer les favoris.  
**État :** gestionnaire ouvert, Meta AI sélectionné.  
**Fenêtre de conception :** 1280 × 760 px.  
**Statut :** maquette préalable à la correction, maintenant appliquée et vérifiée dans la capture native après correction.

![Gestionnaire avec des commandes de réorganisation textuelles](manager-order-controls.svg)

## Correspondance exacte

Les contrôles de sélection et les actions métier restent identiques. Seuls les deux glyphes de réorganisation deviennent les libellés **Monter** et **Descendre**, afin que leur fonction reste lisible avec les polices présentes sur Windows. Les infobulles existantes sont conservées. Le rang haut/bas continue à désactiver la commande qui ne peut pas s’appliquer.

Le propriétaire est `native/track-content-desktop/src/sites/favorites.rs`. La capture avant correction est [favorites-manager.png](../../../work/sites-favorites-audit-2026-10-08/favorites-manager.png); la capture native après correction est [favorites-manager-corrected.png](../../../work/sites-favorites-audit-2026-10-08/favorites-manager-corrected.png). Les libellés **Monter** et **Descendre** sont lisibles dans cette dernière.
