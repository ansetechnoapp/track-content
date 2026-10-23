# En-tête du panneau partagé — implémentation auditée — 19 octobre 2026

## But

La maquette approuvée retire la rangée supérieure locale du panneau, garde le « + » global et déplace l’icône **[ ]** dans la barre du Terminal, à côté de **Démarrer/Arrêter**. La croix **×** de l’en-tête local disparaît.

## Aperçu

![Proposition sans en-tête local, avec Agrandir près de Démarrer/Arrêter](mockup-header-removed-1920x1028.png)

![Même écran avec le menu du « + » global ouvert](mockup-global-plus-open-1920x1028.png)

La rangée **Navigateur / Terminal / + / Agrandir / ×** est retirée du haut du dock. L’icône **Agrandir/restaurer [ ]** se trouve dans l’en-tête **TERMINAL**, entre **Effacer** et **Démarrer/Arrêter**. La barre principale reste telle quelle : son « + » et les commandes de position du dock ne bougent pas.

Le « + » global permet toujours de choisir les vues et d’ouvrir un terminal ou un média. Le petit « + » dans la colonne des sessions Terminal reste présent pour créer une session PowerShell. Le contenu du dock remonte à la place de la rangée supprimée.

## Comportement et limite

- La croix **×** qui masquait le panneau est retirée comme demandé.
- Les petits **×** de fermeture des vues disparaissent aussi avec la rangée. Le menu global permet de sélectionner une vue, mais pas encore de fermer une vue individuellement; il faudra décider si cette fermeture est nécessaire.
- L’icône **Agrandir/restaurer** n’est visible dans cette maquette que quand le Terminal est la vue active, puisqu’elle rejoint sa barre de commandes.
- Les images restent des maquettes statiques. Le code natif réalise maintenant cette disposition.

## Preuve et limites

La capture live provient de la fenêtre Track Content Desktop observée le 19 octobre 2026 : destination **Studio de montage**, dock droit visible, Terminal actif, viewport 1920 × 1028 à 1 pixel par point. Le snapshot natif avait le SHA-256 `21ceedbc9cdbde4a3dc941068d191b2e9acda1420c233b5a50781f72a8091d9d`. `baseline-live-sanitized.png` conserve la barre et le dock, remplace le contenu du Studio par une silhouette neutre et masque le chemin courant du terminal.

Le processus live n’expose pas l’empreinte de build. La capture confirme le rendu observé, mais pas que le binaire correspond exactement au code source consulté. Le snapshot décrit le framebuffer egui; la vue Terminal ne demande pas de capture CEF.

Avant l’implémentation, la rangée locale était dessinée par `app/work_panel_ui.rs::work_panel_contents`, le bouton d’agrandissement par `app/shell_ui.rs::work_panel_focus_button`, la barre d’action Terminal par `terminal.rs::Session::show_contents` et le « + » global par `app/shell_ui.rs::top_toolbar`. Les croix de fermeture de session Terminal restent distinctes du « × » de masquage retiré.

La maquette a été composée de façon déterministe pour garder les libellés exacts. Le Studio est une silhouette neutre afin de ne pas republier le contenu du projet actif; le chemin de terminal est masqué. Les nouveaux placements sont des formes sans interaction.

## Fichiers

- [Spécification visuelle](implementation-spec.md)
- [Capture live anonymisée](baseline-live-sanitized.png)
- [Maquette principale](mockup-header-removed-1920x1028.png)
- [État du menu global ouvert](mockup-global-plus-open-1920x1028.png)
- [Capture native post-implémentation](post-audit/editing-studio-terminal-final-1920x1028.png)
- [Script reproductible](render-mockup.ps1)

## Audit post-implémentation

![Capture native de diagnostic, Studio de montage avec Terminal actif](post-audit/editing-studio-terminal-final-1920x1028.png)

Cette capture vient du build natif final avec `gui-diagnostics`, à 1920 × 1028. Elle montre le code courant sur **Studio de montage**, avec Terminal actif et un profil isolé sans projet importé. Son SHA-256 est `CD65E42BC4016737F43C81B39D626C3FD17C973AF0133DD2ABC2121DD10B45B1`. Le dock droit fait 500 points : cette largeur affiche la variante compacte à une colonne, alors que la maquette montre la variante large avec la liste des sessions à gauche.

Sur l’écran capturé, la rangée locale **Navigateur / Terminal / + / Agrandir / ×** a disparu, le « + » global reste dans la barre principale et **Agrandir/restaurer [ ]** est juste à gauche de **Démarrer/Arrêter**, après **Effacer**. Le « × » voisin de **Terminal 1** et le bouton **+ Nouveau terminal** restent dans la barre de gestion des sessions : ils ferment/créent une session Terminal et ne sont pas le « × » de masquage retiré.

Le contrôle d’agrandissement retourne vers `toggle_right_panel_focus`; son libellé accessible suit son état. La revue de code a aussi retiré `Tab::compact_label`, devenu inutilisé avec la rangée d’onglets, et limité `close_browser` aux tests/diagnostics.

### Vérifications

- `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussi; 16 avertissements non bloquants subsistent dans plusieurs zones existantes.
- `cargo build --locked --offline --jobs 2 --features gui-diagnostics --bin track-content-desktop` : réussi.
- `rustfmt --check` ciblé et `git diff --check` : réussis.
- Le diagnostic natif de redimensionnement Terminal/dock droit a réussi : 240 mouvements, 0 frame mal placée, largeur observée de 800 à 400 points. Ce scénario n’a pas capturé les pixels du Terminal.
- Aucune suite `cargo test` lancée. La capture est une fixture synthétique et ne confirme pas l’état d’un projet réel ni la disposition Terminal large de la maquette.
- La capture native est un PNG valide, mais le processus de snapshot a renvoyé le code 2 après l’écriture avec `Aucune capture framebuffer native reçue dans le délai.` Le framebuffer est bien présent; la fermeture ou le délai de ce harnais n’a pas abouti proprement.

L’ancien blocage `PlayerEvent` n’est plus présent dans le checkout actuel : la compilation passe sans que ce match ait été modifié dans cet audit. Le premier lancement du diagnostic de redimensionnement a été refusé car son profil temporaire était sous `%TEMP%`; ce harnais exige un profil neuf sous `work/`, et la relance avec ce chemin a réussi.

État : **maquette approuvée, disposition implémentée et auditée sur capture native de diagnostic**. La comparaison complète en fenêtre utilisateur et la variante large du dock restent non observées.
