# Terminal système par défaut — spécification

## Scénario

Depuis **Studio de montage → Terminal**, cliquer sur **+** crée directement une session dans le shell par défaut du système. La nouvelle session s’affiche dans la liste et reçoit le focus. L’utilisateur peut en créer plusieurs avec le même bouton.

## Décision d’interface

- Garder le bouton **+** à sa place dans les dispositions large et compacte.
- Retirer le menu de choix de shell : il n’a désormais qu’une seule destination.
- Au clic, créer immédiatement une session. Son nom et son état identifient le shell effectivement lancé, par exemple `cmd.exe` sous Windows ou `bash` sous Linux.
- Le bouton expose le nom accessible et l’info-bulle « Créer une session avec le shell par défaut du système ».
- Employer des états neutres (« session active », « session arrêtée ») plutôt que le terme Windows-only « ConPTY ».
- Garder le terminal intégré comme émulateur PTY de l’application; ne pas ouvrir une fenêtre Windows Terminal ou GNOME Terminal séparée.

## Résolution du shell

- Windows : lancer la variable `COMSPEC`, avec `cmd.exe` en repli. Sur la machine de capture, `COMSPEC` vaut `C:\Windows\system32\cmd.exe`.
- Linux et autres systèmes Unix : lancer `$SHELL`, avec `/bin/sh` en repli, en mode interactif.
- La résolution est faite lors de la création de la session; le nom affiché provient de l’exécutable résolu.
- PowerShell reste utilisé par les scripts Windows `.ps1` de packaging et d’installation. Ceux-ci ne sont pas le shell de la session intégrée.

## Baseline et proposition

- [Capture baseline](baseline/capture/editing-studio-terminal.png) : build diagnostique `09b6c32e66a496c337193cf2688b1bb5ae0fa47c436bcdf284bcf171fab6d4fc`, 1280 × 820 points egui, profil et projet synthétiques, une session arrêtée. Elle montre « PowerShell » dans l’onglet et dans le statut.
- [Proposition](mockup/terminal-default-shell.png) : même capture avec les libellés actualisés pour le shell Windows détecté (`cmd.exe`). Le bouton **+** conserve sa forme et son emplacement; le changement de son action est spécifié ci-dessus. L’overlay est une composition déterministe, pas une capture d’interaction.
- Le baseline capture le panneau au repos, avec le bouton **+** visible. La liste de shells et l’ancien gestionnaire du clic sont établis par lecture du code; le menu n’a pas été ouvert pendant cette capture.

## Code et contrôle

- Propriétaire : `native/track-content-desktop/src/terminal.rs`, session PTY, étiquette du shell et création d’onglet.
- Descripteur du panneau : `native/track-content-desktop/src/app/work_panel_ui.rs`.
- Contrôler le code de résolution pour `COMSPEC`, `$SHELL` et leurs replis; comparer la capture finale du même écran avec la proposition. La capture native ne prouve pas à elle seule l’exécution interactive ni la saisie clavier dans le shell.
