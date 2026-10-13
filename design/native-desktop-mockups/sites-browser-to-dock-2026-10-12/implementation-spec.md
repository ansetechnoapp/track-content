# Spécification — déplacer le navigateur Sites dans le dock

## Source et état de référence

- Écran : `Screen::Sites`, ouvert depuis l’icône Sites du rail.
- Capture de référence : `baseline/sites-library-closed.png`, 1920 × 1058, build Release `gui-diagnostics`, SHA-256 `5a29c4e8a6f43a8c8e189d1725c2411a7abc02580e09974009e71b047bdd6d78`.
- La capture montre le thème clair, la Bibliothèque fermée, les onglets Sites, Projets et Nouvelle production, un projet synthétique actif, les favoris Meta AI, les commandes Web, une adresse vide, l’espace navigateur vide et la colonne Agent et résultats avec état Meta AI et aucune tâche. Le projet et son statut sont ceux du profil de diagnostic, pas des données réelles.
- Code vérifié avant maquette : `native/track-content-desktop/src/sites.rs` (`Workspace::ui`, `compact_browser_ui`, `side_panel`, `sync_browser`); `src/app/work_panel_ui.rs` (branche `RightPanelTab::Browser`); `src/app.rs` (rectangle et cycle de vie du navigateur). Le panneau droit bloque expressément Browser sur Sites; ailleurs `compact_browser_ui` fournit les contrôles et le rectangle de la même surface Sites.

## Correspondance de la maquette

### Sites sans navigateur ouvert

- Conserver le rail gauche et la barre d’onglets.
- En-tête : `Sites et médias`.
- Sous-titre : `Recherche des vidéos et des images du projet actif.`
- Repère d’accès : `Navigateur, favoris et sélection Flow : panneau droit → Navigateur.`
- Deux cartes côte à côte lorsque la largeur le permet; elles s’empilent à faible largeur.
- Carte gauche : fournisseur d’agent, état de clé, champ de clé, `Enregistrer`, `Supprimer la clé enregistrée`, média `Vidéos` ou `Images`, termes et `Rechercher via l’API`.
- Carte droite : `Tâches` et ses états/résultats existants. L’état de cette proposition est `Aucune tâche pour ce projet.`
- L’exemple Pexels sans clé est synthétique. Le bouton de recherche est inactif quand la requête est vide, conformément au garde existant.

### Sites avec Navigateur dans le panneau droit

- Le dock conserve ses onglets et son bouton `+`; Navigateur est l’onglet actif.
- Le dock affiche les favoris, `Ouvrir`, retour/avance/rechargement, l’adresse, `Aller` et la vue CEF du même workspace Sites.
- En mode Flow, conserver dans le dock `Sélectionner les médias`, `Importer (n)` et le statut/reprise d’import.
- Le panneau de recherche utilise l’espace restant et garde ses deux colonnes si celles-ci restent lisibles.
- Le navigateur garde le profil, la navigation courante, les favoris, le mode média et les sélections existants; ne pas démarrer un second navigateur ou profil.

## Modifications demandées et périmètre

1. Retirer de l’écran principal l’adresse, les favoris, `Ouvrir le site`, les flèches, le bouton recharger, le grand rectangle Web et les statuts propres à la navigation.
2. Garder sur l’écran principal la recherche Pexels/Pixabay, la gestion des clés, les tâches et leurs sorties; rendre leur disposition adaptée à l’espace libéré.
3. Autoriser l’onglet Navigateur du panneau droit sur `Screen::Sites`, et lui passer l’unique rectangle navigateur pour le cycle de vie CEF.
4. Supprimer le chemin qui affichait un message d’indisponibilité du dock sur Sites. Garder les messages de disponibilité propres à Outils web et HyperFrames Studio.
5. Corriger les instructions Pexels/Meta AI/Flow/Vids qui présument que le navigateur est dans l’écran Sites.
6. Mettre à jour ce document, `native/track-content-desktop/docs/sites-integration.md`, le relevé `native/track-content-desktop/docs/interface-ui-ux-reference.md` et l’index de maquettes.

## Contrôles d’acceptation

- Aucun favori, champ d’adresse, bouton de navigation ni rectangle Web dans l’écran principal Sites.
- Recherche média, fournisseur, clé, tâche et message vide toujours accessibles; le contenu s’adapte en deux colonnes puis s’empile.
- `+ → Navigateur` ouvre la vue dans le panneau droit même lorsque Sites est actif.
- Une seule surface Sites/CEF et un seul profil sont utilisés; le rectangle synchronisé est celui du dock uniquement.
- Sélection et import Flow restent disponibles dans le Navigateur; les messages affichent le bon emplacement.
- Compiler les diagnostics natifs, capturer Sites avec dock fermé et ouvert dans un profil temporaire, comparer les deux images au spécimen.
- Les captures egui ne prouvent pas le rendu CEF natif, les clics, la saisie ou une session Flow; signaler cette limite explicitement.
