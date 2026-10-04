# Terminal intégré transversal — session et flux de sortie

## Contexte

Le 4 octobre 2026, ajout d’un terminal utilisateur au shell natif Rust/egui de Track Content Desktop. Le dépôt épingle eframe/egui 0.33.3 et annonce Rust 1.90; les widgets egui de terminal examinés demandaient une pile plus récente. Le périmètre demandé est l’accès depuis Atelier natif, Sites et `/tools`, avec panneau en bas ou à droite et possibilité de le masquer.

## Symptôme observé

Le premier `cargo check --manifest-path native/track-content-desktop/Cargo.toml` a échoué avec E0502 dans `Workspace::submit_command` : le `Sender` était emprunté immuablement depuis `self.command_tx` pendant que l’historique était muté via `self.append_output`.

La revue du cycle de vie a aussi montré qu’un démarrage demandé à chaque appel UI aurait relancé PowerShell après `Output::Exited`. L’utilisation d’un canal de sortie non borné aurait permis une croissance mémoire sans limite si un processus écrivait plus vite que l’interface ne drainait le canal.

## Cause confirmée

E0502 venait de deux emprunts simultanés de `self`; les handles `mpsc::Sender` peuvent être clonés avant la mutation. Le redémarrage automatique était une conséquence du couplage entre `show()` et `start_if_needed()`, alors que `show()` est appelé à chaque frame. Le risque de mémoire venait de `mpsc::channel()` non borné et d’une boucle de drainage sans budget par frame.

## Résolution

- Cloner le `Sender` avant de modifier l’historique; la compilation passe après cette correction.
- Démarrer la session seulement à l’ouverture ou par action « Démarrer »; une session arrêtée reste au repos tant que l’utilisateur ne demande pas explicitement une reprise.
- Borner le canal de sortie à 64 chunks, plafonner l’historique à 96 000 octets et limiter le drainage à 24 chunks par frame avant de redemander un repaint.
- Ajouter `KillOnDrop`; « Arrêter » et la fermeture du logiciel terminent PowerShell et son arbre de processus Windows via `taskkill /T`.
- Chercher le dépôt courant à partir de `AGENTS.md` et `package.json`; `TRACK_CONTENT_WORKSPACE` permet de choisir explicitement le dossier. Aucun adaptateur agent ni pont WebView n’expose cette entrée shell.
- Garder une interface texte à entrée ligne sans émulateur TTY, sans nouvelle dépendance incompatible avec la version Rust/egui du projet.

## Prévention

- Ne pas démarrer ni redémarrer un processus depuis une méthode de rendu appelée à chaque frame; l’ouverture et le redémarrage doivent être des actions explicites.
- Pour les flux de sous-processus, borner la file et le travail consommé par frame, puis demander un nouveau repaint si le budget est atteint.
- Encapsuler le processus immédiatement après `spawn` pour que toute erreur ultérieure de pipes ou de création de thread entraîne son arrêt.

## Validation

- `rustfmt --edition 2024 native/track-content-desktop/src/terminal.rs` : réussi.
- `cargo check --manifest-path native/track-content-desktop/Cargo.toml` : réussi après la correction E0502.
- `git diff --check` sur les fichiers concernés : aucune erreur; Git affiche des avertissements de normalisation LF/CRLF.
- Aucun test n’a été ajouté ni exécuté. La fenêtre Windows n’a pas été ouverte; le parcours visuel et l’essai d’une session PowerShell restent à faire.

## Limites et risques

L’absence d’émulateur TTY signifie que les interfaces plein écran/VT ne sont pas prises en charge et que certaines commandes interactives peuvent fonctionner différemment d’un terminal complet. Le terminal intégré doit rester une action directe de l’utilisateur; les agents continuent d’utiliser les commandes versionnées du catalogue contrôlé.

## Addendum — remplacement de l’entrée ligne par un vrai PTY

### Contexte

Le 4 octobre 2026, à la demande de l’utilisateur, la limite sans TTY a été résolue dans la même interface transversale. La pile UI reste épinglée sur eframe/egui 0.33.3 avec Rust 1.90; aucune mise à niveau d’egui ni installation d’un compilateur Zig n’a été requise.

### Symptôme observé

La première version utilisait `Stdio::piped()` et n’envoyait une chaîne au shell qu’après Entrée. Elle ne transmettait ni les touches pendant la saisie, ni les séquences VT, ni les changements de dimensions; les programmes plein écran ne disposaient donc pas d’un terminal.

### Cause confirmée

Des pipes standard transportent des octets mais ne créent pas un terminal OS. Un shell exécuté avec ces pipes ne voit pas de TTY/ConPTY et ne peut pas informer ses programmes enfants de la taille de l’écran.

### Résolution

- Remplacer les pipes par `portable-pty` 0.9.0, qui démarre PowerShell dans le ConPTY natif Windows et les shells Unix dans un PTY.
- Ajouter `vt100` 0.16.2 pour conserver les cellules, les couleurs ANSI, le curseur, l’écran alternatif et 8 000 lignes d’historique.
- Transmettre texte UTF-8, touches spéciales, séquences Ctrl, collage avec mode bracketé et changements de dimensions; dessiner les runs de cellules colorées dans egui.
- Répondre aux requêtes VT courantes sur l’état, la position, les capacités de base et la taille de terminal.
- Garder le shell inaccessible depuis l’IPC agent et le WebView; le champ est une action utilisateur native.
- Surveiller la fermeture du lecteur PTY; si le lecteur disparaît sans fin du shell, attendre 400 ms pour une fermeture normale puis arrêter l’arbre.

### Prévention

- Distinguer les pipes d’un vrai terminal; l’exécution d’une commande seule ne prouve pas la prise en charge d’une application TTY.
- Tester l’aller-retour frappes/réponses, la redimension et la fermeture lecteur/processus avant de déclarer les interfaces plein écran compatibles.
- Ne pas arrêter une fenêtre existante pour reconstruire son exécutable; identifier le PID avant toute compilation qui remplace le binaire chargé.

### Validation

- `rustfmt --edition 2024 native/track-content-desktop/src/terminal.rs` : réussi.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussi sous bail partagé de 4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`.
- `git diff --check` : réussi sur les fichiers suivis modifiés; le fichier Rust terminal passe également `rustfmt --check`.
- Aucun test automatisé n’a été ajouté ni exécuté.
- Aucun binaire courant n’a été lancé visuellement. Le PID 34404 détient `target/debug/track-content-desktop.exe`; il n’a pas été arrêté. Le comportement réel de PowerShell, vim/top, les dispositions et le focus reste à observer dans la fenêtre.

### Limites / risques

L’émulateur couvre le VT courant, sans revendiquer toute la conformité Ghostty/xterm. Les événements souris, la sélection/copie de cellules et plusieurs extensions VT modernes restent absents. La compilation confirme l’API Rust, pas l’ergonomie en fenêtre ni la compatibilité de chaque TUI.

### Erreurs de compilation rencontrées et corrigées

- Rustfmt a refusé une chaîne UTF-8 déclarée comme byte string ASCII; elle est maintenant encodée avec `.as_bytes()` après construction d’une chaîne normale.
- La version utilisée de `vt100::Parser` ne fournit pas `set_size`; l’API de la grille est `screen_mut().set_size(rows, columns)`.
- `FontsView::glyph_width` et `row_height` demandent un accès mutable; la mesure utilise `ui.fonts_mut(...)`.
- Chaque correction a été suivie d’un nouveau `cargo check`; le dernier contrôle verrouillé passe.
