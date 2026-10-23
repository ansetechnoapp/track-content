# Preuve native — Sites et médias — 23 octobre 2026

## Comparaison à viewport identique

Le panneau droit est montré dans la première paire et masqué dans la seconde. Les quatre images sont des captures du framebuffer egui du logiciel natif, prises à `1280 × 820` points.

| Panneau affiché | Avant | Après — binaire natif |
|---|---|---|
| Capture | ![Avant, panneau affiché](before-shown-1280x820.png) | ![Après, panneau affiché](after-live-shown-1280x820.png) |

| Panneau masqué | Avant | Après — binaire natif |
|---|---|---|
| Capture | ![Avant, panneau masqué](before-hidden-1280x820.png) | ![Après, panneau masqué](after-live-hidden-1280x820.png) |

## Contrôle responsive au minimum de fenêtre

À `980 × 680` points — taille minimale de la fenêtre — la capture montre le panneau ouvert puis masqué. Quand la largeur Sites disponible tombe sous `700` points, les trois cartes s’empilent; quand le panneau est masqué, elles retrouvent deux colonnes.

| État du panneau | Capture native après |
|---|---|
| Affiché — contenu empilé | ![980×680, panneau affiché](after-live-shown-980x680.png) |
| Masqué — deux colonnes | ![980×680, panneau masqué](after-live-hidden-980x680.png) |

## Changements livrés

1. **Recherche** devient une bande pleine largeur en haut de la zone Sites.
2. **Favoris et Tâches** se placent côte à côte dès `700` points disponibles; Favoris reçoit `38 %` de la rangée, jusqu’à `360` points.
3. **Sous `700` points**, Recherche, Favoris et Tâches s’empilent. Dans Favoris, les actions passent sous le titre et reviennent à la ligne si nécessaire sous `520` points.
4. **Panneau droit** utilise une largeur par défaut propre à Sites de `390` points, sauvegardée séparément des préférences des autres écrans. Sa largeur minimale se borne à l’espace disponible; masquer le panneau rend immédiatement sa place au contenu.
5. **Diagnostics Sites** configurent et rapportent cette largeur dédiée. La bascule existante `Ctrl+J` reste la commande pour afficher ou masquer le panneau.

Les données et actions observées restent présentes : fournisseur, favoris, tâches, résultats et téléchargements. Les modifications portent sur la disposition et sa persistance.

## Build et intégrité des captures

- Bundle natif : `2bb00a1a77ec82c7a3a2fa31ce523c7613e0003f1d5dd81022d44e707cae4`.
- Exécutable publié : `native/track-content-desktop/target/agent-updates/2bb00a1a77ec82c7a3a2fa31ce523c7613e0003f1d5dd81022d44e707cae4/track-content-desktop.exe`.
- SHA-256 de l’exécutable : `fecd91bf1c44bf91e2b9a72cca3e5191d2750432575549eeb245b226610cb079`.
- Publication réussie le `2026-10-23T04:04:37.435Z`; runtime CEF `154.0.34`, identité vérifiée par l’application.
- Les captures avant viennent de la même session de projet, avec le build d’origine documenté dans le README. Les captures après sont issues du bundle ci-dessus, dans la même session utilisateur, avec le projet **Une minute pour commencer**.
- SHA-256 après — affiché, `1280 × 820` : `3176f6e7db599010bd10f8f587b3ec457a6e31c8841d8efec44497ca2121675b`.
- SHA-256 après — masqué, `1280 × 820` : `02f1f3cbad3172da65d86e3ee497289646076e9a4e8189d292672b8f7f2b1fc0`.
- SHA-256 après — affiché, `980 × 680` : `7724341107da83ec4cba99c0dd7ae383fef3f0bcb9590edc1730628dec2a8253`.
- SHA-256 après — masqué, `980 × 680` : `d7c5327869412d849861a763bfde03909aa40473dd349021bb9589949f38aa9d`.

Après ces quatre captures, un bundle plus récent a remplacé `latest.json` : `d147ed025875dc7727889b156dc0024f9dda9327d1d993706143276cc7f3ca60`, publié le `2026-10-23T17:41:16.462Z` depuis le même arbre source. Une capture live Sites, panneau masqué, à `1280 × 820` confirme que la composition est toujours présente dans ce bundle : [PNG](after-live-latest-hidden-1280x820.png), SHA-256 `af8249b71f20a2a2952d7f70116a97c2fe07e47b89ba13bd732753a4aff3b508`. Elle contient un message transitoire de fermeture du profil CEF; le bouton natif **Réessayer** a ensuite relancé le runtime, qui est revenu à `running` avec son identité CEF `154.0.34` vérifiée.

`agent-control snapshot` documente la portée `egui_framebuffer`; ses images ne contiennent pas les pixels de la fenêtre enfant CEF. Elles prouvent donc la composition egui, les dimensions et l’état du panneau, sans exposer le contenu des onglets restaurés. Le runtime CEF était prêt et actif pendant les captures.

## Audit

`git diff --check`, le formatage Rust ciblé et `cargo metadata --locked --offline --no-deps` ont réussi. Le build natif post-modifications a réussi et a produit le bundle identifié ci-dessus. Aucun test applicatif n’a été lancé.

Un état distinct reste signalé par l’application : `Le pont des scripts agents est arrêté.` Le runtime CEF a récupéré par la commande native **Réessayer**; navigation Sites, bascule du panneau et captures ont répondu. Le pont de scripts est un moteur général de l’application, séparé de la disposition Sites; il reste à diagnostiquer et n’est pas présenté comme corrigé.
