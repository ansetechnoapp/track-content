# LOT-B0-SPEC — Hygiène Git (`Tabstrip`), Captures Baseline & Maquettes Validables du Navigateur

- **Plan parent :** `native/track-content-desktop/docs/browser-ux-evolution/MASTER-PLAN.md`
- **Rapport obligatoire :** `native/track-content-desktop/docs/browser-ux-evolution/LOT-B0-REPORT.md`
- **Objectif :** partir d'un arbre Git propre, établir la référence visuelle réelle du Navigateur actuel dans WebView2, et produire des maquettes déterministes vérifiées contre le code et les captures avant d'entamer le code des Lots B1 et B2.
- **Interdiction stricte en Lot B0 :** ne modifier **aucun** fichier de code source applicatif (`.rs`, `.svelte`, `.ts`, `.css`). Seuls les artefacts de maquette/documentation et le commit d'hygiène de l'existant sont autorisés.

---

## 1. Étape 1 — Commit d'Hygiène de l'Existant (`Tabstrip` + `dist/`)

Avant de créer les maquettes :
1. Vérifier `git status` : confirmer que les fichiers déjà modifiés/indexés correspondent bien à :
   - `native/track-content-desktop/resources/ui-v2/src/components/Tabstrip.svelte`
   - `native/track-content-desktop/resources/ui-v2/dist/` (`index.html` + `assets/*`)
   - `native/track-content-desktop/docs/architecture-review/BROWSER-UX-CLOUD-BRIEF.md`
   - `native/track-content-desktop/docs/architecture-review/BROWSER-UX-LOCAL-OPINION.md`
   - `native/track-content-desktop/docs/browser-ux-evolution/*` et `native/track-content-desktop/docs/INDEX.md`
2. Si une instance de `track-content-desktop.exe` est ouverte pendant la validation, la fermer proprement avant de vérifier `pnpm check` (optionnel si déjà vert) puis commiter proprement en 1 ou 2 commits atomiques :
   - Commit A (UI) : `feat(ui-v2): hide Tabstrip conditionally on browser screen` (`Tabstrip.svelte` + `resources/ui-v2/dist/`).
   - Commit B (Docs) : `docs(browser-ux): add Cloud/Local architecture review and B0-B4 master plan` (`docs/architecture-review/*`, `docs/browser-ux-evolution/*`, `docs/INDEX.md`).
3. Vérifier que `git status` est propre avant de passer à l'Étape 2.

---

## 2. Étape 2 — Captures Baseline Réelles (WebView2 + CEF)

