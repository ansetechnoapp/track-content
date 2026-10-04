# Panneau du journal Tools et modale de reprise

Date : 4 octobre 2026.

## Faits observés

Les captures de l’utilisateur montrent le journal de démarrage `/tools` flottant au-dessus de la WebView intégrée. Dans la seconde capture, la WebView recouvre la partie inférieure du journal à partir de sa propre limite supérieure. La confirmation de reprise `/tools` était elle aussi une fenêtre egui flottante.

## Cause confirmée

Le journal était dessiné avec `egui::Window`, mais cette fenêtre ne réservait aucune place dans la mise en page. Wry crée la WebView2 comme fenêtre enfant native et lui donne les bornes de la zone centrale. L’enfant native pouvait donc apparaître au-dessus du journal dessiné par egui et masquer son contenu.

## Résolution appliquée

- Le journal est maintenant un panneau intégré au flux vertical, rendu avant le calcul des bornes de la WebView. Il limite la hauteur de son journal défilant pour laisser la zone de travail visible, suit les nouvelles lignes et conserve les actions d’actualisation, de copie, d’ouverture dans le Bloc-notes et de masquage.
- Le bouton de fermeture du panneau est unique dans la barre Outils; la capture initiale avait révélé le doublon avec le bouton « Masquer » du panneau.
- La confirmation de reprise utilise `egui::Modal`, qui bloque l’interaction avec le reste de l’interface native. La WebView est masquée tant que cette confirmation est ouverte, puis redevient visible si l’utilisateur annule; une confirmation de recréation suit le cycle de reprise existant.
- L’audit a aussi trouvé un décalage dans le harnais d’interface : l’application savait ouvrir `tools` et `settings` en diagnostic, mais le parseur et la liste de surfaces les refusaient. L’allowlist et le lanceur acceptent maintenant ces vues; `tools-recovery` permet de capturer explicitement la modale avec les mêmes lignes synthétiques.

## Prévention

Ne pas superposer les fenêtres egui flottantes au-dessus d’une WebView2 enfant native. Les panneaux qui doivent rester visibles pendant l’affichage Web doivent consommer une place dans la mise en page avant de calculer les bornes WebView. Pour une confirmation bloquante, masquer la WebView pendant toute sa durée.

## Validation et limites

- `gui_diagnostics::tests::diagnostic_rejects_unknown_surface_and_additional_arguments` passe (1/1; 184 tests filtrés) sous la feature `gui-diagnostics`.
- `cargo build --locked --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` puis le build normal sans feature passent sous scheduler, 4 096 Mio, 2 threads et verrou `cargo-target:native-track-content-desktop`.
- Rustfmt ciblé sur `gui_diagnostics.rs` et `tools_web_workspace.rs`, `node --check` du lanceur de snapshots et `git diff --check` passent.
- Le harnais natif a lancé les deux surfaces et capturé les pixels eframe réels en 1280 × 820. Les captures `tools.png` et `tools-recovery.png` ont été inspectées : journal entièrement visible au-dessus de la zone de travail; confirmation centrée avec fond bloquant. Les manifestes ont `fixtureRevisionUnchanged: true` et `agentPlansOrHumanDecisionsCreated: false`.
- La capture est une preuve réelle du rendu egui avec données synthétiques dans un profil isolé. Elle ne lance pas le serveur `/tools` et ne crée pas de WebView2 vivante; l’empilement Win32 avec une session WebView réelle, le focus et le DPI restent donc à observer dans le parcours quotidien.
- Deux premières commandes de recherche (`rg` puis `Select-String`) ont échoué sur des expressions régulières mal échappées; les recherches littérales suivantes ont réussi sans modification source. La suppression d’un lanceur temporaire via `Remove-Item` a été refusée avant exécution; le fichier a été supprimé par patch et son absence vérifiée.
