# Page blanche CEF et chevauchement du titre d’accueil

## Demande et preuves vidéo

L’utilisateur demande de dépasser les hypothèses et de corriger les défauts visibles dans `C:\Users\kevin\Downloads\2__Enregistrement 2026-10-10 152238.mp4`, sans régression du splitter déjà réparé. FFprobe mesure 73,834646 s, 1278×842, 30 images/s. Inspection d’une planche couvrant tout le clip puis de 32 captures toutes les 0,5 s à partir de 58 s. [Planche](../../work/browser-resize-analysis-2026-10-10/contact.png).

Faits observés: le splitter change bien de position; le blocage initial de largeur n’est pas le défaut de cette vidéo. Le titre et son aide sont recouverts par « Créer un plan agent » pendant les réductions de largeur. Flow reste visible à ~59,5 s ([image](../../work/browser-resize-analysis-2026-10-10/end-04.png)), devient blanc à ~60,5 s ([image](../../work/browser-resize-analysis-2026-10-10/end-06.png)), puis reste blanc à la fin ([image](../../work/browser-resize-analysis-2026-10-10/end-32.png)). Un rectangle blanc couvre aussi le coin supérieur gauche vers ~62 s ([image](../../work/browser-resize-analysis-2026-10-10/end-09.png)) et dans la planche autour de 65 s: le défaut n’apparaît donc pas uniquement vers 1:10, contrairement aux estimations précédentes. Le champ conserve l’URL Flow et le statut normal de connexion; ces textes ne prouvent ni une fermeture de page ni une perte d’authentification.

## Reproduction et cause confirmée

Extension du diagnostic existant pour capturer les pixels écran incluant le HWND Chromium; le framebuffer egui seul ne contient pas sa surface native. Page locale bleue `#245a9a`, profil neuf isolé, vrais contrôles du shell, événements egui injectés, messages Win32 séparés pour la capture winit. Après 800→500→720 et 240 mouvements continus entre 400 et 840, la page devient blanche comme dans la vidéo. Le rapport avant correctif donne `painted:false` malgré des bornes HWND finales conformes, et huit frames observées avant la mise à jour du shell avec l’origine du navigateur hors panneau. [Rapport avant](../../work/right-panel-resize-2026-10-10/run-1791644279378/report.json), [capture blanche](../../work/right-panel-resize-2026-10-10/run-1791644279378/released.png).

Le chemin incriminé faisait deux écritures sur la même fenêtre: `host::update_view` appelait `CefWindow::set_bounds` et `layout` dans CEF, puis `Component::sync` corrigeait ses bornes avec un `SetWindowPos` asynchrone depuis le shell. Les mesures espacées de l’ancien banc voyaient seulement la position finale corrigée. La reproduction locale exclut un besoin de Google ou de sa connexion pour déclencher ce défaut. Elle confirme le défaut de cette chaîne de placement/rendu; elle ne prétend pas diagnostiquer les mécanismes internes du GPU ou une éventuelle panne distincte du site.

Le chevauchement d’accueil vient d’une colonne verticale qui consomme la largeur disponible avant que le bouton de 196 points soit disposé de droite à gauche dans le reste. Les captures natives et la vidéo correspondent au code de `home_dashboard_ui.rs`.

## Corrections

- Nouveau propriétaire `browser-runtime/src/placement.rs`: vérifier parent/PID et convertir les DIP en pixels avec le DPI du parent; appliquer position et taille ensemble avec `SetWindowPos` synchrone sur le thread UI CEF. Retrait de `CefWindow::set_bounds`/`layout` de ce chemin et de la réconciliation parallèle dans le shell. [Modèle Windows officiel CEF](https://github.com/chromiumembedded/cef/blob/master/tests/cefclient/browser/browser_window_std_win.cc).
- Accueil: sous 900 points utiles, bouton sous le titre et l’aide. Au-dessus, réserver sa largeur réelle et l’aligner à droite. Textes, infobulle, activation selon le projet et navigation existante vers Production conservés. [Maquette créée avant code et revue](../../design/native-desktop-mockups/resize-fix-2026-10-10/README.md).
- Le diagnostic contrôle désormais les pixels après relâchement et après les 240 déplacements, surveille l’origine avant chaque mise à jour du shell, et conserve ses PNG. Les anciens tests de stabilité de largeur sont conservés.

## Vérification

Runtime CEF reconstruit/installé dans le checkout avec le script existant et le scheduler (4096 Mio, deux threads). Suite complète avec `gui-diagnostics`: **284 réussis, 0 échec, 1 ignoré**. Le test d’en-tête couvre 300/420/640/899/900/1100 points, actif/désactivé, rectangles sans intersection et contenu dans la surface. Il repasse après l’ajustement final de l’alignement à droite. `cargo check --locked --offline --jobs 2` sans feature et build de diagnostic réussissent, sous bail de 2048 Mio/deux threads.

Premier essai après correction: [rapport](../../work/right-panel-resize-2026-10-10/run-1791644619793/report.json), contenu peint après relâchement et 240 mouvements, zéro frame hors panneau. La revue visuelle a relevé un bouton large encore insuffisamment aligné à droite; son espace a été explicitement réservé.

**Essai final du code corrigé:** [rapport](../../work/right-panel-resize-2026-10-10/run-1791644838522/report.json), `success:true`, `painted:true`, 240 mouvements, zéro frame hors panneau. Largeurs 800→500→720 puis balayages 400↔840; capture winit libérée au relâchement, préférence 720 relue dans SQLite avant le stress. Même processus CEF PID 22608 et même HWND pendant les contrôles. [Accueil étroit](../../work/right-panel-resize-2026-10-10/run-1791644838522/initial.png), [après relâchement](../../work/right-panel-resize-2026-10-10/run-1791644838522/released.png), [accueil large et contenu final](../../work/right-panel-resize-2026-10-10/run-1791644838522/stress.png). Revue code puis revue visuelle effectuées séquentiellement; titre, aide, bouton et disposition correspondent à la proposition. Fixture sans projet, bouton désactivé; le test de disposition couvre aussi l’état actif.

## Portée et prévention

Le contrôle mesure un pixel central de couleur attendue et conserve les captures pour inspecter le reste; il ne prouve pas chaque frame du rendu. Les détections hors panneau sont échantillonnées entre frames du shell. L’entrée est automatisée via RawInput egui, pas un geste physique de l’utilisateur. Test effectué à DPI 96; conversion conservée mais autres DPI non exercés. La session Google Flow réelle, le collage, les popups de connexion et les imports média n’ont pas été rejoués. Aucun cookie ni identifiant transféré. Les binaires de développement sont reconstruits; le paquet installé n’est pas remplacé.

Le propriétaire des consignes CEF est `memory/agents/07-logiciel-de-bureau.md`; la documentation Sites et la référence UI pointent vers ce rapport. Une géométrie correcte seule ne doit plus être présentée comme preuve de contenu navigateur visible.

Contrôle final de formatage Rust ciblé et `git diff --check` réussis. Le binaire debug corrigé du checkout est relancé sur le profil normal (PID 6480); ce lancement ne qualifie pas un nouvel essai dans Flow.
