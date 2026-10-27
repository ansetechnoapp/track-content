# Studio de montage — organisation inspirée de CapCut — 26 octobre 2026

La [spécification](implementation-spec.md) compare les captures utilisateur et le code actuel, puis décrit la hiérarchie proposée. Les quatre propositions initiales couvrent **Montage vidéo**, **Timeline**, le panneau **Séquences** et le dock droit ouvert :

- [Montage vidéo — grand écran](proposal-montage-wide.png)
- [Timeline — grand écran, onglet Médias par défaut](proposal-timeline-wide.png)
- [Timeline — onglet Séquences](proposal-timeline-sequences-wide.png)
- [Timeline — dock droit ouvert](proposal-timeline-dock-open.png)

À la demande de l’utilisateur, la [proposition de suivi](proposal-montage-add-menu.png) place aussi le menu **+** au début de la barre de timeline en vue **Montage vidéo**, à la même place qu’en vue **Timeline**. Les choix restent **Texte**, **Vidéo…** et **Audio** (voix off, musique, effet sonore). Sauvegarde et rendu restent dans l’en-tête.

Le rendu est déterministe et conserve les libellés, valeurs, commandes et frame du lecteur observés. L’onglet local **Médias** réutilise la liste d’assets existante; il n’ajoute pas de fonction pour réinsérer un asset comme clip. La maquette dock ouvert indique que les pixels WebView2 ne sont pas représentés par la capture egui.

Les captures utilisateur sont archivées dans `baseline/`; elles ne portent pas d’identifiant de build. La capture native live dans `baseline/` vient du bundle précédent `9496a012…`, avec le dock ouvert. Le code était déjà modifié pour une présentation de timeline inspirée de CapCut, mais ces changements n’étaient pas encore dans le build de cette capture.

## Implémentation et captures post-build

L’implémentation ajoute les onglets **Séquences / Médias**, utilise l’onglet **Médias** par défaut, agrandit la zone de timeline et aligne les vues à gauche. Le bac média réutilise l’import et les assets existants. Depuis la demande de suivi, le menu **+** d’ajout est placé dans la barre de timeline dans les deux vues. Quand aucun montage n’est sélectionné ou que l’aperçu est agrandi et masque la timeline, le même menu reste dans l’en-tête; **Texte** y est désactivé seulement lorsqu’aucun montage n’est actif. Sous 920 points, le panneau Médias est accessible par **Bibliothèque → Assets**; sous 660 points, les noms des vues sont abrégés avec leur nom complet dans l’info-bulle.

`cargo build --locked --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` a réussi. L’exécutable diagnostique `native/track-content-desktop/target/debug/track-content-desktop.exe` porte le SHA-256 `85743af84e27f37f774e18de0e12a5bcaa65f258e7197fbe141f9806a65dc919`; le build signale 48 avertissements Rust dans différents modules.

Les captures natives 1920 × 1080 sont dans [Montage vidéo](post-build/montage-video/editing-studio-text-audio.png) et [Timeline](post-build/timeline/editing-studio-timeline.png). Elles utilisent la fixture synthétique du harnais, pas le projet de production. Les deux PNG sont valides et montrent la disposition compilée. Le runner a retourné l’erreur `Aucune capture framebuffer native reçue dans le délai` malgré les fichiers PNG présents; aucun `snapshots.json` n’a donc été produit. Les captures montrent aussi le chargement transitoire des médias synthétiques. Le framebuffer natif ne contient pas le rendu vidéo WebView2, et ces images ne qualifient pas la lecture du lecteur ni les interactions métier.

## Suivi — menu « + » commun aux deux vues — 26 octobre 2026

Le code de **Montage vidéo** utilise maintenant le même menu **+** que **Timeline** dans la barre de timeline. Quand cette barre n’est pas affichée (aucun montage actif ou aperçu agrandi), le menu reste dans l’en-tête pour conserver l’accès aux imports; **Texte** est désactivé sans montage actif. Le menu partagé garde les choix **Texte**, **Vidéo…** et **Audio → Voix off / Musique / Effet sonore**. La proposition révisée est [proposal-montage-add-menu.png](proposal-montage-add-menu.png).

`rustfmt --edition 2024 --config skip_children=true --check` et `cargo check --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` ont réussi; aucun test n’a été lancé. Le bundle Desktop n’a pas été construit : le scheduler indiquait 9 245 Mio libres, sous les 11 264 Mio requis pour garder sa réserve de 8 192 Mio et accorder le bail de build de 3 072 Mio. La tentative en attente a été arrêtée sans contourner ce seuil. La fenêtre actuelle est restée ouverte sur une session Flow; elle n’a pas chargé cette modification et les captures post-build ci-dessus montrent encore l’ancienne position des commandes.

## Suivi — hauteur de timeline réglable — 26 octobre 2026

La capture utilisateur [timeline-resize-user-2026-10-26.png](baseline/timeline-resize-user-2026-10-26.png) montre **Montage vidéo** et sa timeline à 1919 × 1010; son build n’est pas identifié. `agent-control status` a confirmé le projet actif **Expérience avec une bouteille Mirinda** et la vue `text_audio`. Le snapshot live demandé ensuite ne contenait que 160 × 28 pixels du shell egui; il ne permettait pas une comparaison pleine fenêtre. La capture utilisateur sert donc à positionner le séparateur, sans revendiquer une capture live du build source courant. Elle montre encore les ajouts séparés dans l’en-tête alors que leur déplacement vers le menu **+** est déjà présent dans le code local.

La [proposition](proposal-timeline-resize.png) montre l’indice de glissement centré entre les panneaux et la timeline. La prise à la souris mesure 96 × 32 points, derrière une poignée visible de 44 × 10 points; tirer vers le haut agrandit la timeline et tirer vers le bas la réduit. Les limites suivent les minima par vue et le maximum laissé par l’espace de l’aperçu. L’image illustre l’apparence; le glissement a été vérifié dans la fenêtre native compilée : vers le haut et vers le bas, puis jusqu’aux deux butées. Aucun raccourci clavier ne règle la hauteur.
