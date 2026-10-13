# Sites et médias : navigateur dans le panneau droit — 12 octobre 2026

## Intention

L’utilisateur demande de retirer le navigateur de l’écran « Sites et médias », car le Navigateur du panneau droit suffit. L’écran Sites doit donc se concentrer sur la recherche de médias, les clés API, les tâches et les résultats. Les favoris, l’adresse, la navigation Web et les commandes de sélection Flow restent dans l’unique navigateur Sites, ouvert depuis le panneau droit.

## État existant observé avant code

- La capture [avant modification](baseline/sites-library-closed.png) vient du binaire Release `gui-diagnostics` SHA-256 `5a29c4e8a6f43a8c8e189d1725c2411a7abc02580e09974009e71b047bdd6d78`, à 1920 × 1058, avec la Bibliothèque fermée et un projet de diagnostic synthétique actif.
- L’écran affiche son en-tête, les favoris, l’adresse, les boutons de navigation, un grand rectangle navigateur vide et une colonne « Agent et résultats ».
- Le code confirme que la vue centrale et `compact_browser_ui` utilisent le même `sites_workspace`, le même profil Sites et le même hôte CEF. `app.rs` interdit actuellement le dock Navigateur lorsque `Screen::Sites` est actif; `work_panel_ui.rs` affiche alors un message à la place du navigateur.
- Les contrôles « Sélectionner les médias » et « Importer » sont rendus dans la barre Flow du navigateur. La recherche par API, le fournisseur, les clés et les tâches se trouvent dans `sites.rs::side_panel`.
- La capture et le code concordent. Le rectangle central est un espace vide tant qu’aucune page n’est ouverte; le snapshot ne prétend pas montrer un CEF réel ni une session connectée.

## Proposition pré-code

- [Écran Sites, navigateur fermé dans le dock](proposed-sites-media-workspace.png) : les contrôles de recherche et la liste des tâches occupent la zone de travail; le navigateur Web est indiqué dans le panneau droit.
- [Écran Sites, navigateur ouvert dans le dock droit](proposed-sites-browser-docked.png) : le même espace de recherche reste à gauche et l’onglet Navigateur tient à droite.
- Les images sont des maquettes déterministes superposées au shell de la capture avant code. Elles ne sont pas des captures de l’application après changement.
- L’état Pexels, le projet actif synthétique et la clé absente servent à illustrer les contrôles déjà présents. Aucun résultat, média, identifiant ou clé n’est inventé.

Voir [la spécification d’implémentation](implementation-spec.md) et [le script reproductible des maquettes](render_mockup.mjs).

## Vérification post-build — 13 octobre 2026

Le changement est compilé avec `gui-diagnostics` en profil `dev`, hors ligne et en un job. SHA-256 du binaire capturé : `2fb6a6b0e63a75d357e619b54fbdee26237cc2e3303a9e3662f3faed25c2e6a5`. Le paquet Release n’a pas été construit pour cette vérification.

- [Sites — 1920 × 1058](post-build/sites-media-search-1920x1058-final-20261013/sites-media-search.png) : l’écran central n’a plus la barre d’adresse, les favoris ni la zone Web; recherche et tâches restent accessibles. Sites est sélectionné sur le rail gauche; le sélecteur de section reste sur « Atelier natif ».
- [Sites — 980 × 680](post-build/sites-media-search-980x680-final-20261013/sites-media-search.png) : les cartes s’empilent et le champ de clé avec « Enregistrer » restent dans la largeur disponible.
- [Navigateur dans le dock droit](post-build/sites-browser-dock-1920x1058-final-20261013/sites-browser-dock.png) : favoris, adresse et commandes Web sont dans le panneau; la recherche et les tâches restent visibles au centre.
- [Flow dans le dock droit](post-build/sites-flow-dock-1920x1058-final-20261013/sites-flow-dock.png) : les commandes de sélection et d’import sont au même endroit que le navigateur.

Chaque capture possède un manifeste voisin indiquant le binaire, sa taille, son hash et une fixture synthétique sans média réel. Les quatre manifestes confirment que la révision de fixture n’a pas changé et qu’aucun plan ni aucune décision humaine n’a été créé. Le rendu Flow de diagnostic est déconnecté et ses commandes restent désactivées. Le contrôle natif de navigateur n’est pas initialisé dans ce mode : les images valident l’agencement egui du dock, pas les pixels d’une page CEF, la connexion Flow, la navigation réelle, la sélection ni l’import. L’approbation humaine et le paquet Release ne sont pas couverts.

Contrôles exécutés : compilation native `gui-diagnostics`, `rustfmt --check` sur les fichiers Rust modifiés, `node --check` sur les scripts concernés et `git diff --check`. Les captures ont été relues à 1920 × 1058 et 980 × 680; aucune suite de tests Cargo n’a été lancée.
