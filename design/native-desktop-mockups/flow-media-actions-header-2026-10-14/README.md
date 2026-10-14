# Actions médias Flow dans le bandeau — 14 octobre 2026

**Demande :** déplacer **Sélectionner les médias** et **Importer (N)** vers le coin supérieur droit du bandeau du navigateur, juste avant **Favoris** et **Ouvrir**. Garder leur ordre, leur état activé/désactivé, leurs infobulles et leurs actions actuels.

![Concept du bandeau avec le contexte Flow et les deux actions déplacés](flow-media-actions-header-concept.png)

## Référence et limites

- `baseline-user.png` est la capture jointe à la demande, 1919 × 1025, SHA-256 `CA0C5EB526F36AE717EA1600E12EB3BCF195AB9EE2948A952A3D350B7B9973CF`. Elle montre les deux boutons dans la carte FLOW et les flèches de repérage.
- `agent-control status` n’a trouvé aucune fenêtre Desktop ouverte pendant cette revue; l’empreinte du binaire ayant produit la capture reste inconnue.
- Le code présent dans l’arbre de travail contient déjà une variante large qui place le contexte de projet Flow dans le bandeau à partir de `BROWSER_FLOW_CONTEXT_INLINE_WIDTH`. La capture utilisateur précède cette variante. Le concept ci-dessus illustre le déplacement demandé et ne prétend pas être une capture de la build courante.
- Le concept généré depuis la maquette du contexte Flow conserve les libellés visibles et l’état désactivé, enlève la carte média, puis place une seule fois chaque bouton avant Favoris/Ouvrir. Le recadrage final fait 2170 × 375; l’image source avec bandes noires est conservée dans `imagegen-output-with-letterbox.png`. Il sert de repère de composition, pas de preuve de pixels ou de comportement.
- `flow-media-actions-header-baseline-concept.png` conserve l’exploration initiale depuis la capture utilisateur, avant l’alignement avec la variante de contexte Flow déjà présente dans le code.
- `composite-rejected-exploration.png` conserve une tentative déterministe rejetée, avec de petits artefacts de retouche. Ne pas l’utiliser comme référence d’implémentation.

## Spécification

- Sur les docks larges où le contexte Flow est déjà aligné dans le bandeau, afficher le groupe média à droite du contexte et à gauche de **Favoris** puis **Ouvrir**. Centrer les petits boutons verticalement dans la rangée.
- Garder l’ordre gauche-droite **Sélectionner les médias**, **Importer (N)**.
- Réutiliser les contrôles Flow existants afin de préserver les gardes du projet, la sélection, l’import, les infobulles et l’apparence désactivée. Ne pas créer une seconde copie dans la carte.
- Dans les docks compacts, conserver la carte Flow et ses boutons à leur emplacement actuel pour éviter le débordement de la rangée.
- Ne changer ni la navigation Chromium, ni le contenu de la page, ni le contexte projet déjà présent dans le code.

## Comparaison code–capture et revue du concept

Le propriétaire de l’en-tête est `Workspace::browser_panel_header_ui` dans `native/track-content-desktop/src/sites.rs`; `browser_header_actions_ui` compose les contrôles à droite. Les boutons et leurs gardes restent dans `FlowBrowser::media_buttons_ui` / `media_toolbar_buttons_ui` dans `native/track-content-desktop/src/sites/flow_browser/ui.rs`. La carte compacte reste le repli sous le seuil de contexte inline.

La capture utilisateur et le code de départ concordent sur le texte, la carte FLOW, les boutons et leur état désactivé. Le code de travail comprend ensuite la disposition du contexte Flow dans le bandeau, déjà documentée dans `flow-project-header-inline-2026-10-14/README.md`; le concept final reprend cette structure puis applique le déplacement demandé. La build source reste à vérifier visuellement après compilation.

## Revue après implémentation

L’audit confirme que la disposition large réutilise les deux boutons Flow existants, les affiche une seule fois avant **Favoris / Ouvrir** et retire leur carte sur cette disposition. Sous le seuil de 1400 points, la carte compacte garde le contexte projet et les deux boutons.

La compilation a d’abord révélé deux conflits d’emprunt dans `sync_session` : `set_status` empruntait `self` pendant qu’une session navigateur restait empruntée. Les branches concernées mettent maintenant à jour `status` et `error_feedback` directement, en conservant l’effet de `set_status`. `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit ensuite; il reste des avertissements de variables inutilisées et de code mort hors de cette correction. Les contrôles `rustfmt --check` ciblés et `git diff --check` ciblé passent. Aucun test additionnel n’a été lancé pour cette demande.

Le build `gui-diagnostics` courant a réussi avec le binaire SHA-256 `e98c63bb7751091e142816c8f6b5e34115eb82c9bd7f1a0382fb080aaebad02a`. La capture [du dock compact à 1280 × 820](post-build-e98c63b/sites-flow-compact-dock-1280x820.png), produite avec un profil isolé et sans projet métier, confirme que la carte et ses deux commandes désactivées restent ensemble (PNG SHA-256 `25510C292C4832A8D57C22E381D46EA775FEDF4060946A4A0B86FD2AB64181BA`). La surface de diagnostic n’expose que ce dock compact; la disposition large est vérifiée dans le code et illustrée par le concept, sans prétendre disposer d’une capture runtime de cette branche.
