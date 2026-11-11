# Atelier Audio compact — timeline toujours visible

Date : 10 novembre 2026

Statut : le mode compact conserve la timeline Audio à quatre pistes et ouvre **Aperçu** quand aucun panneau n’a déjà été choisi. Le code compile dans le bundle diagnostique `1d61cbd7be704627db069904c811d3199cde7cb779c35ef6e5b7d0e56fdc1f26`; sa capture synthétique 980 × 780 a été inspectée. Le bundle reste en staging et `agent-control status` ne détecte aucune session Desktop contrôlable.

## Problème observé

Dans la fenêtre Desktop ouverte avec le dock Navigateur à droite, le viewport fait 1280 × 820 pixels à 1 point par pixel. L’atelier Audio passe alors dans son mode compact : les sélecteurs **Sources & Skills / Aperçu / Mixage** ne montrent qu’un seul panneau, et la capture live affiche **Mixage**. Surtout, la branche compacte ne rend pas la timeline Audio. L’utilisateur ne peut donc ni voir les pistes ni sélectionner un clip depuis cette vue.

Le code actuel choisit le mode compact sous 1000 points dans `editing_studio_audio_ui.rs::audio_workbench_ui`. `audio_workbench_full` conserve la zone supérieure, le séparateur redimensionnable et la timeline; `audio_workbench_compact` n’appelle que le panneau choisi. Le contrat de l’atelier Audio conserve pourtant une timeline à quatre pistes : **Passages (repère), Voix, Musique, Effets sonores**.

## Sources visuelles

- [`baseline/live-audio-compact-native.png`](baseline/live-audio-compact-native.png) : capture live non destructive par `agent-control.mjs snapshot`, session `492d4ffb-66c0-49d8-bdab-c78041009667`, 1280 × 820. Elle montre le défaut dans la fenêtre courante. Le framebuffer egui n’inclut pas les pixels du navigateur enfant.
- [`baseline/audio-compact-user.png`](baseline/audio-compact-user.png) : capture utilisateur du même état compact, avec le dock Navigateur réel et son annotation rouge.
- [`baseline/audio-wide-user.png`](baseline/audio-wide-user.png) : capture utilisateur du même projet en Audio large; elle fournit les vrais contrôles, pistes et clip à conserver.
- [`baseline/montage-video-compact-user.png`](baseline/montage-video-compact-user.png) : comparaison demandée par l’utilisateur; Montage vidéo garde l’aperçu et la timeline dans une fenêtre de largeur comparable.
- [`mockup/audio-compact-timeline-proposal.png`](mockup/audio-compact-timeline-proposal.png) : proposition déterministe à 1280 × 820. Le shell compact et le panneau **Mixage** proviennent de la capture live, le dock navigateur de la capture utilisateur compacte, et la timeline de la capture Audio large du même projet. Seule la disposition change.

L’identité binaire de la fenêtre live n’est pas exposée par le reçu. La capture prouve l’état réellement affiché; elle n’est pas présentée comme preuve que tous les fichiers sources modifiés du dépôt ont déjà été compilés.

## Décision de disposition

En mode compact, conserver les trois sélecteurs de panneau en haut, afficher le panneau choisi dans la zone supérieure, puis garder le séparateur vertical et la timeline Audio à quatre pistes dans une zone inférieure permanente. Le séparateur réutilise la hauteur `text_audio_timeline_height` et le comportement déjà présents dans le mode large. La timeline reste donc visible même lorsque **Mixage** est actif et qu’aucun clip n’est sélectionné.

Cette disposition reprend le principe visible dans **Montage vidéo** : le panneau de travail se replie sans faire disparaître la timeline. Elle ne crée pas de commande, de piste, de contenu ou de donnée. Le panneau **Mixage** conserve son état vide tant qu’aucun clip n’est sélectionné; la timeline redevient disponible pour effectuer cette sélection.

