# Audit des skills Track Content — 2026-11-11

## Résultat et périmètre

Audit du catalogue intégré au Studio de montage et des skills locaux `.agents/skills` du dépôt. Le catalogue Codex global et les plugins distants ne font pas partie du périmètre demandé.

Après nettoyage, le catalogue intégré contient **17 cartes uniques** : 5 dans Texte & motion design, 7 dans Montage vidéo et 5 dans Audio & voix. Le dépôt contient **9 skills locaux**. Dans le logiciel, une carte ouvre son guide et **copie une consigne pour l’agent**; son bouton ne lance pas lui-même un rendu, une génération ou une édition. Il s’agit donc surtout de raccourcis et de procédures documentées, appuyés sur des outils réels du Studio ou des services externes.

Les changements déjà présents dans l’arbre de travail ont retiré les copies Audio de `audio_expressive_tags` et `voicebooking_voiceover`; les deux restent dans leur section canonique. Je les ai conservés tels quels.

## Cartes intégrées : rôle et décision

| Section | Skill | Rôle réel | Décision |
|---|---|---|---|
| Texte & motion | `audio_expressive_tags` | Choisir des balises de jeu vocal compatibles avec le moteur TTS. | Garder dans Texte & motion; vérifier le moteur avant d’employer une balise. |
| Texte & motion | `framed_card` | Mettre en scène une citation ou une information dans une carte graphique. | Garder; préserver le texte déjà approuvé. |
| Texte & motion | `kinetic_word_2d` | Mettre en emphase un mot ou une expression par l’animation typographique. | Garder; préserver les sous-titres existants. |
| Texte & motion | `sequenced_list` | Révéler et rythmer les éléments d’une liste. | Garder; caler les entrées sur le débit observé. |
| Texte & motion | `split_screen_title` | Concevoir un titre d’ouverture ou de chapitre. | Garder; rôle différent d’une carte de contenu. |
| Montage vidéo | `broll_insert` | Ajouter un plan d’illustration sur une piste vidéo supérieure. | Garder; sélectionner un média réellement disponible et autorisé dans le projet. |
| Montage vidéo | `jump_cut_silence` | Examiner les silences d’une piste et proposer des coupes ripple. | Garder; le Studio présente des plages à revoir, il ne détecte pas les hésitations verbales. |
| Montage vidéo | `match_cut_transition` | Raccorder deux plans par la continuité de leur mouvement. | Garder; ne pas ajouter un effet absent ou inutile. |
| Montage vidéo | `punch_in_zoom` | Recadrer un plan pour mettre un sujet ou un accent en avant. | Garder; l’échelle dépend de la source et de sa résolution. |
| Montage vidéo | `speed_ramp_freeze` | Modifier la vitesse d’un plan ou suspendre un instant. | Garder comme demande spécialisée; appliquer seulement ce que la composition et le moteur permettent. |
| Montage vidéo | `split_screen_ab` | Comparer deux clips dans une composition simultanée. | Garder; pertinent seulement quand les deux sources servent la comparaison. |
| Montage vidéo | `voicebooking_voiceover` | Produire une voix off française depuis VoiceBooking dans CEF. | Garder une seule copie sous Sites; option externe avec quota, pas un moteur par défaut. |
| Audio & voix | `audio_ducking_auto` | Régler l’atténuation de la musique sous la parole. | Garder; le Studio dispose d’un traitement de ducking par clip. |
| Audio & voix | `audio_normalization_lufs` | Mesurer le mix final et le régler selon une cible de livraison. | Garder; le rapport final mesure le loudness EBU R128, mais aucune cible universelle ni compresseur absent ne doit être imposé. |
| Audio & voix | `audio_sfx_placement` | Ancrer et doser un effet sonore sur un événement visuel. | Garder; le Studio prend en charge ancres et enveloppes. |
| Audio & voix | `audio_silence_cleaner` | Analyser des silences et choisir les plages à raccourcir. | Garder; l’analyse native est révisable et protège les traitements audio liés. |
| Audio & voix | `gemini_tts_voice` | Générer une voix Google par API ou page de démonstration, sur demande explicite. | Garder en mode opt-in; aucune génération réelle n’a été faite pendant l’audit. |

### Carte retirée

`technical_kinetic_reel` a été retirée du catalogue intégré : c’était un raccourci de style HUD, sans usage trouvé dans les projets ou la mémoire du dépôt, et sa fonction se recouvre avec le skill général `motion-design`. Les instructions qui imposaient 60 i/s, 128 BPM et des valeurs de télémétrie inventées ont aussi disparu avec cette carte. Le travail de motion design technique reste possible à la demande avec des données mesurées.

## Skills locaux : rôle et état

