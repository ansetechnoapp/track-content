# Motion Studio — refonte responsive implémentée et preuve visuelle — 23 octobre 2026

La refonte est maintenant **appliquée au code natif**, compilée dans le bundle `704225ad…`, puis capturée en direct avec le même projet, brouillon, écran vide et format `9:16`. Les comparatifs ci-dessous montrent les états avant/après avec le dock droit masqué puis affiché.

## Comparaisons visuelles

### Panneau droit masqué

![Capture native avant et après — panneau droit masqué](comparison-panel-hidden-live.png)

### Panneau droit affiché

![Capture native avant et après — panneau droit affiché](comparison-panel-visible-live.png)

Les captures sources pleine résolution sont disponibles séparément : [avant, dock masqué](implementation/before-panel-hidden-live.png), [après, dock masqué](implementation/after-panel-hidden-live.png), [avant, dock affiché](implementation/before-panel-visible-live.png) et [après, dock affiché](implementation/after-panel-visible-live.png). Les empreintes et le contexte des captures figurent dans [capture-metadata.json](implementation/capture-metadata.json).

## Écran et preuves examinés

- Route native `module:motion`, propriétaire `motion_module_screen` dans `native/track-content-desktop/src/app/motion_ui.rs`; rendu du canevas dans `native/track-content-desktop/src/app.rs`.
- Avant : bundle `7bc32260783c2b74926e21f56a8f9e4faf40768d30d1a90838ef7326ff144654`. Après : bundle `704225ad34affc6cc1c4bd817852629646b28f1dd732db2e27094d22132e5290`; SHA-256 exécutable `3674eaf5877414d8b8a13e18fcbb392a2a84d9bc6cec7661c15a72c3d7183636`.
- Les quatre vues gardent le viewport `1280 × 820`, le projet **Une minute pour commencer** (`projet-3f424433-6d23-4ac7-8b78-56d34be295d7`), le brouillon `94D1C057-99FA-46FE-BF50-E5D052FBC705`, l’éditeur de séquence vide, `Montage · 0` et le format `9:16`.
- Les snapshots avant/après sont des captures réelles `agent-control` du framebuffer egui. Les captures montrent le même shell; seule l’organisation interne Motion change.
- Le snapshot après avec dock affiché montre le dock natif, mais aussi l’avertissement CEF « profil navigateur déjà utilisé » : une autre fenêtre Track Content détenait le profil partagé. Les pixels du WebView2 enfant ne sont pas capturés. Cette vue prouve la largeur et la disposition natives; elle ne prouve pas le chargement du contenu navigateur.
- La capture masquée montre aussi la zone d’actions natives au bas de la page; aucun bloc n’a été supprimé pour faire tenir la nouvelle organisation.

## Changements appliqués

1. **Bibliothèque verticale consultable** : les 53 séquences sont maintenant dans une liste à gauche avec recherche et défilement, au lieu des longues rangées horizontales qui se faisaient couper.
2. **Aperçu responsive au format choisi** : l’aperçu est séparé de la bibliothèque et le cadre vide suit le vrai ratio `9:16` (ainsi que `1:1` et `16:9` lorsque ces formats sont choisis). L’état vide ne fabrique ni scène ni média.
3. **Réglages sous l’aperçu** : le panneau pleine largeur remplace l’inspecteur latéral permanent. Dans l’état vide, il présente une consigne compacte; quand une séquence est sélectionnée, les groupes Contenu et Style se placent côte à côte à partir de `720 pt` et s’empilent en dessous.
4. **Repli à petite largeur** : sous `760 pt` de largeur disponible, la bibliothèque devient le volet repliable **Bibliothèque · 53**, l’aperçu et les réglages s’empilent, et les commandes se répartissent sur des rangées compactes. Cela garde visibles le format, l’import/export et l’action WebM quand le dock est ouvert.
5. **Commandes et capacités conservées** : accès aux 123 templates, preset, vues Éditeur/Montage, sélecteur de format, import/export, état désactivé du rendu WebM dans le brouillon vide, note de capacité et quatre commandes natives restent présents.
6. **Dock indépendant** : le panneau partagé continue de s’afficher/se masquer par son contrôle natif (`Ctrl+J`). Les captures montrent la disposition Motion dans les deux états; la logique de données des actions n’a pas été remplacée.

## Correspondance avec les commandes actuelles

