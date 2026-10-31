# Bibliothèque en onglet du panneau script de Texte & audio

**Statut : implémentée, compilée, maquette relue et captures post-build relues.** Cette fiche prolonge [studio-library-tab-2026-10-30](../studio-library-tab-2026-10-30/README.md) : **Bibliothèque** devient un onglet de la vue **Texte & audio**. Une décision ultérieure du 31 octobre retire l’action commune de la barre supérieure dans toutes les vues.

## Demande et résultat visuel

La capture utilisateur du 31 octobre 2026 encadre en rouge le bouton **Bibliothèque** de la barre d’actions supérieure et en jaune l’espace immédiatement après **SCRIPT SOURCE** dans l’en-tête du panneau gauche, avec la consigne de donner au bouton déplacé « l’impression d’un onglet ». Le résultat demandé place **Bibliothèque** dans cette rangée comme second onglet, **SCRIPT SOURCE** devenant l’onglet actif, et retire l’ancien bouton de la barre supérieure tant que la rangée est rendue.

![Maquette déterministe du déplacement de Bibliothèque en onglet du panneau script](mockup/moved-library-tab-text-audio.png)

La maquette est composée à partir de [`baseline/user-reference.png`](baseline/user-reference.png), capture de 1919 × 994 px. Elle efface les deux cadres d’annotation et l’ancien bouton supérieur par échantillonnage du fond de chaque rangée, puis dessine le libellé **Bibliothèque** à l’emplacement du cadre jaune, le soulignement turquoise de l’onglet actif **SCRIPT SOURCE** et le séparateur sous la rangée. Les autres pixels proviennent de la capture originale. Le script [`render-mockup.mjs`](render-mockup.mjs) reproduit le rendu avec Sharp et localise les annotations par balayage de couleur.

## Comparaison capture–code

- La capture montre la vue **Texte & audio** active : panneau gauche **SCRIPT SOURCE** avec zone de texte et **Passages**, aperçu central, **INSPECTEUR** à droite, barre d’actions supérieure avec **Bibliothèque** entre les contrôles de visibilité et **Exporter la timeline**.
- `src/app/editing_studio_ui.rs::studio_action_bar` plaçait le bouton dans la barre supérieure; le masquage existait déjà pour Montage vidéo via `library_is_in_montage_tabs`.
- `src/app/editing_studio_text_audio_ui.rs::script_panel` rendait l’en-tête **SCRIPT SOURCE** comme simple libellé via le helper `panel`.
- `src/app/editing_studio_composition_ui.rs::composition_library_tab_button` fournit le style d’onglet de référence : bouton sans cadre, texte turquoise et soulignement 2 px quand `library_drawer_open` est vrai.
- `src/app/editing_studio_editor_ui.rs::library_drawer` possède le panneau flottant réutilisé, inchangé.

## Spécification pré-code

- Dans **Texte & audio**, l’en-tête du panneau gauche devient une rangée d’onglets : **SCRIPT SOURCE** (onglet actif, souligné) puis **Bibliothèque** (onglet inactif, souligné seulement quand le panneau flottant est ouvert), avec un séparateur 1 px sous la rangée, comme le bandeau d’onglets de Montage vidéo.
- Au clic, **Bibliothèque** bascule `editor_ui.library_drawer_open` et ouvre le panneau flottant existant; aucun changement de données, de raccourci ni de gestionnaire d’action.
- L’onglet **Bibliothèque** apparaît lorsque la composition est active, le projet disponible, le chargement terminé et la planche de design fermée. Sinon, l’en-tête revient au libellé simple **SCRIPT SOURCE**; la barre supérieure n’offre plus d’accès de secours. Sans composition, l’atelier garde sa liste directe des compositions existantes. Pour les autres vues, l’accès se trouve dans les onglets **Montage vidéo** ou le menu **Panneaux** de **Timeline**.
- La disposition compacte empile les panneaux mais rend le même en-tête : aucune rangée supplémentaire n’est ajoutée; la rangée de raccourcis **Script / Inspecteur** reste inchangée.
- **Montage vidéo** et **Timeline** utilisent leurs propres onglets et menu de panneaux; les vues de revue n’affichent plus de commande **Bibliothèque** directe et passent par l’une de ces vues.
- Pas de nouvelle animation, de libellé supplémentaire, de filtre ou de contenu de bibliothèque.

## Implémentation

- `src/app/editing_studio_text_audio_ui.rs` : `script_panel` rend son propre cadre avec `script_panel_header` (rangée d’onglets, soulignements et séparateur) puis `script_panel_contents` (contenu inchangé) dans la zone de défilement; en mode planche de design l’en-tête reste le libellé simple. Le helper `panel` continue de servir à **INSPECTEUR**.
- `src/app/editing_studio_ui.rs` : `studio_action_bar` ne rend plus le bouton **Bibliothèque**; les accès sont portés par les vues **Montage vidéo**, **Timeline** et **Texte & audio**.

## Vérification post-build — 31 octobre 2026

- `node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics` réussit avec ces changements. Bundle isolé : `1a17863bb2c19a591784969a04b7d519828f7dac8cd12cabb52adad01a61f095`; SHA-256 exécutable `3c3ea66bab7ad03b591eb1fb43cbbaa16065e21c641993db2d7396ca2faf9082`.
- Captures framebuffer via `node native/track-content-desktop/packaging/test-gui-snapshots.mjs` avec `--surface editing-studio-text-audio --studio-fixture composition` : la vue [large 1920 × 1080](post-build/audit-1a17863-wide/editing-studio-text-audio.png) et la vue [compacte 980 × 780](post-build/audit-1a17863-compact/editing-studio-text-audio.png) montrent toutes deux la rangée d’onglets **SCRIPT SOURCE** (actif, souligné) / **Bibliothèque** avec le séparateur sous la rangée, et l’absence du bouton **Bibliothèque** dans la barre d’actions supérieure. **Exporter la timeline** et les contrôles de visibilité restent en place; en compact, la rangée de raccourcis **Script / Inspecteur** est inchangée au-dessus du panneau.
- `cargo check` ne produit aucun avertissement sur les deux fichiers modifiés; `rustfmt --edition 2024 --config skip_children=true --check` passe sur ces fichiers et `git diff --check` passe.
- Les états de secours (chargement, aucune composition active, planche de design ouverte) sont audités dans le code et compilés, mais n’ont pas fait l’objet de captures dédiées. Aucun clic réel n’a été exécuté : les captures vérifient le framebuffer et la disposition, pas l’ouverture du panneau flottant.
- Les captures utilisent la fixture diagnostique synthétique `composition`; elles ne vérifient ni les données réelles du projet Mirinda ni WebView2. Le bundle reste isolé et n’a pas été activé.

## Audit de la tranche suivante — 31 octobre 2026

La suppression du bouton commun a été rapprochée de la décision **Bibliothèque déplacée vers la liste Panneaux** dans la référence canonique. Les captures post-build ci-dessus restent représentatives de l’état avec composition active : le tab de Bibliothèque et le masquage de l’action commune n’y changent pas visuellement. `cargo check --locked --offline --jobs 2` passe via le scheduler partagé; il reste 65 avertissements globaux sans avertissement dans les blocs UI ajoutés. `rustfmt --edition 2024 --config skip_children=true --check` passe sur les cinq fichiers Rust modifiés et `git diff --check` passe. Aucun état sans composition, de planche de design, de revue ni de clic du menu n’a été capturé dans cet audit; le rendu des onglets shell après modification reste à qualifier.
