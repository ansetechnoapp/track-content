# Voix · spécification v5.1

## Références et état observé

- Propriétaire natif : `native/track-content-desktop/src/app/voice_ui.rs`.
- Capture du build courant : [`module-voice-active-fixture.png`](../observations/build-current/module-voice-active-fixture.png), 1600 × 1000.
- Manifeste d’origine : `%TEMP%\track-content-native-active-state-review-20261008\voice\snapshots.json`.
- Exécutable diagnostique : SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`, feature `gui-diagnostics`.
- État : `projectId=gui-fixture`, `draftId=GUI-FIXTURE-DRAFT`, projet de diagnostic synthétique; aucun média local ni texte d’audition; le registre partagé charge ses demandes. Ce n’est pas un vrai projet CapCut.

### Comparaison du code au build observé

La capture montre `Contexte Desktop`, les deux identifiants, `Changer le projet actif…`, `À écouter et valider`, `Actualiser` et `Lecture des demandes partagées…`. Elle correspond à `voice_module_screen` et `render_voice_review_center` (`voice_ui.rs`, autour des lignes 524 et 1627). Elle montre aussi les contrôles de nettoyage avec la source vide, le choix de fichier disponible et les actions dépendantes de la prise désactivées (`render_voice_polish_import`, autour de la ligne 1451).

La section Edge TTS apparaît plus bas dans la même zone défilante. La capture montre étape, case batch, texte vide, compteur 0/1500 et valeurs initiales `auto`, `male`, `natural`, `Cadence 2 %` et `Tonalité 0 Hz`. Le bas de la fenêtre coupe les six réglages et les actions : ces contrôles ne sont pas inférés de la capture; ils sont confirmés dans le code, autour des lignes 1658–1960. Le code donne également `Volume 0 %`, `Graves 0 dB`, `Présence 0 dB` et `Brillance 0 dB` pour le profil naturel initial.

Le code et l’image actuelle sont cohérents pour l’état capturé. La capture ne prouve pas un lancement TTS, un précontrôle réussi, une audition enregistrée, une approbation humaine, une comparaison, un rendu, une synchronisation CapCut ou l’accès à des artefacts.

## Écart avec la maquette v5 précédente

`../v5-focus-workspace/native/module-voice.png` ne correspond pas à cette capture : elle affiche « aucun projet actif », alors que la capture courante a une fixture synthétique explicitement active. Son bloc `À écouter et valider` est trop bas pour son titre et ses deux textes se chevauchent. Elle omet aussi les sélecteurs Langue/Voix/Profil, les six réglages vocaux et les deux actions de préparation/génération.

Ces écarts sont corrigés dans `native/voice-active-fixture.png` : le titre et l’état partagé ne se chevauchent plus, les identifiants synthétiques sont conservés, les contrôles TTS du code sont présents et les deux actions restent désactivées tant que le texte est vide. La nouvelle composition sépare les deux activités : nettoyage local à gauche, narration à droite, décisions partagées au-dessus. Aucun choix de fichier, état de succès, métrique, texte ou résultat fictif n’est ajouté.

## Correspondance des contrôles et conditions

| Zone | Libellé ou valeur dans la maquette | Comportement propriétaire |
|---|---|---|
| Contexte | `projectId · gui-fixture`, `draftId · GUI-FIXTURE-DRAFT`, `Changer le projet actif…` | Le contexte global est affiché; le bouton ouvre Projets. Les valeurs de diagnostic sont synthétiques. |
| Validation partagée | `À écouter et valider`, `Actualiser`, `Lecture des demandes partagées…` | Rafraîchissement explicite; état de chargement issu du registre partagé. Les décisions apparaissent quand elles existent. |
| Nettoyage | `Choisir un fichier audio…` | Ouvre le sélecteur de prise locale; la source reste intacte. |
| Nettoyage | `Choisir le dossier de sortie…` | Désactivé tant qu’aucune prise n’est choisie. |
| Nettoyage | `Préparer le nettoyage local` | Désactivé sans chemins valides/non conflictuels; prépare `audio.voice-polish`. |
| Étape TTS | `Audition courte` / `Narration complète` | Limites respectives de 1 500 et 20 000 caractères; la narration requiert une audition écoutée et approuvée pour la même voix, langue, profil et réglages. |
| Batch | `Comparer les quatre profils en une seule audition batch` | Disponible pour l’audition courte; génère les quatre profils séquentiellement. |
| Texte | `Texte d’audition représentatif`; `0 / 1 500 caractères · 0 mots` | Texte local dans la demande Desktop; compteur dérivé du texte. La narration complète utilise 20 000 caractères. |
| Sélecteurs | Langue `auto`; Voix `male`; Profil `natural` | Langues `auto`, `fr`, `en`, `es`, `it`, `de`, `pt`; voix `Masculine`, `Féminine`, `Henri · français` (Henri seulement si la langue est auto/fr); profils `Naturelle`, `Chaleureuse`, `Claire`, `Dynamique`. Le sélecteur de profil disparaît en mode batch. |
| Réglages | Cadence 2 %, Tonalité 0 Hz, Volume 0 %, Graves 0 dB, Présence 0 dB, Brillance 0 dB | Six `DragValue` réglables, avec bornes code : ±30 %, ±40 Hz, ±20 %, puis ±6 dB pour les trois traitements. |
| Actions TTS | `Préparer l’audition et le précontrôle`; `Passer à la génération Edge TTS >` | La première exige un projet, un texte conforme aux limites et aucune opération active. La seconde est désactivée tant que la demande, son précontrôle et l’approbation d’audition ne satisfont pas les gardes. |
| Plus bas / conditionnel | actions natives du catalogue, résultats de nettoyage, audition à écouter/valider, historique/comparatif, narration enregistrée, synchronisation CapCut, artefacts | Ces blocs dépendent des demandes et résultats existants; ils restent dans la zone défilante, sans données d’exemple inventées dans cette maquette vide. |

## Hiérarchie, mouvement et validation restante

La composition place le contexte et l’état du registre en haut, puis présente deux travaux indépendants en colonnes. Le formulaire TTS garde texte, sélecteurs, réglages et actions ensemble afin que l’opérateur puisse vérifier sa configuration avant de préparer une demande. À largeur plus petite, l’ordre doit s’empiler : contexte, décisions, nettoyage, narration, puis résultats.

Aucune animation décorative n’est proposée. Le seul mouvement d’interface à conserver est l’indicateur de chargement déjà présent dans le registre; il doit rester lié à l’état de requête et ne retarde pas l’accès aux contrôles.

Avant toute modification Rust fondée sur cette image : auditer chaque vue native de la refonte avec son propriétaire et son état de capture; obtenir les maquettes page par page restantes; puis comparer l’implémentation dans le build Windows à 1600 × 1000 et aux dimensions étroites. Cette proposition ne prouve pas le comportement de fenêtre native, l’accessibilité clavier, la mise à l’échelle DPI ou les transitions d’état.

## Vectorize · capture active et proposition complémentaire

La capture [`module-vectorize-active-fixture.png`](../observations/build-current/module-vectorize-active-fixture.png) est issue du même exécutable diagnostique et viewport. Elle montre `projectId=gui-fixture`, `draftId=GUI-FIXTURE-DRAFT`, le titre Studio/CapCut identique, le bouton actif `Actualiser les images CapCut`, le profil `Illustration couleur`, le prompt vide et les trois sélecteurs d’action après l’avertissement de sélection d’une photo. Ces sélecteurs sont actifs et ouvrent leur formulaire; ils ne démarrent pas le traitement. Les commandes dans le formulaire gardent leurs gardes de projet, de photo disponible, de précontrôle et de confirmation Desktop.

Le code de `vectorize_module_screen` (`native/track-content-desktop/src/app/vectorize_ui.rs`, autour de la ligne 1036) active la lecture seulement quand le brouillon exact et les titres correspondants sont vérifiés. Aucun rapport d’images n’est encore chargé dans la capture; la sélection, l’aperçu et le précontrôle ne sont donc pas observés.

La proposition [v5.1 Vectorize](native/vectorize-active-fixture.png) reprend ce même état : `Actualiser les images CapCut` est actif; le profil initial est `Illustration couleur`; le prompt associé est vide avec le compteur `0 / 600 unités`; l’avertissement demande une photo disponible; les trois sélecteurs d’action y sont représentés comme désactivés. **Erreur relevée le 9 octobre :** le code ne les désactive pas. Ils ouvrent les formulaires; les commandes de précontrôle et de lancement dans ces formulaires sont soumises aux gardes. La v5.1 reste archivée, mais cette représentation n’est pas fidèle et sa composition demeure trop proche du build actuel. La v5.26 la remplace comme proposition d’implémentation. Le sélecteur de profil conserve les quatre choix du code : Illustration couleur, Personnage plat, Logo et Noir et blanc. Aucun résultat ou aperçu fictif n’est dessiné.

La proposition répartit les identifiants du projet dans une carte de contexte, les réglages dans un formulaire large et les commandes allowlistées dans une zone distincte. Elle n’ajoute aucune animation; la sélection d’une source et l’arrivée d’un précontrôle devront garder un état immédiatement lisible et ne pas masquer les contrôles. Ni le chargement réel des images ni l’aperçu SVG ne sont démontrés par cette fixture.
