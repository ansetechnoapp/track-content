# Spécification — Sites favoris dans Sites et médias

## Page et état observé

- Page native `Sites et médias`, état fourni : fournisseur **Google Vids** sélectionné, quatre tâches visibles à droite.
- Source visuelle : capture jointe par l’utilisateur le 20 octobre 2026, 1919 × 1018 px. Le PID du build n’est pas intégré à l’image; le processus Desktop actif utilise le binaire debug du dépôt et les libellés de la capture correspondent au code courant.
- Sources de comportement : `native/track-content-desktop/src/sites.rs` et `native/track-content-desktop/src/sites/bookmarks.rs`.

## Composition proposée

- Garder le panneau **Recherche de médias** et le panneau **Tâches** existants.
- Dans la colonne gauche, ajouter une carte **Sites favoris** sous la recherche, avec un bouton **Gérer les favoris** en haut à droite.
- Afficher une ligne par favori : nom, hôte/adresse et bouton **Ouvrir**. Le premier état contient les cinq raccourcis déjà consignés dans `PROVIDERS` :
  - Meta AI — `https://www.meta.ai/`
  - Google Flow — `https://flow.google.com/`
  - Google Vids — `https://docs.google.com/videos/`
  - Pexels — `https://www.pexels.com/videos/`
  - Pixabay — `https://pixabay.com/fr/`
- En largeur réduite, garder la colonne unique et placer la carte entre **Recherche de médias** et **Tâches**.

## Actions et autorité des données

- Les lignes viennent de l’arbre CEF déjà lu et mis en cache par `bookmarks::SyncController`; parcourir les racines et dossiers dans leur ordre, en aplatissant les dossiers. N’afficher dans cette liste que les adresses HTTP/HTTPS valides.
- **Ouvrir** bascule immédiatement vers l’écran Navigateur et place l’adresse dans la navigation CEF existante. Cela ne modifie pas le fournisseur d’agent choisi.
- **Gérer les favoris** bascule vers l’écran Navigateur et ouvre `chrome://bookmarks/` dans CEF. L’ajout, le renommage, le déplacement et la suppression restent les opérations Chromium déjà prises en charge.
- Ne pas créer une deuxième liste SQLite ou egui modifiable. La nouvelle carte est une vue de consultation et un accès au gestionnaire.

## États à représenter

- `synchronized` : liste courante et nombre de sites visibles.
- `reading` : message de lecture pendant l’initialisation, sans liste fictive.
- `stale` : conserver le dernier arbre valide, indiquer que sa lecture est périmée et proposer **Réessayer** si le worker l’autorise.
- `unavailable` sans cache : état vide explicite, bouton de gestion toujours disponible.
- Arbre valide sans URL HTTP/HTTPS : état vide explicite.

## Comparaison visuelle

La capture utilisateur montre le panneau de recherche à gauche, les tâches à droite et une grande zone vide sous le panneau de recherche. La proposition place la nouvelle carte dans cette zone sans déplacer ni masquer les contrôles présents. Le bouton de gestion renvoie au gestionnaire Chromium existant; aucun éditeur egui ou site supplémentaire n’est inventé.
