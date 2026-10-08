# Gestionnaire de favoris — état d’erreur de chargement

**Écran :** Sites et médias → Gérer les favoris.  
**État :** échec de chargement ou d’initialisation de la persistance.  
**Fenêtre de conception :** 1280 × 760 px.  
**Statut :** proposition de correction, à comparer à la capture native après implémentation.

![Maquette de l’état d’erreur du gestionnaire de favoris](load-error-state.svg)

## Comportement et libellés

- Le gestionnaire reste accessible pour rouvrir la tentative de chargement; l’ajout par étoile est désactivé tant que les données ne sont pas chargées.
- Le gestionnaire présente « Favoris indisponibles », puis « Les favoris ne sont pas chargés depuis la base Desktop. » et précise que les modifications sont suspendues pour préserver les données enregistrées.
- « Réessayer le chargement » relance une lecture réelle de la base. Les actions de création, renommage, réorganisation et suppression ne sont pas affichées dans cet état.
- Si la page Web était déjà ouverte, elle reste visible et navigable; l’erreur de stockage des favoris ne bloque pas la navigation.

## Correspondance avec le code

Le propriétaire UI et d’état est `native/track-content-desktop/src/sites/favorites.rs`; l’appelant de persistance et les messages de base sont dans `native/track-content-desktop/src/sites.rs`. La maquette ne crée aucun comportement métier au-delà du chargement des favoris et de leur édition déjà implémentés.
