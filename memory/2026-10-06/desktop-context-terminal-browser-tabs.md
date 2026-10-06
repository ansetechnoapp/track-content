# Onglets projet, Terminal et navigateur dans le panneau droit

## Faits observés

Le panneau droit de Track Content Desktop affichait le contexte actif du projet. Il existait aussi une seule session Terminal dockable, mais le panneau ne permettait pas d’ajouter plusieurs sessions indépendantes. Les vues WebView2 de `/tools` et de Sites étaient déjà hébergées séparément par `EmbeddedWebViewHost`, avec un seul hôte WebView actif et des profils persistants distincts.

La référence officielle Codex Desktop documente l’ouverture d’un Terminal depuis un nouvel onglet et l’ouverture d’un nouvel onglet Navigateur. Elle n’exige pas que les profils du navigateur habituel soient partagés : le navigateur intégré conserve son profil propre ([terminal](https://learn.chatgpt.com/docs/integrated-terminal), [navigateur](https://learn.chatgpt.com/docs/browser?surface=app)).

## Cause confirmée

Le rendu `render_right_panel` ne proposait que « Contexte » et une seule instance Terminal. `terminal::Workspace` détenait directement un unique parseur VT et un unique PTY. La vue Sites existante était seulement montée depuis l’écran plein format Sites; le panneau droit ne lui fournissait aucune géométrie WebView.

## Résolution appliquée

- Le panneau droit propose les onglets « Infos projet », « Terminal » et « Navigateur », avec un menu `+` pour créer un Terminal ou ouvrir le navigateur. L’affichage interne des informations de projet reste le contenu de `render_context_panel`.
- `terminal::Workspace` gère plusieurs sessions indépendantes. Chaque onglet possède son propre PTY, son tampon VT et son historique. Créer un onglet démarre PowerShell; fermer un onglet arrête sa session; masquer le dock laisse les sessions ouvertes.
- Le navigateur du panneau utilise `sites::Workspace::compact_browser_ui` et l’hôte WebView2 Sites déjà existant. Le fournisseur se choisit dans la liste déclarée, et la navigation reste liée à son domaine. Aucun navigateur externe ni destination libre n’est ajouté.
- Depuis `/tools`, l’onglet Navigateur attend l’accusé de changement de surface existant avant d’afficher Sites. Le panneau ne monte donc pas deux WebViews simultanément.

## Prévention

Avant d’ajouter une surface WebView native, réutiliser `EmbeddedWebViewHost` et le profil de la surface concernée; conserver sa politique d’origine et son cycle de changement de surface. Pour un Terminal multi-onglets, chaque PTY doit appartenir à une session distincte; masquer le panneau ne doit pas arrêter les autres sessions.

## Validation

- `pnpm run project:registry-audit` : 7 identités, 7 dossiers, parité locale synchronisée.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussi.
- `rustfmt --edition 2024 --check` sur `terminal.rs` et `sites.rs` : réussi.
- La vérification rustfmt complète de `app.rs` signale du formatage préexistant dans des zones hors du rendu ajouté; aucun reformatage global n’a été appliqué.
- Aucun test automatisé ni essai de fenêtre/WebView2 n’a été effectué. Le rendu, le cycle de vie PTY dans la fenêtre et les bascules de profil restent à observer.

## Limites

Le navigateur de ce panneau n’est pas un navigateur général. Il expose uniquement les fournisseurs déjà allowlistés de Sites, conformément aux règles du projet. L’ouverture du Navigateur n’ouvre pas automatiquement un fournisseur; l’utilisateur le choisit puis clique « Ouvrir ».

## Audit et corrections — 6 octobre 2026

### Faits observés

L’audit a trouvé cinq incohérences statiques dans les parcours ajoutés. Le calcul de disposition ne réservait une largeur qu’au contexte et au Terminal, tandis que le navigateur imposait malgré tout une largeur minimale; l’état Navigateur et l’état calculé pouvaient donc diverger, surtout quand les préférences masquaient le contexte. La vue compacte n’affichait pas `last_error` et le changement de vue WebView ne redemandait pas toujours un rendu après avoir écrit cette erreur. Après le changement de fournisseur, la WebView Sites pouvait rester hébergée mais suspendue, ce qui supprimait l’invite d’ouverture fondée seulement sur `has_view`. La WebView pouvait aussi réapparaître avec ses anciennes dimensions pendant une frame avant que le panneau lui fournisse sa géométrie. Enfin, l’onglet Terminal restait sélectionné dans le panneau droit même si sa session avait été déplacée en bas.

### Cause confirmée

La visibilité du navigateur avait été ajoutée au rendu du panneau, mais pas au calcul de largeur du modèle `EffectiveLayout`. Les erreurs de navigation sont produites après le rendu du contenu compact; sans demande de rafraîchissement, l’interface pouvait conserver l’ancien affichage. `has_view` décrit l’existence de l’hôte WebView, pas l’ouverture du fournisseur actuellement choisi. L’étape de synchronisation montrait la WebView même lorsqu’aucun nouveau rectangle n’était disponible.

### Résolution appliquée

- Le calcul de disposition accepte maintenant un panneau droit auxiliaire. L’onglet Navigateur réserve la largeur du panneau même si « Infos projet » est masqué, sans changer cette préférence; la compaction préserve l’espace central sur les fenêtres étroites. Le minimum du navigateur suit le minimum de panneau contextuel.
- La vue compacte affiche les erreurs Sites, déclenche un rafraîchissement quand la synchronisation change l’erreur et efface une erreur après une ouverture réussie ou un changement de fournisseur.
- L’invite de l’espace WebView dépend également de l’ouverture effective du fournisseur, ce qui évite un panneau vide après le changement de fournisseur.
- La WebView reste masquée si son rectangle manque ou si son redimensionnement échoue; elle devient visible seulement une fois sa géométrie mise à jour.
- La sélection revient à « Infos projet » quand le Terminal est fermé ou déplacé vers le dock inférieur.

### Prévention

Quand une nouvelle surface devient visible, inclure son état dans le calcul de disposition et tester le cas où les autres panneaux sont masqués. Distinguer l’hôte WebView existant du contenu effectivement chargé. Ne jamais réafficher une WebView avant d’avoir appliqué le rectangle de sa nouvelle surface. Pour une erreur écrite après le rendu egui, demander un rafraîchissement si son état change.

### Validation

- `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2` : 189 réussis, 0 échec, 1 ignoré; les deux nouveaux tests de disposition du navigateur réussissent.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussi; cinq avertissements `dead_code` préexistants dans Dossiers, stockage et `/tools`.
- `rustfmt --edition 2024 --check` sur `layout.rs`, `sites.rs` et `terminal.rs`, ainsi que `git diff --check` ciblé : réussis.
- Aucun essai de fenêtre Desktop/WebView2 n’a été effectué; l’interaction réelle et le rendu natif restent à observer.
