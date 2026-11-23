# Studio de montage — onglet Texte unifié

## Parcours

Depuis **Montage vidéo**, l’utilisateur ajoute un `TextClip` standard depuis **Texte**, vérifie le nombre de textes et édite le clip sélectionné dans l’Inspecteur. Depuis le même panneau, il peut relier ou vérifier le brouillon CapCut, lancer le précontrôle en lecture seule, convertir les légendes avec les garde-fous existants et importer les clips sur `track-captions`. Le menu de panneaux, le `+` de timeline et le raccourci **Texte & audio → Importer les légendes CapCut…** convergent vers cette destination.

## Capture de départ et comparaison au code

Avant modification du code UI, la capture non intrusive de la fenêtre Desktop active montrait **CapCut** sélectionné dans les onglets du panneau. Elle fait 1920 × 1028 px à 1 pixel par point; son SHA-256 est `f9ae6d33456f9ef450fcd07ba656a2e5fd8e0db4be668b7e58c53543b5efe1f4` et son chemin est `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\3ce055df67eea33573c4e9988634c793823a95454b1f7cd9a4ad8999bc2220e0.png`. La capture provient du framebuffer egui du build déjà ouvert et montre le vrai panneau CapCut lié, sans précontrôle actif; elle ne montre pas les pixels WebView2.

Le code de départ rendait `CapCut` comme onglet et envoyait les deux raccourcis vers `EditingStudioCompositionPanel::Capcut`. Le panneau contenait déjà la liaison projet/brouillon, les actions de précontrôle et de migration, les états d’erreur, les segments horodatés, l’import, la conversion, le reçu JSON et les accès au rapport et à la sauvegarde. La capture et le code concordaient sur ces commandes visibles et l’état sans reçu.

## Maquette pré-code

![Maquette proposée du panneau Texte unifié](proposal-unified-text-panel.png)

