# Entrée Sites et médias dans le rail — 12 octobre 2026

La capture fournie par l’utilisateur montre l’espace « Sites et médias » ouvert, mais son bouton de navigation n’est pas dans le rail gauche. Il est affiché comme valeur du sélecteur des quatre espaces principaux. L’utilisateur a indiqué le rail, sous Paramètres, comme emplacement attendu.

## Sources vérifiées avant code

- Capture utilisateur : `codex-clipboard-10603a0f-53da-4a38-99fe-78026fab24d7.png` (1920 × 1028, build non identifié).
- Écran et onglet : `native/track-content-desktop/src/app/shell_ui.rs::workspace_tab_label`, `layout_surface`, `screen_context_title` et `navigation_rail`.
- Ordre courant du rail : `NAVIGATION_RAIL_ORDER`, qui contient Bibliothèque, six destinations, puis Paramètres; `Screen::Sites` n’y est pas présent.
- Le sélecteur supérieur rend `Screen::Sites` sous le libellé « Sites et médias », alors que la liste des choix ne contient que quatre espaces principaux.
- Une capture diagnostique antérieure de Sites existe dans `primary-surface-selector-2026-10-12/post-build/audit-sites-1280x820/sites.png`; l’identité du build ne pouvant être rapprochée du programme actuellement ouvert, elle sert de contexte, pas de preuve de capture live du build courant.

## Maquette et spécification

- [Maquette SVG pré-code](proposed-sites-rail-placement.svg)
- [Spécification des contrôles et de la comparaison avant code](implementation-spec.md)

La maquette est un dessin déterministe de la zone modifiée, pas une capture et ne prétend pas reproduire les détails pixel par pixel. Aucun état métier, média, favori ou résultat n’est ajouté.

## Revue visuelle après implémentation

Le build `gui-diagnostics` Release (SHA-256 `5a29c4e8a6f43a8c8e189d1725c2411a7abc02580e09974009e71b047bdd6d78`) a été capturé dans un profil temporaire isolé, avec la Bibliothèque fermée et sans projet actif :

- [Sites à 1920 × 1058](post-build/sites-release-1920x1058-library-closed/sites.png)
- [Sites à 980 × 680](post-build/sites-release-980x680-library-closed/sites.png)
- [Manifeste et résultats de l’inspection](post-build/review.json)

Dans les deux captures, l’icône Sites sélectionnée apparaît sous Paramètres, séparée par une ligne; le sélecteur fermé affiche `Atelier natif` et l’onglet `Sites et médias` demeure ouvert. À 980 points, l’icône tient encore dans le rail; le libellé de l’onglet Sites est tronqué comme dans le shell existant. Le contenu reste un état vide sans projet; le WebView2 n’est pas initialisé. Les captures vérifient le rendu du shell, pas un clic réel sur l’icône. Le routage du clic est confirmé dans `navigation_rail()` par le chemin existant `open_navigation_destination(Screen::Sites)`, et l’ordre/libellé sont couverts par les deux tests ciblés.
