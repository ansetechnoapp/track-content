# Spécification — sélecteur de projet dans la barre commune

## État

Maquette pré-code, créée à partir des deux captures fournies pour cette demande. Les captures ne donnent pas d’identifiant du build; la comparaison confirme les contrôles visibles et leur ordre, pas l’identité du binaire.

## Contenu et disposition

- Barre visée : deuxième rangée du shell Windows, actuellement `Screen::Home`, `Screen::Projects`, `Screen::Production` et le Studio de montage.
- Ordre : sélecteur de section **Espace**, séparateur, sélecteur de projet actif, bouton **+**, puis les onglets de travail existants.
- Projet de référence montré dans les captures : **Une minute pour commencer**. La valeur illustre le contenu du contrôle, elle n’ajoute pas de projet.
- Sélecteur de projet : choix parmi les projets non archivés du registre déjà chargé; le titre courant apparaît dans le bouton et l’identifiant reste dans l’infobulle de l’option.
- Bouton **+** : conserve son menu **OUTILS LOCAUX** et toutes ses entrées/actions; seul son emplacement change.
- Studio : le sélecteur spécifique au contenu du Studio est retiré. Le sélecteur commun pilote l’identité active existante et le flux d’activation synchronise le même `projectId` dans l’espace de travail Studio.

## Correspondance code–actions

| Contrôle | Propriétaire actuel | Action à conserver |
|---|---|---|
| **Espace** | `app/shell_ui.rs::primary_section_selector` | Choisir la surface principale |
| Projet actif | `app/editing_studio_ui.rs::editing_studio_project_picker` et `app/project_state.rs::try_activate_project_identity` | Choisir un projet enregistré, synchroniser l’identité Desktop et son espace Studio |
| **+** | `app/shell_ui.rs::top_toolbar` | Ouvrir les vues du panneau partagé, créer un Terminal ou ouvrir un média |

## États et contraintes

- Aucun projet actif dans le registre : afficher **Choisir un projet…**; ne pas proposer de projet archivé.
- Import de projets ou import média en cours : conserver le refus actuel du changement de projet et afficher son erreur existante.
- Sur Studio, l’ouverture du sélecteur commun masque le WebView du lecteur le temps que le menu soit ouvert, comme le faisait le sélecteur local.
- Sur les autres plateformes, conserver la barre actuelle. **Outils web** garde son bandeau spécialisé et le Navigateur garde sa barre sans deuxième rangée.
- À petite largeur, les onglets restent dans leur zone défilante; le sélecteur de projet et le bouton **+** gardent leur place près de **Espace**.

## Points de revue

- Le projet commun et le Studio affichent le même titre après un changement.
- **+** apparaît immédiatement après le sélecteur de projet et son menu expose les mêmes entrées.
- Aucun ancien sélecteur de projet en double ne reste dans l’en-tête du Studio.
- À largeur réduite, les contrôles à gauche restent visibles et les onglets se défilent horizontalement.
