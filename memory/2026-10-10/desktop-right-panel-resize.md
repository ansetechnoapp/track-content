# Redimensionnement du panneau droit

**Suite du diagnostic le même jour:** le défaut de largeur ci-dessous est corrigé, mais son banc initial ne contrôlait pas le contenu peint par Chromium. Le [rapport du rendu blanc](desktop-cef-white-render.md) reproduit et corrige la page blanche et le retour du HWND hors panneau; il étend le contrôle aux pixels et aux glissers continus. Les anciens résultats de géométrie restent des preuves de largeur, pas une validation complète de Flow.

## Contexte

10 octobre 2026, Desktop Rust/egui 0.33.3, navigateur CEF enfant. Reprise du panneau figé signalé dans l’enregistrement utilisateur et des essais de marge/capture précédents. Travail dans le checkout existant; aucune identité de projet ou timeline modifiée.

## Symptôme observé

L’utilisateur décrit une poignée active mais un panneau qui reprend sa grande largeur. Le nouveau test `sites::dock_ui_tests` rend les vrais contrôles de `compact_browser_ui`, avec favoris en mémoire et sans ouvrir de navigateur ou de base. Avant correction, une largeur demandée de 420 produit **422,9 points**; après glisser à 300, le contenu mesure **302,9 points**. Les deux tests échouent avant correction et passent après.

## Cause confirmée

La barre d’adresse calculait une largeur de texte à partir de `available_width - 48`, puis ajoutait les marges du `TextEdit`, l’espacement et le bouton Aller. Son contenu débordait d’environ 2,9 points. `SidePanel` mémorise la taille du contenu: ce débordement produit une croissance répétée et réintroduit de la largeur après réduction. La borne de panneau n’empêche pas un widget enfant de dépasser son rectangle.

Une seconde incohérence est confirmée par lecture: le dock Navigateur autorisait 840 points, mais l’écriture et la normalisation de `context_width` plafonnaient à 420. Ce conflit empêchait de conserver une largeur supérieure à 420; il ne suffit pas, seul, à expliquer le défaut reproduit sans CEF.

L’affirmation antérieure selon laquelle `SetCapture` paralysait egui n’est pas démontrée. Le code Windows de winit 0.30.13 capture déjà la souris au clic et la libère au relâchement. La capture ajoutée en double est retirée; le dégagement du HWND autour de la poignée est conservé.

## Résolution

- `sites.rs`: placer le bouton Aller à droite, puis allouer au champ la largeur extérieure restante avec `add_sized`.
- `layout.rs`: bornes partagées et setter de largeur; les préférences du dock acceptent jusqu’à 840 points, l’inspecteur Infos projet conserve son plafond visuel de 420.
- `shell_ui.rs`: remplir l’espace disponible et persister seulement un vrai glisser de la poignée egui; la borne minimale suit le propriétaire terminal du dock.
- `app.rs`, état du shell et adaptateurs Sites: retirer la capture Win32 manuelle.
- Tests avec les vrais contrôles, stabilité au repos, glisser/relâchement, adresses longues à 260/330/500/720/840, sérialisation/normalisation et propriétaire du dock partagé.

## Prévention

Pour un contrôle qui remplit une ligne egui, réserver les widgets voisins avec leurs dimensions réelles et utiliser la largeur extérieure disponible. Tester la stabilité pendant plusieurs frames et après relâchement, pas seulement la géométrie d’une capture. Vérifier le comportement de winit avant de superposer un état de capture Win32 dans l’application.

## Validation

Les deux tests de reproduction passent après correction. Suite avec `gui-diagnostics`: **283 réussis, 0 échec, 1 ignoré**. Compilation debug avec diagnostic réussie sous le scheduler partagé, en mode verrouillé/hors ligne et avec deux jobs.

Contrôle final sans feature de diagnostic (`cargo check --locked --offline --jobs 2`) réussi, `rustfmt --check` ciblé et `git diff --check` réussis. Le binaire corrigé du checkout `native/track-content-desktop/target/debug/track-content-desktop.exe` est lancé ensuite sur le profil normal (PID 18116); ce lancement ne qualifie pas, seul, le glisser physique de l’utilisateur.

Un diagnostic optionnel `--gui-dock-resize-check` a été ajouté derrière `gui-diagnostics`. Il ouvre le vrai shell et une page loopback CEF dans un profil neuf sous `work/`, mesure les bornes HWND, vérifie séparément la capture winit avec des messages Win32 et relit la préférence dans SQLite. Les premières tentatives du banc sont conservées comme échecs: démarrage CEF trop tardif sur la première, puis position native du pointeur absente ou remplacée lors de messages postés. Elles ne constituaient pas des preuves d’un échec du correctif. Le banc final utilise des événements egui déterministes via `App::raw_input_hook`, sans déplacer le pointeur utilisateur.

**Diagnostic final réussi**: [rapport JSON](../../work/right-panel-resize-2026-10-10/run-1791641485660/report.json). Largeur du panneau **800 → 500 → 720**, dimensions après relâchement conservées, `GetCapture()` égal au HWND parent pendant les deux glissers et nul après relâchement. Les HWND CEF mesurent successivement `(807,334,793×666)`, `(1107,344,493×656)` et `(887,334,713×666)`, conformes aux demandes à DPI 96. Relecture SQLite et normalisation: 720. Le runtime enfant reste le même PID pendant les redimensionnements. Reproduction: construire avec `--features gui-diagnostics` sous le scheduler, puis `node work/right-panel-resize-2026-10-10/run-check.mjs`; le lanceur crée un profil neuf et prend les verrous de diagnostic et de cible Cargo.

## Limites / risques

La résolution par les contrôles egui et leur intégration au vrai shell/CEF est vérifiée automatiquement. Le banc injecte des événements egui; il ne prouve pas un glisser physique dans la session Google Flow de l’utilisateur. Les essais ne qualifient ni Google Flow connecté, ni les imports de médias. Le binaire debug a été reconstruit; le paquet installé n’est pas remplacé automatiquement.

Référence de capture vérifiée: [winit 0.30.13, boucle Windows](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/windows/event_loop.rs).
