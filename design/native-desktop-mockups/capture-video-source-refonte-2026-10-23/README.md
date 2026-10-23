# Captures vidéo — réorganisation implémentée et preuve visuelle avant/après

**État :** réorganisation implémentée et vérifiée sur le bundle Desktop reconstruit. Les maquettes pré-code restent archivées comme référence.

## Maquettes pré-code

Les deux « avant » sont des captures live du bundle publié le 23 octobre, prises sur le même projet et le même écran à 1280 × 820. Le panneau droit a été masqué avec `Ctrl+J` pour la première capture, puis réaffiché pour la seconde. Les deux « après » sont des maquettes déterministes posées sur ces mêmes captures : elles montrent la réorganisation proposée, pas un binaire déjà modifié.

### Panneau droit masqué

**Avant — capture live :**

![Avant, panneau droit masqué](before-panel-hidden-live-1280x820.png)

**Après — proposition :**

![Après, panneau droit masqué](after-proposal-panel-hidden-1280x820.png)

### Panneau droit visible

**Avant — capture live :**

![Avant, panneau droit visible](before-panel-visible-live-1280x820.png)

**Après — proposition :**

![Après, panneau droit visible](after-proposal-panel-visible-1280x820.png)

## Preuve live après implémentation

Ces deux images sont des captures du framebuffer natif du bundle final, à 1280 × 820. Elles montrent le même projet et brouillon que les captures avant. `Ctrl+J` masque puis réaffiche le panneau droit dans la session finale.

### Panneau droit masqué — après

![Après implémentation, panneau droit masqué](implementation-proof/after-panel-hidden-live-1280x820.png)

### Panneau droit visible — après

![Après implémentation, panneau droit visible](implementation-proof/after-panel-visible-live-1280x820.png)

## Changements appliqués, précisément

1. **Réunir les trois parties principales dans une seule surface de travail.** Source, réglages et lancement restent des groupes distincts, numérotés `01`, `02`, `03`, avec séparateurs. À 1204 px de contenu, ils occupent trois colonnes; à 420 px, ils s’empilent dans le même cadre.
2. **Déplacer l’erreur et son action près du titre.** `Le pont des scripts agents ne répond plus.` devient un bandeau de statut en haut; `Actualiser l’historique` reste disponible à côté.
3. **Rassembler les outils dans un seul bloc de soutien.** `Vérifier les outils vidéo` et `Ouvrir le préflight vidéo` sont regroupés avec `video.tools-check` et `video.preflight`. Le bloc garde deux groupes identifiés et s’adapte à la largeur du contenu.
4. **Conserver le contenu métier et les états actuels.** Le projet et son brouillon, `Intervalle régulier`, `2.0` seconde, `6` captures par planche, la case `Confirmer le rendu local` décochée, les deux boutons de lancement désactivés et les libellés d’aide restent les mêmes. La disposition du shell et le panneau droit ne sont pas redessinés.

Le seuil de mise en page appliqué est `900` points de largeur disponible : trois colonnes au-dessus, une seule colonne en dessous. Il reproduit les deux états capturés, avec environ `1204` points panneau masqué et `420` points panneau visible.

## Source et état réellement capturé

- Écran : `Screen::Module`, module `captures`.
- Rendu : `native/track-content-desktop/src/app/capture_ui.rs::captures_module_screen`, routé depuis `src/app/module_router.rs`.
- Projet : **Une minute pour commencer**, identifiant `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`; brouillon `94D1C057-99FA-46FE-BF50-E5D052FBC705`.
- Bundle avant lancé : `a1030a9f76640b50d7f8350f2b5c44b1ee15112d539136210ef3de15fda0b164`, publié le 23 octobre 2026 à 18:47:11 UTC. L’empreinte SHA-256 de l’exécutable est `4f9d0f291d7b1c7ea5f898f8a9f6d0bf1afd8fd6c1fb13783325cd9f1855f1d1`.
- Les valeurs live concordent avec la branche courante : le mode `Intervalle régulier` affiche bien `Secondes entre les captures` et `2.0`; `Captures par planche` vaut `6`. L’ancienne capture qui affichait l’aide du mode scène a été remplacée.
- L’erreur de pont est déjà visible dans l’application; l’implémentation la repositionne sans la masquer. Le panneau droit conserve le shell et son contenu de session.

Les fichiers `after-proposal-*.png` sont les maquettes déterministes rendues par [`generate-mockups.mjs`](generate-mockups.mjs); ils restent la référence du projet visuel initial. Les fichiers dans `implementation-proof/` sont les captures live du binaire reconstruit.

## Build et revue live

- Bundle après : `2a3eb3faf3780c90e26c6e2a3b54b70e5fdba407a749f19730fa28f7d0abd23d`, compilé le 23 octobre 2026 à 19:32:21 UTC avec les diagnostics GUI.
- SHA-256 de l’exécutable : `a8476290f4524f94e2494b71db412348edd8fa0887a8d2d11760562df1a78984`.
- Le builder `Build-AgentUpdate.mjs --diagnostics` a compilé et publié le bundle. Le binaire final a été lancé puis capturé avec le panneau masqué et visible. Aucun test automatisé n’a été exécuté.
- Les captures natives valident la composition egui et les largeurs du dock; les pixels de la fenêtre enfant CEF sont exclus du snapshot natif. En mode panneau visible, les actions Lancement restent visibles; le bloc de soutien se consulte en faisant défiler la zone centrale.

## Empreintes des images

| Fichier | SHA-256 |
|---|---|
| `before-panel-hidden-live-1280x820.png` | `5d98d91c5b87a26c0d67d92f515135103c3f6bd3bf5bd070599ce10c449619ed` |
| `after-proposal-panel-hidden-1280x820.png` | `1b591b37b5e4aa50ee84df5870a5b368378e56c886b6a6699a50cfb7c3b3e4cc` |
| `before-panel-visible-live-1280x820.png` | `b121259ce7295cc09b1652280c26cfe808c7bf1420b13e5c2151d8cb88925175` |
| `after-proposal-panel-visible-1280x820.png` | `1892db97609c59b48f7cada7c6de6edaf6a274496a7669d0c764023c94811d2d` |
| `implementation-proof/after-panel-hidden-live-1280x820.png` | `c7e447e54661698f1f10c81b84fb87b5544b4b6089c495be2d29ba548c0fe461` |
| `implementation-proof/after-panel-visible-live-1280x820.png` | `065a59e4b60c6e5e918a65ab8620fba5dd97b8181c4af70b3400bbbc20d4c219` |
