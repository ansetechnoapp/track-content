# Focused Workspace · proposition v5

Cette passe répond au retour sur les captures natives : v3 et v4 reprenaient encore les bandes de menus et d’onglets, le catalogue latéral et la place du canvas. V5 fusionne menus, onglets, contexte projet et commandes dans un seul bandeau; garde les destinations dans le rail; déploie le catalogue complet depuis la commande « Modules »; et rend le canvas accessible dès le rail.

## Maquettes

![Accueil natif v5 avec projet actif, Terminal à droite et menu ouvert](native/home-active-terminal-menu.png)

![Tiroir de la bibliothèque avec les 18 modules et les deux ressources](native/module-library-open.png)

![Galerie des 18 modules natifs](native/modules-v5-contact-sheet.png)

![Galerie des docks, du navigateur et d’Outils web](native/docks-v5-contact-sheet.png)

![Destinations natives et états principaux](native/destinations-v5-contact-sheet.png)

La correspondance par page, la liste des 37 vues, les actions observées et les limites sont dans [implementation-spec.md](implementation-spec.md) et [implementation-spec.json](implementation-spec.json). Le viewport de référence est 1920 × 1030. Le [rapport de comparaison](../COMPARISON-AUDIT.md) confronte v5 aux six captures natives.

## Contenu conservé

- Accueil : titre et identifiants du projet joint, cinq exécutions, aucune active, quatre erreurs HyperFrames, les actions existantes et le menu du Terminal.
- Navigation : destinations sur le rail; recherche, 18 modules, deux ressources et ouverture en onglet courant ou nouvel onglet dans le tiroir Bibliothèque.
- Pages métier : leurs contrôles, gardes et états projetless sont liés aux modules propriétaires egui et à la fixture diagnostique.
- Outils web : l’état CDP et la WebView locale restent visibles; le bandeau adopte une composition compacte sans rail, comme dans le code natif. Le Terminal reste docké à droite et le dock Ports occupe uniquement la largeur du workspace inférieur, jusqu’au bord du Terminal. `Panneaux` conserve l’accès aux vues latérales.
- Docks natifs : commandes du Terminal, Navigateur, Ports et Sortie gardées, avec les libellés et états visibles dans les captures.

## Statut

**Proposition à auditer, non approuvée pour l’implémentation.** Les images sont composées par un générateur déterministe et ne sont pas des captures de l’application. La comparaison visuelle des états repères est faite; avant le code, chaque image doit encore être contrôlée avec son propriétaire de contrôle. La bibliothèque ouverte est une interaction proposée et doit être raccordée au bouton du rail si la composition est retenue. Cette refonte porte sur le logiciel natif : le shell natif « Outils web », sa WebView et ses docks restent dans le périmètre, tandis que les pages métier React `/tools` sont explicitement laissées de côté à la demande de l’utilisateur. Le dockage droit du Terminal et le panneau inférieur restent à confronter à l’exécution dans plusieurs dimensions de fenêtre.

