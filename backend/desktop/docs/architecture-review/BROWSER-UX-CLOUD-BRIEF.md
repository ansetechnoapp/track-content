# Brief UX Cloud -> Agent Local — Refonte de l'écran Navigateur intégré

- **Date :** 2026-12-25
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `9a5763b2` + correctif local `Tabstrip.svelte` (`tc_v1.195.2`, masquage conditionnel `{#if !hidden}` sur `app.isStudio || app.isBrowser`)
- **Mode demandé à l'agent local :** **LECTURE SEULE + AVIS CRITIQUE** (aucune modification de code source, aucun build `pnpm`/`cargo`, aucun commit Git — seul fichier à créer : `native/track-content-desktop/docs/architecture-review/BROWSER-UX-LOCAL-OPINION.md`).

---

## 0. Objectif de cette consultation

L'utilisateur a déjà validé le retrait du bandeau d'onglets (`Tabstrip`) sur l'écran **Navigateur** et souhaite maintenant améliorer l'ergonomie globale du Navigateur intégré en s'inspirant de deux références visuelles :
1. **Un navigateur moderne à onglets verticaux épurés** : barre haute très fine (2 niveaux maximum), colonne gauche dédiée presque entièrement aux onglets ouverts avec vrais favicons, bouton d'épinglage/repli en haut à droite du rail, `+ Nouvel onglet (Ctrl+T)` en pied de liste.
2. **Un rail compact auto-repliable avec sélecteur de sessions en pied de rail** : barre d'icônes étroite quand repliée, et bloc `Sessions` remplacé par une seule ligne cliquable en bas du rail qui bascule sur la liste des sessions à la demande.

L'utilisateur est globalement d'accord avec la proposition Cloud ci-dessous, mais veut **ton avis indépendant, franc et ancré dans le code réel** (UI v2 + hôte Rust Win32 + `browser-runtime` CEF) avant toute maquette ou implémentation. Tu as le droit — et le devoir — de **contredire le Cloud** si un point comporte un angle mort, une meilleure solution technique, ou un risque de régression.

---

## 1. État vérifié des fichiers concernés (pré-audit Cloud)

| Fichier | Taille vérifiée | Lignes | Rôle actuel |
| :--- | ---: | ---: | :--- |
| `native/track-content-desktop/resources/ui-v2/src/components/Titlebar.svelte` | 25 062 o | 710 | Barre de titre 40 px ; sur `app.isBrowser`, la zone entre `< Studio` et les icônes de droite est largement vide (~400 px). |
| `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` | 17 990 o | 498 | Gère `mode = 'screen' | 'dock'`, la barre `navigator-toolbar` (38 px : `Médias`, `Capturer des médias`, état capture/import, `Détacher (2FA)`), les bannières transitoires et la synchro du `viewportSlot` CEF. |
| `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorRail.svelte` | 20 055 o | 577 | Rail Zen `224 px` / `48 px` : 4 tuiles `ESSENTIALS`, contrôle segmenté `Onglets | Favoris`, liste `OUVERTS` avec pastilles lettre (`tabInitial`), bloc `SESSIONS +` fixé en bas (~180–200 px), bouton `<` en bas à droite. |
| `native/track-content-desktop/resources/ui-v2/src/styles/navigator-workspace.css` | 18 649 o | 963 | Styles 100 % `tokens.css` du rail, de `navigator-toolbar`, du slot CEF et du mode dock. |
| `native/track-content-desktop/resources/ui-v2/src/lib/browser.svelte.ts` | — | — | Store `BrowserStore`, `railTab`, `overlayOccluding`, `syncViewport`, `selectSession`, `openUrl`. |
| `native/track-content-desktop/src/ui_v2/mod.rs` | — | — | Synchronise `sites_slot` et `sites_workspace.sync_browser(...)` selon `browser_viewport_request` et `overlay_occluding`. |
| `native/track-content-desktop/docs/studio-polish-ux6/LOT-UX6-1-SPEC.md` | 13 865 o | 141 | Spec UX précédente du navigateur Zen. |
| `native/track-content-desktop/docs/interface-ui-ux-reference.md` | 799 218 o | 3 222 | Inventaire UI/UX canonique. |

---

## 2. Contrainte technique majeure relevée côté Cloud (Win32 / CEF)

Dans la vidéo de référence de l'utilisateur, le rail replié s'ouvre **en survol au-dessus de la page web** et le menu `Sessions` flotte **par-dessus le contenu**.

**Raison pour laquelle le Cloud déconseille ce comportement tel quel :**
- Le contenu web est rendu dans une fenêtre enfant Win32 native **CEF** (`sites_slot` dans `src/ui_v2/mod.rs`) qui passe au-dessus du DOM WebView2 sauf découpe / masquage explicite.
- Tout panneau HTML WebView2 qui déborde sur le viewport CEF impose `overlayOccluding = true`, ce qui **masque la page web entière** dès que la souris frôle le bord gauche ou ouvre un menu flottant.
- Une animation de largeur fluide (`transition: width 160ms`) déclenchée au survol provoquerait en plus des redimensionnements répétés du viewport CEF (`ResizeObserver` -> `browser.viewport.sync`) et des reflows saccadés de la page web.

