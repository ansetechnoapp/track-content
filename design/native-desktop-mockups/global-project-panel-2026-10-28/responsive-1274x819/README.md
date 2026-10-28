# Reflow Studio + Projets — 28 octobre 2026

**Mise à jour ultérieure :** le nom actif est désormais dans le panneau, entre la recherche et la liste, conformément à la [demande précisée](../../project-active-title-sidebar-2026-10-28/README.md). Quand Projets est replié, le nom n’est pas affiché dans la barre globale.

## Écran et objectif

- **Écran :** Studio de montage sous Windows, viewport fourni de 1274 × 819 pixels physiques; le dock **Outils web** est visible à droite.
- **Tâche :** garder l’espace de montage et le navigateur intégré utilisables quand la fenêtre se resserre, tout en conservant l’accès au projet actif et à la liste des projets.
- **État observé :** la capture jointe montre le panneau Projets ouvert à gauche, le Studio au centre et le dock CEF Outils web à droite. Le Studio est réduit à environ 550 pixels de large. La bordure jaune est une annotation de la capture.
- **Limite de mesure :** la capture ne donne ni la zone cliente logique egui, ni le facteur DPI. Le seuil d’implémentation est donc défini en points egui; il ne se déduit pas des pixels physiques seuls.

## Sources et comparaison avant code

- `project_selector_ui.rs::active_project_sidebar` rend un dock gauche fixe de 260 points; `app_state.rs` l’ouvre par défaut.
- `shell_ui.rs::effective_layout` transmet à `LayoutPreferences::effective` la largeur complète du viewport.
- `layout.rs::effective` réserve la place pour le rail de navigation et son panneau, mais pas pour Projets.
- `app.rs` rend Projets avant `render_work_panel`; le dock droit est donc calculé comme si les 260 points restaient disponibles, puis le Studio perd cette largeur.
- `work_panel_ui.rs` applique la largeur calculée au dock de travail/CEF.
- La capture montre l’ancien bouton Projets dans la rangée blanche et le repère « e » dans la barre de titre. Le worktree courant déplace déjà ce bouton dans la barre de titre; `agent-control status` ne trouve aucune session Desktop active pour capturer cette version. Ce changement de bouton est antérieur à cette proposition responsive et n’est pas une nouvelle interaction de ce lot.

L’audit de l’éditeur a identifié les zones à préserver : vues **Montage vidéo**, **Timeline** et **Texte & audio**; panneau Séquences/Médias; aperçu; Inspecteur; timeline multipiste. La capture de référence `../capture-diagnostic-1280x820.png` montre ces contrôles ensemble lorsque le Studio a assez de largeur.

La proposition [proposition.png](proposition.png) compose ce Studio avec le dock Outils web de la capture jointe. À 1274 points egui, Projets se replie; le Studio reçoit une réserve de 920 points et le dock droit passe à 354 points. Les vues et panneaux de montage restent donc visibles ensemble. Sous 920 points, Montage vidéo, Timeline et Texte & audio se réorganisent verticalement avec défilement; Frame Review et Video Review gardent leurs colonnes jusqu’à leurs minima locaux de 534 et 490 points, puis les empilent. Les éléments ne sont pas coupés ni retirés par le breakpoint. La capture CEF est un extrait exact de l’image utilisateur, redimensionné pour le dock proposé. Cette composition déterministe n’est pas une capture native ni une preuve de build. La première proposition, qui laissait le centre noir et vide, est remplacée par celle-ci.

![Proposition responsive à la largeur de la capture](proposition.png)

## Spécification d’implémentation

### Seuils et unités

- Garder le panneau Projets à **260 points egui** en disposition large.
- Sur **Studio de montage** avec le dock de travail à droite ouvert, le seuil de repli Projets est `260 + 920 + 330 = 1510 points egui` : largeur du panneau Projets + largeur nécessaire aux trois colonnes du Studio + largeur minimale du dock droit.
- La largeur minimale de 920 points suit le breakpoint utilisé par l’éditeur. À cette largeur, Médias, aperçu et Inspecteur tiennent dans leur disposition commune sans leurs minima de colonnes déborder.
- Mesurer `ctx.viewport_rect().width()` en points egui. Les 1274 pixels de la capture ne sont pas employés directement comme seuil.
- Quand la fenêtre passe de la disposition large à la disposition compacte, replier le panneau Projets s’il est ouvert. Si Desktop démarre sous le seuil, le premier passage en disposition compacte replie aussi le panneau ouvert par défaut.
- En repassant au-dessus du seuil, ne pas rouvrir automatiquement le panneau. L’utilisateur garde le choix par le bouton global. S’il le rouvre en disposition compacte, le Studio garde la plus grande largeur possible et le dock droit descend jusqu’à 330 points si nécessaire.

### Composants et comportement

| Élément | Disposition large | Disposition compacte |
|---|---|---|
| Panneau Projets | Dock gauche de 260 points, recherche et liste inchangées | Replié à l’entrée en compact; rouvrable par le bouton global |
| Projet actif | Nom affiché entre la recherche et la liste | Même nom après ouverture du panneau; aucun nom dans la rangée globale quand le panneau est replié |
| Studio | Réserve de 920 points permettant les vues, le panneau de composition, l’aperçu, l’Inspecteur et la timeline | Montage vidéo, Timeline et Texte & audio gardent leurs panneaux dans une pile scrollable sous 920 points; Frame Review et Video Review gardent leurs colonnes tant que leurs minima locaux (534 et 490 points) tiennent, puis les empilent |
| Outils web / CEF | Dock droit, sans recouvrement | Reste visible à droite, borné à 330 points minimum; sa largeur préférée est réduite pour préserver la réserve du Studio |