Capturer l'état actuel réel du Navigateur (avec le `Tabstrip` désormais retiré) en enregistrant pour chaque capture :
- Dimensions viewport CSS exactes, `window.devicePixelRatio`, facteur DPI Windows et thème (`light` / `dark`).
- Tailles cibles obligatoires :
  1. **`1360 × 860`** (taille d'ouverture standard, `src/ui_v2/mod.rs:132`) — thèmes **Clair** et **Sombre**.
  2. **`980 × 680`** (largeur minimale fenêtre, `src/ui_v2/mod.rs:133`) — thèmes **Clair** et **Sombre**.
- États à capturer et comparer 1:1 avec le code actuel (`Titlebar.svelte`, `NavigatorWorkspace.svelte`, `NavigatorRail.svelte`) :
  1. **Navigation normale** (rail étendu `224 px`, 3+ onglets ouverts).
  2. **Mode compact `48 px`** (rail replié).
  3. **Onglet Favoris** dans le rail.
  4. **Page authentification / 2FA** (si observable, sinon état documenté depuis le code et marqué *non observé en live*).
  5. **État mode capture / bannière transitoire / erreur** (si non déclenchable avant le Lot B1, documenter explicitement le motif — bugs `media_helpers.rs:2034` et `flow_browser.rs:1869` — et ne pas inventer de capture factice).

Enregistrer les captures baseline dans :
`design/native-desktop-mockups/browser-ux-2026-12-26/baseline/`

---

## 3. Étape 3 — Maquettes Déterministes de la Cible (Lot B2 + Projection B3)

Créer un dossier dédié :
`design/native-desktop-mockups/browser-ux-2026-12-26/`

Produire des **images PNG déterministes** (rendues via HTML/CSS fidèle aux vrais tokens `tokens.css` + capture headless Chromium/Playwright aux dimensions exactes `1360×860` et `980×680`, **pas** d'image générative susceptible de corrompre les libellés français) couvrant au minimum ces **5 vues** :

1. **`01-navigation-light-1360x860.png`** (et variante `dark`) :
   - Barre de titre `40 px` unique : gauche (`Sidebar`, `Menu`, `Recherche`, capsule `Chaîne`, capsule `Projet`), centre ramené à `96 px` (`< Studio`), droite avant icônes système (`Médias 2`, `Capturer des médias`, icônes Tâches & Globe actif, contrôles fenêtre). **Zero `navigator-toolbar` de `38 px`.**
   - Rail gauche `224 px` : rangée fine 4 raccourcis icônes (`Flow`, `Wiki`, `Pixabay`, `YouTube`) + bouton **Replier** en haut à droite ; liste d'onglets `32 px` avec favicons (projection Lot B3 annotée) et initiales en repli, bouton `×` visible sur l'onglet survolé/actif ; bouton `+ Nouvel onglet` sous la liste ; pied de rail 1 ligne `● Principal · Tous (3) ▴` + bouton `Favoris`.
   - Marge périphérique extérieure symétrique `12 px` CSS respectée.
2. **`02-sessions-drawer-light-1360x860.png`** :
   - Même cadre, avec le pied de rail cliqué ouvrant la vue **Sessions** strictement **à l'intérieur des `224 px`** du rail (liste des sessions avec pastilles colorées, compteur d'onglets, bouton `+ Nouvelle session`, actions renommer/supprimer, retour par sélection ou `Échap`) — zéro débordement sur le viewport CEF.
3. **`03-compact-rail-48px-1360x860.png`** :
   - Rail replié `48 px` : bouton déplier en haut, onglets empilés avec indicateur actif net, `+`, puis 1 seule pastille de session active en bas.
4. **`04-capture-mode-1360x860-and-980x680.png`** (deux images : `1360×860` et `980×680`) :
   - Preuve visuelle que la barre de titre **ne déborde pas** en mode capture (`Médias 2`, `● Capture · 3 sélectionnés` à `1360 px` / `● 3` sous `1020 px`, `Importer (3)`, `×`) sans écraser `< Studio` ni le nom de projet, et avec le bandeau d'information discret pour la 1ʳᵉ bascule CEF si applicable.
5. **`05-dock-mode-workpanel.png`** :
   - Preuve que le mode `dock` dans `WorkPanel` conserve sa barre de `38 px` (`Médias`, `Sessions et onglets`, `Capturer des médias`) sans régression sur `.dock-scrim` / `.dock-rail`.

---

## 4. Étape 4 — Spécification Complète `README.md` & Double Revue Obligatoire

Comme `.gitignore:210` ignore les fichiers PNG sous `design/native-desktop-mockups/`, rédiger une spécification exhaustive et autonome dans :
`design/native-desktop-mockups/browser-ux-2026-12-26/README.md`

Contenu obligatoire du `README.md` :
1. **Métadonnées :** dimensions CSS, DPR, DPI Windows, thèmes, liste exacte des fichiers baseline et maquettes.
2. **Tableau Comparaison Code ↔ Captures Baseline :** chaque contrôle visible mappé à son fichier/ligne Svelte ou Rust, et chaque contrôle absent/inactif expliqué (y compris les 3 commandes cassées corrigées au Lot B1).
3. **Tableau Comparaison Maquettes ↔ Code & Baseline :**
   - Vérification exhaustive des libellés français (zéro libellé corrompu, zéro commande inventée ou silencieusement supprimée).
   - Séparation explicite entre : (a) **comportement existant préservé**, (b) **rebranchement Lot B1**, (c) **évolution UI Lot B2**, et (d) **projection Lot B3 (favicons natifs CEF / `Ctrl+T`)**.
4. **Critique Structurée (grille `references/critique-and-evaluation.md`) :** Tâche, Hiérarchie, Lisibilité, Composition (`12 px` symétriques), Densité, Choix en étroit (`980 px`), États, Accessibilité (contrastes `tokens.css`, cibles `>= 24×24 px`, focus clavier), Motion (suppression `transition: width 160ms`).
5. **Mise à jour ciblée** de la section Navigateur de `native/track-content-desktop/docs/interface-ui-ux-reference.md` uniquement si une divergence factuelle documentée y est corrigée (sinon noter l'écart dans le rapport pour le mettre à jour à la clôture du Lot B2).

---

## 5. Rapport de Clôture (`LOT-B0-REPORT.md`)

Écrire `native/track-content-desktop/docs/browser-ux-evolution/LOT-B0-REPORT.md` (<= 10 Ko) contenant :
- Hash des commits d'hygiène créés à l'Étape 1 + `git status` final.
- Liste exacte des captures baseline et maquettes PNG générées (chemins + dimensions CSS/PNG).
- Synthèse de la double comparaison (Code ↔ Baseline, Maquettes ↔ Code/Baseline) et des éventuels points à ajuster.
- Confirmation explicite qu'**aucun fichier de code source n'a été modifié** et que le **Lot B0 attend la validation visuelle de l'utilisateur avant le lancement du Lot B1**.
