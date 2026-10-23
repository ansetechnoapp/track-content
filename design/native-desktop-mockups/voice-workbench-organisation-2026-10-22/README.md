# Voix — réorganisation de l’atelier — 22 octobre 2026

## Correction de la première tentative

L’utilisateur a rejeté la première refonte comme trop proche de l’écran d’origine. Le constat est confirmé : l’écran d’origine avait déjà **Créer deux versions de ma voix** à gauche et **Narration Edge TTS** à droite; la première version a surtout retiré le doublon de contexte projet et ajouté des accents de carte. Ces retouches ne constituaient pas une refonte de structure.

Cette itération reprend la composition de l’écran en trois étapes visibles : revue en attente, atelier Edge TTS principal, puis traitement local d’un enregistrement. Le thème clair actif est conservé.

## Preuves d’entrée

- Page : module natif `module:voice`, propriétaire principal [`voice_ui.rs`](../../../../native/track-content-desktop/src/app/voice_ui.rs).
- État montré : projet actif `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`; choix **Vivienne** en attente; deux profils cochés; aucun enregistrement source; audition courte; texte vide; réglages par défaut; historique vide.
- Capture native de référence avant la première tentative : [1920 × 1032](../voice-narration-refonte-2026-10-22/references/baseline-current-top-1920x1032.png).
- Dernier framebuffer natif construit : [haut](../voice-narration-refonte-2026-10-22/post-build/voice-top-1920x1032.png) et [bas](../voice-narration-refonte-2026-10-22/post-build/voice-lower-1920x1032.png). Il prouve l’ancienne disposition. Les glyphes ensuite retirés dans le code source y apparaissent encore en carrés.
- Les changements de structure demandés dans ce lot sont encore une **proposition** jusqu’à compilation et capture du binaire correspondant.

## Nouvelle organisation proposée

- **Revue** : conserve le registre et ses décisions en tête, dans une carte compacte pleine largeur. L’état, le fichier, l’écoute, l’avertissement et les décisions restent regroupés.
- **Narration Edge TTS** : devient le poste de travail principal pleine largeur. La zone texte occupe la grande colonne; langue, voix, profil et six champs numériques restent groupés dans une colonne latérale. Les actions de préparation restent ensemble sous les deux colonnes.
- **Traitement d’un enregistrement local** : passe sous le poste TTS, en deux colonnes équilibrées. À gauche, import/création des deux profils. À droite, accordéon de nettoyage avancé fermé et action native existante.
- **Historique et comparaison** : reste en dernier et conserve son état vide.
- Le choix du projet reste uniquement dans la barre globale; le thème et les fonctions métier ne changent pas.

## Maquettes et revue

- [Comparaison avant/après](before-after-proof-1920x660.png) : capture native réelle de référence à gauche; nouvelle disposition à droite, explicitement marquée comme maquette.
- [Maquette déterministe exacte, 1920 × 1032](proposed-workbench-1920x1032.png), composée sur la capture native pour garder le shell Windows réel.
- [Source SVG et rendu](render_mockup.mjs).
- [Source de la comparaison avant/après](render-before-after-proof.mjs).
- [Spécification d’implémentation et état des contrôles](implementation-spec.md).
- [Exploration ImageGen](explorations/imagegen-grid-concept.png), créée avec l’outil intégré et gardée comme exploration rejetée.
- [Prompt ImageGen](imagegen-prompt.md).

La revue ImageGen a relevé des écarts fonctionnels : les curseurs remplaçaient les champs numériques, les boutons TTS étaient activés avec un texte vide et le nettoyage avancé était ouvert avec des contrôles inventés. L’image générée n’est donc pas utilisée pour le handoff. La maquette déterministe rétablit les vrais champs `DragValue`, les états désactivés, l’accordéon fermé, les textes présents dans le code et l’état vide capturé.

## Statut

La nouvelle disposition est appliquée dans `voice_ui.rs` et `voice_tts_editor_ui.rs`. Le contrôle statique a relevé que les zones et boutons gardent leurs gardes métier; la mise en forme Rust passe. La recompilation sous le planificateur partagé attend un bail durable du service CEF qui réserve huit threads alors que le plafond est de quatre. Le nouveau code n’a donc pas encore été compilé ni observé dans la fenêtre native; les captures `post-build/` documentent toujours l’ancienne structure. Le viewport étroit et les états chargement/erreur/résultat restent à qualifier.