Ne pas créer de popup qui recouvre le viewport CEF. En mode compact du montage, conserver des accès nommés à **Séquences**, **Médias**, **Aperçu** et **Inspecteur**. La Timeline reste horizontalement défilable; ses panneaux latéraux ne doivent pas disparaître l’un au profit de l’autre. Les lecteurs WebView intégrés aux piles doivent être limités au viewport visible du défilement pour ne pas recouvrir d’autres panneaux. Ne pas modifier le routage ou les données du projet; une sélection conserve `try_activate_project_identity` et le comportement de recherche existants.

## Revue de la proposition

- Le projet courant reste identifiable sans la liste ouverte; la commande de réouverture reste visible dans la barre de titre courante.
- Le Studio garde visibles le panneau de composition, l’aperçu, l’Inspecteur, les onglets de vue et la timeline multipiste; Projets se replie pour fournir la largeur nécessaire.
- L’accès au nom et à la liste Projets demande une action explicite en compact; le nom n’est pas répété dans la barre globale.
- Revue de maquette : le contenu réel de la capture diagnostic est visible, y compris les trois vues, la liste Médias, l’aperçu, l’Inspecteur et les pistes. Le dock CEF reprend les pixels de la capture utilisateur et est réduit à 354 points dans cette proposition. La position du bouton reflète le worktree courant et diffère de la capture utilisateur à cause de l’ancienne build ouverte.

## Critères de revue après implémentation

- Capturer le Studio à 1274 × 819 pixels physiques, puis consigner le viewport logique egui et son `pixels_per_point` si la fenêtre correspondante peut être observée.
- Examiner les largeurs logiques 1349, 1350 et 1351 points, dans les deux sens; vérifier qu’un panneau fermé par adaptation ne se rouvre pas tout seul et qu’un clic manuel peut le rouvrir.
- À 1274 points, vérifier une largeur du Studio d’au moins 920 points, les trois vues, la liste de composition, l’aperçu, l’Inspecteur et la timeline, avec le dock CEF visible.
- Sous 920 points de largeur centrale, vérifier le reflow vertical de Montage vidéo, Timeline et Texte & audio; les panneaux Médias/Séquences, Aperçu et Inspecteur restent présents. Sous 534 points en Frame Review et 490 en Video Review, vérifier leur pile verticale.
- Faire défiler les piles contenant un lecteur WebView; vérifier que le lecteur reste borné à son viewport et ne recouvre pas le titre ni les panneaux voisins.
- Rouvrir manuellement Projets sous le seuil; vérifier que le Studio reflowe ses composants et que le dock droit reste à 330 points au minimum.
- Vérifier en capture native les labels, clipping, dock, focus et scroll. Une capture egui ne contient pas les pixels du HWND enfant CEF; la capture utilisateur actuelle reste l’unique preuve des pixels de la page web tant qu’une capture complète de la fenêtre n’est pas obtenue.

## Implémentation et état des preuves — 28 octobre 2026

Le code partage la largeur Projets de 260 points dans `layout.rs`. `shell_ui.rs` retranche cette largeur au budget quand le panneau est ouvert et suit le franchissement du seuil de 1510 points. `app_state.rs` garde l’état de transition temporaire; `app.rs` applique l’adaptation avant le clic de la barre de titre. `project_selector_ui.rs` utilise la même constante pour son dock. Le Studio réserve 920 points au montage complet; Montage vidéo, Timeline et Texte & audio passent en pile scrollable sous 920. Frame Review et Video Review conservent leurs colonnes jusqu’à leurs minima de 534 et 490 points. Les lecteurs WebView des piles sont bornés au `ScrollAreaOutput.inner_rect` et masqués lorsqu’ils ne croisent plus le viewport.

**Revue source indépendante :** aucun défaut bloquant restant. Les minima Frame Review/Video Review sont cohérents avec leur largeur calculée et gardent les deux colonnes visibles tant qu’elles tiennent; la pile s’active sous ces seuils. La revue a aussi vérifié le budget 920/1510, la pile complète Texte & audio et le clipping des lecteurs enfants.

**Contrôle :** `git diff --check` retourne 0; il ne signale que des avertissements LF/CRLF. Aucun test automatisé n’a été lancé. Le build n’a pas été lancé, car la mémoire disponible ne permettait pas de réserver la marge requise du scheduler Cargo. `agent-control status` ne trouve aucune session Desktop active; aucune capture native post-changement n’est revendiquée.

**Limites de la maquette :** la capture utilisateur mesure 1274 × 819 pixels physiques; DPI et build d’origine inconnus. Le bouton de barre de titre dans le code courant diffère de sa position sur cette capture. Le PNG de proposition est une composition déterministe; le dock CEF visible est un extrait exact de la capture utilisateur redimensionné pour le dock proposé, pas une preuve de son rendu après modification.
