# Voix off candidate sur la timeline — 14 novembre 2026

## Référence et lecture du code

Les captures diagnostiques Edge et Gemini (`baseline/edge-wide-isolated-3/` et `baseline/gemini-wide/`) montrent la fenêtre actuelle centrée au-dessus de tout le Studio. Elle assombrit la timeline et capte les clics hors de son contenu. `baseline/current-no-modal-wide/` montre la même fixture audio sans cette fenêtre.

Le code confirme le rendu observé : `render_tts_generation_modal` dessine un voile et une surface de clic sur toute la zone du Studio. La timeline Audio construit déjà sa forme d’onde à partir de `CompositionAsset.waveform_path`, sélectionne et déplace les clips dans la même zone interactive. Le modèle `AudioClip` ne porte pas d’état candidate ni les paramètres de génération. L’Inspecteur Audio ne montre pas d’actions de prise.

La maquette est une image déterministe basée sur la capture native du Studio. Elle représente un état synthétique avec une piste Voix libre, le curseur à 3 s et la prise candidate sélectionnée; la rangée Voix est redessinée dans l’image pour ne pas représenter un chevauchement avec le clip de la fixture source. Aucun projet utilisateur n’a été ouvert.

## Proposition visuelle

`proposal-1920.svg` et son rendu relu `proposal-1920-v2.png` fixent ces points :

- Le panneau de génération reste flottant et non modal pendant la synthèse; le fond ne s’assombrit pas et le reste de la timeline reste manipulable.
- Quand la synthèse et ses vérifications sont terminées, le panneau se ferme et le clip est inséré sur la piste Voix au curseur, ou à la première position libre la plus proche si le segment est occupé.
- Le candidat utilise une teinte ambre, un contour pointillé et le badge compact `À valider` peint à l’intérieur du clip. Le badge ne reçoit pas d’interaction; les gestes de sélection, déplacement et rognage restent sur la zone entière du clip.
- L’Inspecteur affiche Valider, Régénérer et Rejeter, le texte source, le moteur, la voix et les réglages réellement disponibles. La vitesse est retouchable pour Edge TTS; pour Gemini, l’Inspecteur conserve les réglages Gemini existants sans inventer une commande de vitesse.
- Le menu contextuel du candidat donne les mêmes actions, plus Écoute solo. Entrée valide, Suppr/Retour arrière rejette et Espace conserve la lecture globale.
- `Rendus de production` est replié au repos; sa file distincte de reçus de production reste accessible.
- La même métadonnée et le même état de clip sont rendus dans Audio et Montage vidéo.

## Contrat d’implémentation

1. Ajouter à `AudioClip` un état candidate/validé et des métadonnées sérialisées (`provider`, texte, voix, take, identifiant de génération et paramètres), avec une valeur par défaut pour les compositions existantes.
2. Insérer et régénérer via l’importeur asynchrone partagé. Si aucune piste Voix n’existe, la créer dans le même commit annulable que la prise. La composition et la cible sont revérifiées à la fin du worker; l’import, la validation, le rejet et le remplacement passent chacun par l’historique d’annulation. Une régénération conserve l’identifiant, l’emplacement, la piste et les retouches du clip.
3. Construire la waveform dans le worker d’import existant, sélectionner le nouveau candidat à la fin, puis fermer le panneau de génération.
4. Peindre le style candidat dans les deux timelines sans ajouter de widgets sur les poignées ou la zone de drag/trim.
5. Proposer valider, régénérer, rejeter et solo voix depuis le menu contextuel et l’Inspecteur. Les raccourcis globaux valident ou rejettent sans voler le focus d’un champ texte; Espace garde la lecture synchronisée.
6. Garder la file des reçus de production séparée et repliée au repos; la génération candidate ne doit pas afficher un panneau modal qui intercepte la timeline.
5. Mettre les boutons d’Inspecteur, le menu contextuel et les raccourcis sur les mêmes opérations de composition.
6. Garder la file de reçus de production dans une section repliable pour ne pas supprimer son parcours d’approbation, qui est distinct du candidat TTS du montage.

## Comparaison et vérification

La capture native source établit les limites des panneaux à 1920 × 1028 et la position du playhead. La proposition conserve le bandeau, les Sources, l’aperçu et la géométrie de timeline. Les modifications visuelles portent sur l’état du clip sélectionné, le contenu de l’Inspecteur et le repli de la file de reçus.

Après implémentation, capturer la fixture candidate dans Audio et Montage vidéo aux tailles large et compacte, puis comparer les images au SVG et aux captures source. Cette maquette est un contrat visuel pré-code; elle ne prouve pas le fonctionnement des gestes ni le comportement d’une génération distante.
