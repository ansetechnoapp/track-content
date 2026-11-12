# Texte — synchronisation automatique depuis la timeline — 11 novembre 2026

## But

Depuis l’onglet **Texte**, consulter les passages et le champ **Script** sans devoir choisir une piste source. Tous les clips texte non vides alimentent automatiquement les passages dans l’ordre de leurs timecodes. L’utilisateur modifie ensuite le texte ou le minutage sur ses clips dans la timeline.

## Preuves et état initial

- Les captures jointes par l’utilisateur montrent l’onglet **Texte**, le sélecteur **Source du script**, le script vide en mode manuel, cinq passages et deux pistes voix distinctes en bas de la timeline. La capture de base est `C:/Users/kevin/AppData/Local/Temp/codex-clipboard-accb59a2-ae12-4aaf-98c4-be7f351836d4.png` (1919 × 1025); son binaire source n’est pas identifié.
- Le code avant modification dessinait ce sélecteur dans `editing_studio_text_audio_ui.rs::script_panel_contents`. Le modèle `Composition::sync_text_audio_from_source_track` savait déjà trier et synchroniser tous les clips texte en mode `*all*`, avec leurs timecodes. Les clips vidéo, texte et audio sont des types séparés, même quand ils utilisent la même piste.
- Le rendu final est une **maquette diagnostique**, composée à partir de la capture utilisateur avec une nouvelle proposition pour le panneau gauche. Elle ne vient pas d’un binaire recompilé et ne prouve pas le rendu de la fenêtre actuelle.

## Proposition et comportement implémenté

La capture [proposée](proposed-screen.png) conserve la fenêtre et la timeline observées, et remplace le choix de source par un statut de synchronisation visible. Le champ **Script** reste au même endroit. Quand des clips texte non vides existent, le champ affiche leur texte en lecture seule; **Réaligner** et **Insérer** restent visibles mais sont désactivés, car ils modifient un script manuel et une piste cible unique. L’aide oriente vers les clips de la timeline. **Vider** continue à retirer les clips texte de toutes les pistes.

Quand aucun clip texte non vide n’existe, le script reprend son édition manuelle. Si un clip contient à la fois une vidéo et du texte, seul le texte alimente le passage; son timecode est conservé. Les clips vidéo et les `AudioClip` / voix restent sur leurs rangées et gardent leurs positions dans la timeline. Aucun texte n’est déduit d’un fichier audio; certains parcours TTS renseignent `narration_text`, mais le rattacher aux passages exige aussi d’adapter les opérations d’édition, de scission, de suppression et de déplacement.

## Spécification visuelle

- **Surface :** onglet natif **Texte**, panneau gauche, capture de base à 1919 × 1025 pixels. Le facteur DPI et les points logiques ne sont pas connus.
- **Ordre :** onglets locaux existants; statut **Synchronisation automatique**; nombre de clips et de pistes texte; rappel que vidéo et voix gardent leurs propres pistes; champ **Script** visible; commandes existantes; **Transcript interactif** et passages avec timecodes.
- **Thème :** garder les couleurs, bordures, marges, typographie et surfaces du thème Studio existant. Cyan pour la synchronisation, gris secondaire pour les explications, gris d’état désactivé pour les commandes manuelles indisponibles, rouge réservé à **Vider**.
- **État automatique :** champ script affiché en lecture seule; les sources se modifient sur les clips concernés. Les actions manuelles **Réaligner dès 0s** et **Insérer à …** restent visibles, désactivées, avec une infobulle explicative.
- **État sans texte source :** le script reste modifiable en mode manuel; les actions de génération manuelle gardent leur disponibilité existante.
- **État des passages :** texte et timecodes issus des clips texte; le clic garde le saut et la sélection déjà décrits par l’interface.
- **Voix :** aucun changement de position ni fusion de rangées; les pistes distinctes restent visibles sur la timeline.

## Critique et validation

La proposition retire le choix qui bloquait le parcours et garde son résultat — le script et les passages — visibles au même endroit. La lecture seule en mode automatique évite une édition du script qui se ferait ensuite remplacer par les clips source; les commandes liées au script manuel expliquent leur état au survol. Le rappel de synchro ne dépend pas seulement de la couleur. La capture ne vérifie ni les tailles compactes, ni le clavier, ni le focus ou les infobulles du vrai binaire.

Revue du code : source automatique basée sur les `TextClip` non vides, agrégation de toutes les pistes et conservation des timecodes par le synchroniseur existant; audio et vidéo ne sont pas convertis. `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe. `git diff --check` passe. Cargo signale un avertissement `unused_mut` préexistant dans `src/app/script_ui.rs:3176`. Aucun test n’a été lancé. Aucune capture post-build ou vérification dans la fenêtre Desktop n’a été faite; la conformité visuelle runtime, la navigation clavier et le comportement des pistes audio restent à observer dans un binaire correspondant.