**Position Cloud :** garder 100 % de la lisibilité des références, mais avec un **rail ancré à bascule instantanée (`48 px` <-> `224 px`) déclenchée au clic / raccourci** et un **tiroir Sessions / Favoris qui reste strictement à l'intérieur des `224 px` du rail** (comme l'accordéon `.zen-tab-drawer` actuel), pour garantir zéro chevauchement CEF et zéro clignotement.

---

## 3. Proposition Cloud en 5 points (avec justifications)

### Point 1 — Supprimer la barre `navigator-toolbar` (`38 px`) en mode plein écran (`mode === 'screen'`)
- **Proposition :** déplacer les actions métier du navigateur (`Médias N`, `Capturer des médias`, état actif `Capture · N sélectionnés` + `Importer` + `×`, `Détacher (2FA)` / `Ré-ancrer`) directement dans la zone libre à droite de `Titlebar.svelte` lorsque `app.isBrowser` est actif (un composant dédié compact ex. `TitlebarBrowserActions.svelte` pour garder `Titlebar.svelte` propre et modulaire).
- **Raison :** libère `38 px` verticaux supplémentaires (+`32 px` déjà gagnés via `Tabstrip` = **+70 px** de hauteur utile pour la page web), supprime la double barre au-dessus de l'omnibox CEF et exploite l'espace gris vide de la barre de titre.
- **Point d'attention :** conserver la barre `navigator-toolbar` (ou une version minimale) lorsque `NavigatorWorkspace` est monté en `mode === 'dock'` dans le `WorkPanel`.