| Libellé ou zone | Fonction conservée |
|---|---|
| `Ouvrir les 123 templates vidéo HyperFrames >` | Ouvre l’écran distinct des templates et charge son brouillon. |
| `Preset pro · Maison 5 s` | Sélectionne `house-5s-pro`, règle le format `9:16`, remplit le montage avec cette séquence et revient à l’éditeur. |
| `Éditeur de séquence` / `Montage · 0` | Change la vue active; le nombre reste celui des séquences réelles dans le montage. |
| `9:16` | Garde le sélecteur de format existant et son catalogue de formats. |
| `Importer une configuration` / `Exporter la configuration` | Garde les flux actuels d’import et d’export asynchrones. |
| `Préparer un rendu WebM…` | Reste désactivé tant que le brouillon vide ne passe pas la validation; demande, préflight puis rendu confirmé restent distincts. |
| `Rechercher une animation` et chaque nom de séquence | Le champ filtre titre, famille et description; choisir un nom garde l’action de sélection actuelle. |
| `Actions natives déjà raccordées` | Conserve `video.motion-template-preflight`, `video.motion-template-render`, `video.overlay-render` et `video.overlay-preview`. |

Les captures avant/après prouvent l’écran vide et la conservation des commandes visibles. Elles ne valident pas visuellement un état avec séquence sélectionnée, import en attente, montage rempli, préflight ou rendu; ces parcours restent ceux du code existant.

## Disposition vérifiée

- Fenêtre de preuve : `1280 × 820`, même projet, brouillon et format dans les quatre captures.
- Dock masqué : bibliothèque verticale d’environ `270 px` à gauche, aperçu dans l’espace principal, réglages et actions en dessous.
- Dock affiché : la zone Motion passe à environ `420 px`; la bibliothèque se replie, les commandes s’enroulent sur plusieurs rangées et l’aperçu reste centré sous celles-ci.
- Le seuil compact de la page est `760 pt`; le panneau de réglages Contenu/Style passe en deux colonnes à partir de `720 pt`.
- Le cadre de l’état vide respecte `9:16`; la peinture active réutilise le ratio correspondant au format sélectionné.

### Différence avec l’ancienne proposition

La maquette v5.12 du 8 octobre reste archivée dans `refonte-2026-10-08/v5.12-motion-canvas/`. L’implémentation actuelle ne reprend pas son inspecteur à droite ni son montage persistant au bas de la page : les réglages restent sous l’aperçu et le montage demeure dans son sélecteur de vue. Le shell et le dock ne sont pas redessinés.

## Contrôle de l’exploration ImageGen

L’exploration ImageGen conservée ci-dessous a été rejetée : elle inventait des contrôles absents de l’état vide. Elle ne sert ni de maquette finale ni de preuve. Les comparatifs « après » de cette page proviennent des captures du bundle natif compilé et ne contiennent aucun pixel généré.

Prompt final de cette exploration :

```text
Use case: ui-mockup
Asset type: Native Windows desktop application redesign study, 16:10 screenshot.
Input image 1: current live Track Content Desktop Motion screen. Preserve its dark top window chrome, light gray-green egui shell, slim left icon rail, and project context. Redesign only the Motion page body.
Primary request: a visibly new Motion Studio empty state with a correct vertical 9:16 preview. On wide content, searchable animation library with 53 items at left. Put scene settings in a full-width lower tray UNDER the preview; never put the inspector at the right. On narrow content, collapse the library column to a single “Bibliothèque · 53” button and center the preview. This is a static design mockup, not a working app.
Composition: entire 1280×820 desktop window, shared right dock closed. Spacious, clear hierarchy, one blank vertical preview frame, no selected animation. Leave realistic margins.
Text, spell exactly: “Motion Studio”, “Une minute pour commencer”, “Bibliothèque · 53”, “Rechercher une animation”, “Éditeur de séquence”, “Montage · 0”, “9:16”, “Aperçu”, “Aucune séquence active”, “Réglages de la séquence”, “Choisissez une animation dans la bibliothèque.”
Style: precise polished native desktop software UI, muted sage-gray surfaces, dark charcoal headings, subtle green selection, crisp aligned controls.
Constraints: retain empty project state; do not invent media, charts, metrics, finished work, or animation thumbnails. No old design with right inspector or bottom montage timeline. No website styling, extra panels, new shell navigation, illegible or duplicated text, or watermark.
```

## Livrables et limites

- `comparison-panel-hidden-live.png` et `comparison-panel-visible-live.png` : planches empilées avant/après, une pour chaque état du dock.
- `implementation/before-panel-*-live.png` et `implementation/after-panel-*-live.png` : captures natives source `1280 × 820`.
- `implementation/capture-metadata.json` : bundle, projet, draft, viewport, limites de capture et empreintes SHA-256.
- Le build `gui-diagnostics` du bundle `704225ad…` a réussi. Aucun test n’a été exécuté.
- Limite de preuve : la vue dock affiché signale que le profil CEF partagé était déjà détenu par une autre fenêtre; le contenu WebView2 n’est pas couvert par le snapshot egui.