Le [script de rendu](render-mockup.mjs) compose une coupe de 1138 × 447 px depuis la capture live, puis remplace uniquement le panneau et ses onglets. Il reprend les couleurs existantes `PANEL` (#262626), `SEPARATOR` (#404040), `TEXT` (#e0e5e5) et `ACCENT` (#00c1cd). La maquette montre les deux sections, conserve la carte de liaison et les commandes de légendes, et laisse le lecteur du Studio visible. Les `12` clips, les IDs, le titre du projet et le timecode affichés sont synthétiques; aucun contrôle ou résultat de précontrôle n’est inventé comme état réel.

Revue de la proposition : les deux tâches ont une hiérarchie distincte; le bouton de texte standard est l’action directe de la première section, tandis que les actions existantes de légendes restent dans la seconde. Les valeurs du compteur et de la liaison sont des exemples, pas des données de production. La maquette a été comparée au code de départ et à la capture live avant la modification Rust.

## Implémentation et audit de code

- `app_state.rs` remplace le variant `Capcut` par `Text`; l’ajout du texte appelle l’opération native existante `composition.add_text_clip()` et le compteur lit les `text_clips` de la composition active.
- `editing_studio_composition_ui.rs` affiche l’onglet **Texte**, le titre compact **TEXTE** et route le contenu vers le panneau CapCut devenu propriétaire des deux sections.
- `editing_studio_composition_ui/panel_menu.rs` expose **Texte** dans le menu de panneaux.
- `editing_studio_rush_ui.rs` et `editing_studio_text_audio_ui.rs` dirigent les deux raccourcis vers `Text`; le test du raccourci contrôle les deux champs de panneau et la visibilité du panneau de travail.
- `editing_studio_capcut_ui.rs` conserve la liaison et tout le flux CapCut existant sous **Sous-titres & Légendes (CapCut)**.

La recherche Rust ne trouve plus `EditingStudioCompositionPanel::Capcut`, `PanelChoice::Capcut` ni `capcut_selected`. La définition du variant et l’état du panneau ne sont pas sérialisés; aucun changement de données ou migration n’est nécessaire. Le sélecteur `TRACK_GUI_STUDIO_TEXT_PANEL_FIXTURE` est limité à `gui-diagnostics` pour préparer une capture synthétique isolée.

## Audit et corrections — 22 novembre 2026

La revue du code et de la première capture a relevé trois écarts corrigés avant validation finale :

- Le bouton d’ajout restait actif lorsque la piste courante était verrouillée, ou lorsqu’un import média était en attente. Il est maintenant désactivé en lecture seule, pendant l’import, sans montage ou piste active, ou sur une piste verrouillée; l’infobulle explique le motif. Son aide décrit aussi le placement réel au curseur ou au créneau libre le plus proche.
- La carte de liaison affichait « Projet CapCut lié » alors que l’identifiant de brouillon, le titre ou le projet ne formaient pas une liaison exacte. Son titre est maintenant conditionné par ces trois vérifications; l’état non lié affiche « Liaison au projet CapCut » et l’avertissement correspondant.
- Le sélecteur compact n’avait pas de valeur `Text` et pouvait se désynchroniser des raccourcis. Il expose maintenant **Texte** et synchronise les changements depuis l’onglet, le menu de panneaux, le `+` de timeline et le raccourci Texte & audio.

Le harnais `test-gui-snapshots.mjs` transmet maintenant le commutateur de fixture Texte au binaire enfant. Les deux captures ont été produites avec le même exécutable `gui-diagnostics` (`125aa9a114c43b01dbe86fa295095e924c032d7606a84e2d783c3ecab198a30d`) et deux profils isolés. `fixtureRevisionUnchanged: true` dans les manifestes confirme que la fixture est restée intacte.

![Panneau Texte — capture diagnostique large, 1920 × 1028](post-build/audit-large-2026-11-22/editing-studio-montage-video.png)

Capture large : SHA-256 `4b561785c64fb845eae52700126d3400e20b0922ed576f1a471b43fc2f3c6c10`; manifeste [snapshots.json](post-build/audit-large-2026-11-22/snapshots.json). La carte synthétique sans liaison exacte présente le titre et l’avertissement cohérents.

![Panneau Texte — capture diagnostique compacte, 980 × 680](post-build/audit-compact-2026-11-22/editing-studio-montage-video.png)

Capture compacte : SHA-256 `adebdac879d8e4c3a9431fb597fffeae2e014efa4cce20fc88cf8f4b7fc7c856`; manifeste [snapshots.json](post-build/audit-compact-2026-11-22/snapshots.json). Le panneau **Texte** reste sélectionné et les deux sections sont visibles sans collision.

## Première capture post-build — avant audit visuel

![Capture post-build synthétique du panneau Texte](post-build/native-text-panel-1920x1028.png)

Le binaire `gui-diagnostics` a été compilé dans une cible temporaire isolée avec `cargo build --locked --offline --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --target-dir <dossier temporaire>` (9 min 30 s, succès). La fixture `TRACK_GUI_STUDIO_TEXT_PANEL_FIXTURE=1` a affiché **Texte** dans un profil de données temporaire et capturé le framebuffer à 1920 × 1028 px; SHA-256 `B40378B86350F3E35966F026687E3FF301F126C95FB5CA9190C6559E2F31D667`. Le rendu confirme la section de textes standards, son bouton et le compte de clips, puis la section CapCut. Les données visibles, la composition, la liaison fictive et le lecteur noir appartiennent à la fixture diagnostique; aucun projet utilisateur n’a été chargé ou modifié. La fenêtre Desktop utilisateur n’a pas été relancée. Cette capture de première passe est conservée comme historique; les deux images plus haut sont les preuves visuelles après les corrections d’audit.

## Vérifications et limites

- `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussi; 59 avertissements `dead_code` restent dans l’arbre de travail, hors des changements du panneau.
- `cargo test ... capcut_caption_shortcut` : 1/1; `capcut_captions` : 4/4; `tool_catalog` : 7/7.
- Les cinq fichiers Node ciblés s’exécutent en séquence : 59/59; `node --check` passe pour le harnais de capture et la maquette.
- `git diff --check` passe sur les fichiers Rust modifiés.
- La vérification `rustfmt --check` du groupe de fichiers n’est pas propre : elle relève des différences de formatage antérieures dans ces fichiers et dans leurs sous-modules; aucun reformatage global n’a été appliqué.

Les captures post-audit vérifient le rendu egui compilé à deux tailles et l’état de navigation compact. Les interactions clavier, le clic sur le bouton d’ajout, le précontrôle, l’import dans un projet utilisateur et le paquet Release n’ont pas été rejoués. La maquette pré-code reste une proposition; les images de cette fiche sont des diagnostics sur projet synthétique, pas une session interactive.
