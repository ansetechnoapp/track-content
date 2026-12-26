# Navigateur — baseline, maquettes et contrôle (lots B0 à B4)

Les PNG de `design/native-desktop-mockups/` sont ignorés par Git : ce fichier doit suffire à les comprendre et à les reproduire.

## 1. Métadonnées

| Donnée | Valeur |
|---|---|
| Date | 26 décembre 2026 |
| Tailles CSS | 1360 × 860 (ouverture) et 980 × 680 (minimum) |
| Échelle | `devicePixelRatio` 1, Windows 96 DPI (100 %) |
| Thèmes | clair et sombre, tokens de `resources/ui-v2/src/styles/tokens.css` |
| Baseline | exécutable Desktop au commit `9a5763b2`, WebView2 + CEF réels, données isolées, page locale de test |
| Maquettes | `docs/browser-ux-evolution/mockups/browser-ux-mockups.html`, rendu Edge headless à taille exacte |
| Rendu final | dossier `after/`, exécutable et moteur CEF protocole 11 issus de ces lots |

**Limite de la baseline :** le masquage du `Tabstrip` sur le Navigateur n’était pas dans `9a5763b2` (il était seulement préparé dans l’index Git). Les captures baseline montrent donc encore cette bande.

### Fichiers

- `baseline/` — 19 PNG et `metadata.json` : `01-navigation`, `02-compact-48px`, `03-favoris` (4 variantes chacun), `04-page-connexion-2fa` (clair, 2 tailles), `05-clic-capture-sans-effet`, `06-import-sans-effet`, `07-erreur-session`, `08-menu-principal-page-masquee`, `09-dock` (clair, 1360).
- Maquettes — `01-navigation-{light,dark}-1360x860`, `02-sessions-drawer-light-1360x860`, `03-compact-rail-48px-1360x860`, `04-capture-mode-{1360x860,980x680}`, `05-dock-mode-workpanel`.
- `after/` — navigation, sessions, favoris et rail compact en 2 tailles × 2 thèmes, puis capture, import, erreur, menu et dock.

La page de connexion est une page locale imitant un formulaire. Aucun vrai compte n’a été utilisé.

## 2. Code ↔ baseline

Lignes du commit `9a5763b2`.

| Contrôle visible | Code | Constat |
|---|---|---|
| Barre `Médias` / `Capturer` de 38 px | `NavigatorWorkspace.svelte:239-299` | présente, s’ajoute à la barre de titre et au `Tabstrip` |
| `Médias` | `NavigatorWorkspace.svelte:242`, modale `:441-443` | ouvre une modale presque vide qui masque la page |
| `Capturer des médias` | commande `MediaTogglePicker`, `media_helpers.rs:2000` | **sans effet visible** au premier clic (capture 05) |
| Importer | `NavigatorWorkspace.svelte:266` | **sans effet** : tombe dans `_ => {}` (`media_helpers.rs:2034`, capture 06) |
| Toute erreur utilisateur | `flow_browser.rs:544` | **remplace la page** par « La session navigateur s’est interrompue » (capture 07) |
| Menu principal | `App.svelte` + masquage CEF | la page entière disparaît derrière le menu (capture 08) |
| `Onglets` / `Favoris` | `NavigatorRail.svelte:259-282` | deux onglets de rail |
| Nouvel onglet | `NavigatorRail.svelte:219`, `:290` | deux boutons distincts |
| Replier | `NavigatorRail.svelte:106` | en bas du rail, état perdu au redémarrage |

## 3. Maquettes ↔ code livré

| Élément | Origine | Code livré | Écart avec la maquette |
|---|---|---|---|
| Menu, recherche, chaîne, projet, fenêtre | (a) préservé | `Titlebar.svelte` | aucun |
| Dock : `Médias`, `Sessions et onglets`, capture | (a) préservé | `NavigatorWorkspace.svelte:213`, `:337-342` | aucun |
| Capture en un clic, annulation, import, reprise | (b) B1 | `capture_actions.rs:63`, `:112`; `NavigatorActions.svelte:60-151` | ajout de « Annuler » pendant l’activation et de « Continuer » si la sélection est en pause |
| Compteur `Médias` | (b) B1 | `NavigatorActions.svelte:29`, `capture_actions.rs:49` | ouvre `Visuels`, plus de modale |
| Actions dans la barre de titre | (c) B2 | `Titlebar.svelte:399-408` | aucun |
| Raccourcis, Replier en haut | (c) B2 | `NavigatorRail.svelte:186`, `:222` | aucun |
| Pied de rail : session + favoris | (c) B2 | `NavigatorRail.svelte:446` | aucun |
| Tiroir Sessions | (c) B2 | `NavigatorSessionsDrawer.svelte:82`, `:225-235` | « Nouvelle session » est un `+` dans l’en-tête, pas une ligne en pointillés |
| Rail compact 48 px | (c) B2 | `NavigatorRail.svelte:124-160` | aucun; état conservé dans SQLite |
| Icônes de site, `Ctrl+T`, `Ctrl+W` | (d) B3 | `favicons.rs`, `native_commands.rs` | initiale affichée tant que l’icône n’est pas reçue |

Libellés français relus un par un : aucun libellé corrompu ni commande inventée. Corrections faites aux maquettes reçues : émojis remplacés par les icônes du logiciel, couleurs du thème sombre et de l’accent alignées sur `tokens.css`, mention « +70 px gagnés » retirée de l’interface simulée.

## 4. Critique

- **Tâche.** Capturer puis importer demande deux clics et la sélection, sans quitter la page. L’action principale est la seule en couleur d’accent.
- **Hiérarchie.** Une seule barre au lieu de trois. Le projet cible reste à gauche, l’action sur la page à droite.
- **Lisibilité.** Texte de 11 à 12 px dans le rail : dense, cohérent avec le reste du logiciel. Contrastes calculés sur `--bg-sidebar` : principal 15,37 (clair) / 16,13 (sombre), secondaire 6,48 / 8,22, discret 4,72 / 4,61; texte sur accent 4,89 / 7,33. Tous dépassent 4,5.
- **Composition.** Marge extérieure de 12 px à gauche et à droite, vérifiée sur les captures finales.
- **Densité.** Onglets de 32 px. La place gagnée va à la page.
- **En étroit (980 px).** La capsule de chaîne et le texte « Capture · N sélectionnés » se réduisent (`● 2`). Le nom du projet, `Studio` et les actions restent entiers, sans débordement mesuré.
- **États.** Activation, sélection, pause, import, import partiel, erreur et verrouillage ont chacun un texte. Un refus ne remplace plus la page.
- **Accessibilité.** Mesure en direct : aucun bouton visible du Navigateur sous 24 × 24 px. Chaque bouton à icône a un nom accessible. Le parcours complet au clavier et le lecteur d’écran n’ont pas été testés.
- **Mouvement.** Plus de transition de largeur du rail : la page Chromium serait redimensionnée à chaque image.

**Point laissé ouvert.** En thème sombre, la barre d’adresse de Chromium et la page restent claires. C’était déjà le cas dans la baseline.