| Skill | Rôle réel | Décision et état vérifié |
|---|---|---|
| `audio-expressive-tags` | Adapter les balises vocales au moteur TTS choisi. | Garder; distinct des consignes de style graphique. |
| `gimp-image-treatment` | Préparer et retoucher les images avant ImageMagick selon la règle du projet. | Garder, mais GIMP n’est pas détectable par commande sur cette machine; aucun traitement GIMP n’a été exécuté. Le lien vers le manifeste a été corrigé. |
| `google-flow-images` | Générer, modifier et récupérer des images via Google Flow dans CEF. | Garder; chemin logiciel et scripts présents, aucune image générée pendant cet audit. |
| `google-gemini-tts` | Router une génération vocale Google vers l’API ou la démo CEF. | Garder en opt-in; 13 tests Node locaux passent, aucun texte/audio n’a été envoyé à Google. Les écritures directes SQLite sont interdites. |
| `hyperframes` | Entrée et routage des projets explicitement réalisés avec HyperFrames. | Garder pour ces projets; PixiJS reste le chemin vidéo standard du projet. |
| `motion-design` | Méthode générale de conception et de critique du motion design. | Garder; couvre les directions de style ponctuelles, dont le preset HUD supprimé. |
| `native-ui-ux-motion` | Inventorier, concevoir et vérifier les interfaces natives Track Content. | Garder; la consigne d’images est maintenant conforme à l’obligation Google Flow du projet. |
| `opentoonz-character-animation` | Rigger et anime des personnages 2D découpés; passage du WebM au Studio. | Garder pour ce cas précis; FFmpeg/FFprobe sont détectés et la version 1.8.x a été vérifiée par l’audit technique, mais aucune scène de rendu n’a été exécutée. `tcomposer` n’est pas dans le PATH générique. |
| `voicebooking-voiceover` | Guide local pour l’usage VoiceBooking dans le navigateur CEF. | Garder une copie canonique; préférences de voix à lire dans l’interface courante, sans valeur par défaut inventée. |

## Faits externes vérifiés

La page officielle VoiceBooking indique actuellement un forfait gratuit limité à **1 projet, 3 téléchargements et 1 000 caractères**. Le plafond de **1 500 caractères** apparaît pour Bronze, qui est payant. Cela contredit l’ancienne fiche qui présentait 1 500 caractères comme limite gratuite. La valeur et la disponibilité doivent être relues avant chaque usage, car elles peuvent changer. [Page officielle du générateur VoiceBooking](https://www.voicebooking.com/fr/generateur-voix-off-gratuit).

## Corrections apportées

- Retiré le preset HUD du catalogue par défaut; les 17 cartes restantes ont des fonctions distinctes.
- Aligné les consignes motion design : conserver les sous-titres approuvés, produire une proposition principale et ne faire une variante que si elle est demandée ou utile.
- Enlevé les valeurs imposées sans preuve : cadence 60 i/s, zoom 118 %, vitesse 200 %, freeze 0,8 s, ducking prédéfini, LUFS/True Peak universels, gains SFX et seuils audio non liés aux contrôles natifs.
- Aligné le nettoyage du silence sur les réglages réellement exposés dans le Studio : valeurs initiales -36 dB, 0,60 s et 0,12 s, modifiables; revue des plages et protections des ancrages/enveloppes/ducking.
- Corrigé le lien du manifeste GIMP, la règle Google Flow du skill UI natif et les consignes d’import VoiceBooking/Gemini. En cas d’échec de l’import officiel, le skill demande d’arrêter au lieu d’écrire dans SQLite.
- Mis à jour `memory/agents/11-motion-design.md` pour préserver les textes déjà approuvés.
- À la re-vérification, corrigé un chemin où un override sauvegardé pouvait avoir une clé locale mais contenir l’ID d’un Skill d’une autre fenêtre. Le merge valide désormais aussi l’ID de la valeur et retient le Skill local si l’override est étranger; le test `foreign_skill_ids_stay_out_of_every_non_owner_catalog` couvre Texte, Montage vidéo et Audio.
- Précisé les chemins déclarés dans les Skills locaux : Audio Expressive Tags dans Texte → Skills → Texte & Voix; VoiceBooking dans Montage vidéo → Skills → Sites; Gemini TTS dans Audio → Skills → Sites & Voix. Le Skill Texte renvoie vers le panneau propriétaire du moteur pour une éventuelle génération vocale.

## Vérifications et limites

- Les 17 JSON intégrés se chargent, ont des IDs uniques, les champs attendus et un guide Markdown existant.
- Les 9 `SKILL.md` locaux passent `skill-creator/scripts/quick_validate.py`.
- 65 fichiers Markdown analysés : aucun lien local cassé.
- Les 13 tests Node de Gemini TTS passent; aucun appel API ou génération CEF n’a été fait.
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop skill` passe : **24 réussis, 0 échec, 919 filtrés**. `cargo fmt --check` et `git diff --check` passent. Le build signale un avertissement `unused_mut` préexistant dans `src/app/script_ui.rs`, sans lien avec l’audit.
- Rejeu direct et planifié du binaire de tests après recompilation : **24/24 Skills réussis**, y compris le test de fuite via override sauvegardé. Les ressources JSON restent à 5/7/5 sans ID répété; `rustfmt --edition 2024 --check` passe sur `skill_catalog.rs` et `audio_skills.rs`.
- Le test de régression a d’abord révélé que la règle audio de niveau ne s’appliquait qu’à une cible clip; elle est maintenant ajoutée au prompt commun, y compris depuis le curseur et pour les sélections multiples.
- Les workflows Flow, GIMP, VoiceBooking, HyperFrames et rendu OpenToonz n’ont pas été exécutés de bout en bout : ils touchent à un service, à un compte/quota, à un média de production ou à une scène réelle. La fenêtre Track Content était en génération TTS active, donc son état n’a pas été modifié.

## Recommandation finale

Garder les 17 cartes intégrées et les 9 skills locaux, avec les limites et le routage ci-dessus. La seule carte retirée était un preset de style redondant; les suppressions des deux copies audio étaient déjà présentes dans le travail en cours. Aucun historique d’invocation n’est exposé, donc l’audit ne permet pas d’affirmer qu’un skill de production resté en place n’est jamais utilisé.