Quand aucune sélection compacte précédente n’existe, **Aperçu** est l’onglet initial. Une sélection explicite de **Sources & Skills**, **Aperçu** ou **Mixage** reste respectée. Ce défaut reprend l’écran **Montage vidéo** fourni par l’utilisateur, où **Aperçu** est sélectionné au-dessus de la timeline; il évite d’ouvrir Audio sur un Inspecteur vide avant la première sélection de clip.

## Contrôles pré-code

La proposition a été comparée au code courant et aux captures : les libellés **Sources & Skills**, **Aperçu**, **Mixage**, les sections de mixage, le séparateur et les quatre rangées Audio existent déjà. Le clip visible dans la proposition est repris de la capture du même projet. Aucun contenu fictif ni contrôle supplémentaire n’a été ajouté. Les rendus déterministes sont produits par [`render-proposal.ps1`](render-proposal.ps1) et [`render-preview-proposal.ps1`](render-preview-proposal.ps1). La seconde maquette met volontairement **Aperçu** en actif; elle ne change que l’état initial quand aucune sélection n’a été conservée.

La revue de code vérifie la conservation du sélecteur et du panneau explicitement choisi en haut, le redimensionnement de la timeline, la réutilisation de `audio_timeline_panel` pour les clips et le rectangle retourné au lecteur quand **Aperçu** est choisi. La nouvelle valeur de repli ne s’applique que lorsque l’état compact ne contient aucune sélection. La capture synthétique confirme la composition et les quatre pistes; le comportement live et les interactions restent à vérifier.

## Implémentation et revue post-build

`audio_workbench_compact` réserve maintenant le même minimum de panneau et de timeline que le mode large, conserve le séparateur glissable et appelle `audio_timeline_panel` sous le panneau sélectionné. La sélection **Aperçu** borne son rectangle à la zone supérieure avant de le retourner à l’appelant. Le rendu large n’a pas changé.

La cible `Build-AgentUpdate.mjs --diagnostics` compile avec succès dans le bundle `e1b9e0c8affe52dfd761b99fbd18594407ea4bf4af924bc0ebe709eb5478b61e` (SHA-256 exécutable `852b35257d4e034764fd81937c93cf176065059871a54b5bcf535e6184214caa`). Le compilateur signale un `unused_mut` préexistant dans `app/script_ui.rs`. Le bundle n’a pas été activé.

La capture [post-build synthétique à 980 × 780](post-build/editing-studio-audio-compact.png) provient d’un projet jetable avec composition et voix off synthétiques; le manifeste est dans le même dossier. Elle confirme la présence du panneau supérieur, du séparateur et des quatre rangées **Passages (repère), Voix, Musique, Effets sonores**. Cette capture egui ne montre pas les pixels WebView2/CEF ni le dock navigateur, et ne vérifie pas les interactions ou les données réelles. Aucun test automatisé n’a été lancé. Aucune session Desktop n’était active au contrôle final; le rendu dans une prochaine session utilisateur reste à confirmer.

### Mise à jour du 11 novembre 2026 — **Aperçu** par défaut

Le repli de `audio_workbench_compact` passe de **Mixage** à **Aperçu**; une sélection explicite reste conservée. Le build diagnostique `1d61cbd7be704627db069904c811d3199cde7cb779c35ef6e5b7d0e56fdc1f26` compile avec un avertissement préexistant `unused_mut` dans `app/script_ui.rs`. Sa capture synthétique [980 × 780](post-build/editing-studio-audio-compact-preview.png) montre **Aperçu** actif au-dessus de la timeline à quatre pistes; le manifeste et l’empreinte sont dans [`snapshots-preview.json`](post-build/snapshots-preview.json). La première capture de ce build, prise à 1280 × 820, montrait la disposition large et n’est pas utilisée comme preuve compacte.

La capture provient d’une fixture locale synthétique; `fixtureRevisionUnchanged` est vrai. `agent-control status` renvoie `running: false` et aucune session, donc la fenêtre utilisateur, le dock Navigateur et les pixels WebView2/CEF ne sont pas qualifiés. Le bundle n’a pas été activé : le dépôt contient d’autres modifications locales qui ne font pas partie de cette revue. Aucun test automatisé n’a été exécuté.
