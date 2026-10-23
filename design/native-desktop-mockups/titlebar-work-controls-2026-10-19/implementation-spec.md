# Spécification — commandes globales dans la barre de titre

## Portée

- Surface : barre de titre Windows de Track Content Desktop, `Screen` natifs hors `Tools`.
- État représenté : `EditingStudio`, dock droit visible avec `Browser` actif; contrôle **À droite** sélectionné et **En bas** désactivé.
- Viewport de référence : 1920 × 1028 pixels à 1 pixel par point; bande visible de 1920 × 78 pixels.
- Barre de titre : hauteur existante de 38 points.

## Ordre et géométrie

De gauche à droite dans la zone à droite du titre, immédiatement avant les contrôles Windows :

1. **Navigateur** — 32 × 30 points.
2. **Contexte actif** — 32 × 30 points.
3. **À droite** — 32 × 30 points.
4. **En bas** — 32 × 30 points.
5. Espacement de 4 points.
6. Réduire, agrandir/restaurer, fermer — 46 × 38 points chacun, tailles existantes.

La zone libre de déplacement et de double-clic prend la largeur restante. La rangée d’onglets conserve le sélecteur d’espace, les onglets et le « + » global. Le menu « + » garde sa liste et ses actions existantes.

## Correspondance contrôle–action

| Contrôle | Visibilité et état | Action inchangée |
|---|---|---|
| Navigateur | Visible sur les écrans natifs; sélectionné dans `Screen::Browser`; absent dans `Screen::Tools` où la barre spécialisée donne accès au Navigateur | Ouvrir le Navigateur ou revenir à l’écran précédent par `toggle_browser_screen()` |
| Contexte actif | Visible sauf dans `Screen::Browser` et `Screen::Tools`; sélectionné si le popover est épinglé | Ouvrir/épingler le popover au survol ou au clic; Échap et clic extérieur le ferment. Depuis le titre, le popover s’ouvre sous la rangée des onglets pour la laisser visible. |
| À droite | Visible sauf dans `Screen::Browser` et `Screen::Tools`; sélectionné si le dock droit est actif; activation respecte la règle propre au Studio | `toggle_work_panel_dock(Right)` |
| En bas | Visible sauf dans `Screen::Browser` et `Screen::Tools`; désactivé dans Studio de montage et HyperFrames Studio | `toggle_work_panel_dock(Bottom)` quand activé |
| « + » inférieur | Reste sur la rangée des onglets | Ouvre les vues et outils du panneau partagé déjà listés dans son menu |

## Critères de revue

- Les quatre boutons apparaissent à droite de la barre de titre, avant Réduire/Agrandir/Fermer.
- Les commandes Windows restent à leur position et taille habituelles.
- Les infobulles, états, commandes clavier et actions des quatre boutons restent les mêmes.
- « + » demeure dans la barre des onglets; son menu complet continue d’ouvrir les mêmes vues.
- La barre Outils web reste spécialisée et ne reçoit pas de seconde copie de Contexte actif.
- Le déplacement et le double-clic de la zone libre de titre continuent de déplacer ou maximiser la fenêtre.
- Vérifier une capture post-build de la fenêtre et distinguer le framebuffer egui des pixels CEF/WebView2.

## Résultat de revue — 19 octobre 2026

Le bundle `422569fa40d3852f512815956cda1b1f1c5bc4402869df23d9c9b620816b94b9`, lancé avec le profil Desktop existant et réagrandi à 1920 × 1028, confirme l’ordre des quatre contrôles avant les commandes Windows et le « + » sur la rangée des onglets. [La capture post-build](post-build-titlebar-work-controls-1920x1028.png) est un snapshot egui qui n’inclut pas les pixels de la fenêtre enfant CEF. Les positions sont vérifiées visuellement; les actions n’ont pas été exercées.
