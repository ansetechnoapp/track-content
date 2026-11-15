# Voix off candidate sur la timeline — audit du 15 novembre 2026

## Résultat

L’audit a corrigé les blocages d’insertion Edge et Gemini en mode candidat, les états périmés de solo, le placement des clips audio ancrés lors des collisions et le mélange entre les retouches de génération et le son de la prise courante. Le candidat reste maintenant un clip éditable de la composition commune à Audio et Montage vidéo.

Les actions Valider, Régénérer, Rejeter et Solo sont au début de la carte Inspecteur et restent visibles à 1280 × 720. La retouche du texte ou de la cadence est un brouillon appliqué uniquement à la prochaine régénération. Les clips candidats gardent leur teinte ambre, leur contour pointillé, leur badge intégré et leur waveform.

Dans **Audio → Sources**, l’ancienne liste de rendus de production est repliée par défaut et renommée; elle reste disponible pour les reçus de rendu du projet, tandis que les prises candidates se manipulent sur la timeline. `Entrée` valide, `Suppr`/`Retour arrière` rejettent, et `Espace` conserve la lecture globale. Les raccourcis candidats ne s’exécutent pas pendant qu’un champ de saisie a le focus.

## Vérifications

- Build natif diagnostique : `cargo build --locked --offline --jobs 1 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` — réussi.
- Tests Rust ciblés : `cargo test --locked --offline --jobs 1 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop candidate` — **5 réussis, 0 échec**. Couvre Undo de validation/suppression, solo de piste, collision à la position audio effective et recalage d’une régénération ancrée.
- Tests du runner Edge : `node --test tests/native-tts-runner.test.mjs` — **14 réussis, 0 échec**. Inclut le mode candidat direct et le maintien de l’approbation pour la narration classique.
- Les quatre captures ont été ouvertes et vérifiées visuellement; les manifestes marquent `visualInspectionComplete: true` et contiennent la taille ainsi que le SHA-256 de chaque PNG.

Le build signale un avertissement Rust dans `src/tools_web_workspace.rs:147` (`append_session_log` inutilisée). Aucun autre avertissement n’a été observé.

## Captures post-build

Chaque image utilise le même binaire diagnostique et une fixture synthétique sans média utilisateur ni appel Edge/Gemini réel. `fixtureRevisionUnchanged` est vrai dans les manifestes. La capture vérifie la présentation et les deux vues; elle ne simule pas les clics UI (`actionParityTested: false`).

| Vue | Taille | Capture | Manifeste |
|---|---:|---|---|
| Audio | 1920 × 1028 | [PNG](audio-wide-final-v2/editing-studio-audio.png) | [JSON](audio-wide-final-v2/snapshots.json) |
| Montage vidéo | 1920 × 1028 | [PNG](montage-wide-final-v2/editing-studio-montage-video.png) | [JSON](montage-wide-final-v2/snapshots.json) |
| Audio compact | 1280 × 720 | [PNG](audio-compact-final-v2/editing-studio-audio-compact.png) | [JSON](audio-compact-final-v2/snapshots.json) |
| Montage vidéo compact | 1280 × 720 | [PNG](montage-compact-final-v2/editing-studio-montage-video.png) | [JSON](montage-compact-final-v2/snapshots.json) |

La fixture montre une prise Edge candidate à 3 s, de 6,2 s, sélectionnée sur la piste **Voix**, avec waveform, texte, voix, numéro de prise, paramètres et actions dans Audio comme dans Montage vidéo. Aucune session Desktop réelle n’était active pendant l’audit.

## Défauts corrigés

1. Le précontrôle Edge exigeait une audition approuvée même en mode candidat; le flag candidat est désormais explicite dans la demande et le reçu, tandis que le parcours de narration classique garde sa règle d’approbation. Le parseur omet l’identifiant d’audition absent au lieu d’envoyer `null` au schéma.
2. Le pont Gemini bloquait également le dépôt direct candidat derrière l’approbation d’une audition.
3. Les retouches Inspecteur modifiaient les métadonnées de la prise existante sans modifier son fichier audio; elles restent désormais dans un brouillon jusqu’à la régénération. La langue Edge est conservée.
4. Les collisions tenaient compte de la position brute au lieu du début audio effectif; la régénération corrige aussi l’ancre si sa durée impose un décalage.
5. Une prise solo validée ou supprimée pouvait laisser le solo actif. Le solo est maintenant défini sur la piste Voix, se coupe au second clic et porte des libellés cohérents.
6. La fixture de capture n’injectait pas le candidat sur la surface Montage vidéo et plaçait le candidat sur une piste générique. Elle utilise maintenant une vraie piste synthétique **Voix** partagée entre les deux vues.
7. L’espacement du titre et du nom de média a été corrigé, l’étiquette du candidat a un fond de contraste sur la waveform, et les actions Inspecteur sont visibles avant les paramètres.

