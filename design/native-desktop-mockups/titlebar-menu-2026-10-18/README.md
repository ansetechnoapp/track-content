# Menus dans la barre de titre — 18 octobre 2026

> Archive de l’itération claire. La préférence sombre du 19 octobre remplace son style visuel; voir [la maquette actuelle](../titlebar-menu-dark-2026-10-19/README.md). Les observations et comportements historiques restent utiles pour les actions à conserver.

## Maquette ciblée

![Maquette de la barre de titre avec les menus](titlebar-menu-mockup.png)

**Écran et état :** Studio de montage, Frame sélectionnée.  
**Viewport :** bandeau 1920 × 112 px.  
**Statut :** maquette ajustée à la demande de l’utilisateur; source compilée, capture native post-build encore nécessaire.

## Demande et correspondance avec l’existant

La demande est de déplacer visuellement `Fichier`, `Modifier`, `Affichage` et `Aide` dans la barre de titre de la fenêtre. L’utilisateur a ensuite demandé de supprimer le texte visible `Track Content Desktop` en haut.

- Dans le code de départ, `main.rs` donne le titre natif `Track Content Desktop` et conserve les décorations Windows.
- `app/shell_ui.rs::menu_bar` dessinait les quatre menus, les onglets et les commandes de barre supérieure dans un `TopBottomPanel` egui séparé.
- La capture live de référence a été prise le 18 octobre avec `agent-control.mjs snapshot`, sur la fenêtre ouverte, écran `editing-studio`, état `frame`, viewport 1920 × 1005 points. Son chemin est `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\0ef0b05f5d5709f6c808ada1e4945954d4b914bafe2a9c497653e46daee9177f.png` (SHA-256 `d673733c13945c0a452e6d80257637427355e0b1c092035af1898d63b667ca55`). Le snapshot egui confirme la rangée actuelle mais ne contient pas les pixels de la barre Windows.
- Les captures fournies par l’utilisateur montrent séparément le titre de la fenêtre, la rangée actuelle des menus et onglets, ainsi qu’une barre supérieure de référence avec les commandes de fenêtre.

## Spécification retenue

1. Créer une barre de titre personnalisée Windows. Elle affiche l’icône de l’application, sans texte `Track Content Desktop`, puis les menus fermés `Fichier`, `Modifier`, `Affichage`, `Aide`; les commandes réduire, agrandir/restaurer et fermer restent alignées à droite.
2. Déplacer seulement les quatre boutons de menu dans cette barre de titre. Conserver leurs actions, ordre, libellés et raccourcis tels qu’ils sont définis dans le code actuel.
3. Garder la rangée egui suivante pour les onglets de vues et les commandes déjà présentes. Elle commence à gauche par les onglets; elle ne répète pas les menus.
4. Conserver le redimensionnement de la fenêtre, son déplacement depuis une zone vide du titre, le double-clic sur cette zone pour agrandir/restaurer et les boutons de fenêtre.
5. Sur `Screen::Tools` et `Screen::Browser`, conserver les variantes actuelles de la barre supérieure; ne pas faire apparaître les menus natifs dans les écrans qui les masquent déjà.

Le titre de fenêtre interne reste `Track Content Desktop` pour l’identité Windows de la fenêtre; la barre personnalisée ne l’affiche pas.

## Revue de la maquette

La maquette déterministe a été comparée à la capture live et au code. Les quatre libellés sont exacts; le titre texte a été retiré; les onglets et commandes existants apparaissent sur la deuxième rangée; aucune nouvelle commande métier n’est dessinée. L’audit a confirmé les actions de menu existantes et limité les espaces explicites à la barre Windows; ailleurs, l’espacement egui d’origine est conservé. `cargo check --locked --offline --jobs 1 --bin track-content-desktop` passe. Le rendu, le redimensionnement, le déplacement, le double-clic et les commandes Windows restent à valider dans une fenêtre du build correspondant.