### Point 2 — Remplacer le bloc permanent `SESSIONS` en bas du rail par un sélecteur compact sur 1 ligne
- **Proposition :** remplacer la zone fixe `SESSIONS +` (~180–200 px) en pied de `NavigatorRail.svelte` par une seule barre compacte : `● Principal · Tous (3) ▴` + icône **Favoris** (avec compteur optionnel).
- **Comportement :** un clic sur la barre Session fait basculer le corps du rail (strictement dans les `224 px`) sur la vue **Sessions** (liste complète avec compteur d'onglets par session, créer, renommer, supprimer avec confirmation) ; choisir une session ramène immédiatement sur la liste d'onglets. Même principe pour **Favoris**.
- **Raison :** rend ~80 % de la hauteur du rail aux onglets ouverts, sans casser l'isolation CEF.

### Point 3 — Afficher de vrais favicons à la place des pastilles lettre (`F`, `G`, `G`)
- **Proposition :** remplacer `tabInitial(page)` dans `.zen-tab-badge` (et en mode compact `48 px`) par le vrai favicon du site, avec repli propre sur l'initiale colorée si indisponible ou hors-ligne.
- **Raison :** distingue immédiatement deux onglets Google, Flow, Wikimedia, Pixabay ou YouTube — indispensable surtout quand le rail est replié à `48 px`.
- **Arbitrage à faire avec l'agent local :** vaut-il mieux exposer un vrai `faviconUrl` / icône cachée localement depuis `browser-runtime` (CEF) jusqu'à `BrowserPage`, ou utiliser un résolveur côté UI v2 (avec ses limites CSP / offline / pages authentifiées) ?

### Point 4 — Épurer le haut du rail + vrai bouton Épingler / Replier en haut
- **Proposition :**
  1. Remonter le contrôle replier/déplier (`<` actuellement perdu en bas à droite du rail) en haut à droite du rail avec une icône claire type panneau/épingle.
  2. Compacter les 4 raccourcis `ESSENTIALS` (`Flow`, `Wiki`, `Pixabay`, `YouTube`) sur une rangée fine d'icônes (`28–30 px` avec infobulle), et supprimer le sélecteur segmenté `Onglets | Favoris` dès lors que `Favoris` bascule dans la barre de pied de rail.
  3. Placer un bouton clair **`+ Nouvel onglet`** (avec hint `Ctrl+T` si supporté de façon fiable) directement sous la liste des onglets ou en pied de liste.
- **Raison :** réduit le bruit visuel en haut du rail et aligne la lecture verticale sur le modèle naturel (accès rapides -> onglets -> nouvel onglet -> session/favoris).

### Point 5 — Rendre le mode compact `48 px` réellement exploitable au quotidien
- **Proposition :** en mode `collapsed` (`48 px`), afficher : bouton déplier en haut, favicons empilés des onglets ouverts avec indicateur actif clair, bouton `+`, puis pastille de la session active en bas (qui ouvre le rail sur le sélecteur de sessions au clic).
- **Raison :** offre le confort quasi plein écran de la vidéo de référence tout en restant 100 % stable avec le HWND CEF.

---

## 4. Les 6 Questions Précises pour ton Avis Local

Inspecte le code source réel (UI v2, `src/ui_v2/`, `src/ui_bridge/handlers/browser*`, `browser-runtime/src/`) sans rien modifier, puis donne ton avis franc sur ces 6 points :

1. **Verdict global sur les 5 points Cloud :** sur quels points es-tu d'accord, quels points modifierais-tu, et quels angles morts ou régressions potentielles le Cloud a-t-il ratés ?
2. **Fusion `navigator-toolbar` -> `Titlebar.svelte` :**
   - Comment gères-tu proprement le partage d'état entre `Titlebar` et `NavigatorWorkspace` (notamment `openMediaOrProject`, `activeProjectId`, `projectMediaCount`, `captureModeActive`, `selectedCount`, `pendingImport`, `activePage.detached` / `isAuthPage`) sans créer de couplage fragile ni alourdir `Titlebar.svelte` ?
   - Que se passe-t-il en largeur moyenne/compacte (`@media (max-width: 1520px / 1420px / 1340px / 1080px)` dans `Titlebar.svelte` et `shell.css`) quand `captureModeActive` affiche la pilule + `Importer (N)` + `×` ?
   - Confirmes-tu que `mode === 'dock'` dans `WorkPanel` doit garder sa propre mini-barre ?
3. **Contrainte Win32 / CEF (`sites_slot`, `bounds.occlusion`, `overlay_occluding`) :**
   - En inspectant `src/ui_v2/mod.rs`, `src/sites/` et `browser-runtime/src/native_viewport.rs`, confirmes-tu le verdict du Cloud (rail ancré au clic + tiroir interne `224 px`), OU existe-t-il une manière réellement fluide et sans clignotement d'avoir un survol / menu flottant par-dessus CEF ?
   - Est-ce que `transition: width 160ms` sur `.navigator-rail` crée déjà aujourd'hui des saccades CEF qu'il faudrait supprimer (passage instantané) ou au contraire faut-il le garder ?
4. **Favicons — Meilleure architecture réelle :**
   - `browser-runtime/src/` expose-t-il déjà (ou peut-il exposer simplement via les callbacks CEF `OnFaviconURLChange` / `DownloadImage` ou CDP) un vrai favicon local/URL par onglet ?
   - Entre (A) **favicon natif CEF** dans `BrowserPage`, (B) **icône locale par domaine connu + fallback initiale** côté Svelte, ou (C) **hybride** : que recommandes-tu et quel est le coût réel en fichiers/tests ?
5. **Raccourcis clavier (`Ctrl+T`, `Ctrl+W`, bascule rail) avec le focus dans CEF :**
   - Quand l'utilisateur clique dans la page web CEF, les raccourcis comme `Ctrl+T` sont-ils interceptés par CEF, remontés au hôte Rust, ou perdus pour WebView2 ? Peut-on afficher `Ctrl+T` honnêtement dans le bouton `+ Nouvel onglet`, ou faut-il d'abord câbler un pont côté `browser-runtime` / Rust ?
6. **Découpage & plan d'implémentation recommandé :**
   - Si l'utilisateur valide après ton avis, quel découpage exact proposes-tu (1 lot UI v2 pur vs 2 lots : Lot 1 UI v2 shell/rail + Lot 2 favicons/raccourcis CEF), quels fichiers exacts modifier/créer (en respectant `< 45 Ko` UI v2 et `< 200 Ko` Rust), et comment appliquer la règle maquette + revue visuelle du skill `native-ui-ux-motion` ?

---

## 5. Contrat de Rapport de Retour (pour lecture via Auto-Bridge v3)

Écris ton avis dans :
`native/track-content-desktop/docs/architecture-review/BROWSER-UX-LOCAL-OPINION.md`

Contraintes de format :
- **Taille cible :** entre **5 Ko et 16 Ko** (dense, concret, zéro remplissage).
- **Preuves factuelles obligatoires :** cite les fichiers, fonctions, structs, gestionnaires RPC/CEF et lignes exactes vérifiés dans le dépôt.
- **Structure attendue :**
  1. `## 0. Verdict global franc (Accord / Désaccord avec le Cloud)`
  2. `## 1. Analyse de la fusion navigator-toolbar -> Titlebar (dont responsive & mode dock)`
  3. `## 2. Contrainte Win32 / CEF (rail ancré vs survol, transition width, tiroir interne)`
  4. `## 3. Favicons (CEF natif vs UI v2 vs hybride)`
  5. `## 4. Raccourcis clavier avec focus CEF`
  6. `## 5. Proposition d'ergonomie consolidée & angles morts corrigés`
  7. `## 6. Plan d'implémentation recommandé (lots, fichiers, tailles, risques)`
- **Interdictions strictes :** ne modifie aucun fichier de code source, ne touche à aucun fichier protégé, ne lance aucun `pnpm`/`cargo` build ou test, et ne fais aucun `git commit`.
