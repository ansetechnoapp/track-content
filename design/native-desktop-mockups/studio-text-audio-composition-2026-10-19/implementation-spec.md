# Composition Texte/Audio — spécification et état livré

## Statut

Cette proposition a remplacé l’ancienne interprétation en hub. Le modèle de Composition et les contrôles de base sont maintenant câblés; les écarts connus et la limite de revue visuelle figurent à la fin de ce document.

## Structure des vues

La navigation du Studio contient, dans cet ordre : **Texte/Audio**, **Frame sélectionnée**, **Lecteur vidéo**, **Timeline**.

- **Texte/Audio** édite le contenu d’une Composition et ses clips de texte/audio.
- **Timeline** montre et arrange toutes les pistes de cette même Composition. Elle ne crée pas un second brouillon.
- **Frame sélectionnée** reste la revue de conception. **Frames de conception** ouvre sa planche depuis l’en-tête du panneau de frame.
- **Lecteur vidéo** reste la revue d’un rendu MP4 présenté, de ses versions et de ses remarques timecodées.
- Les remarques de revue de frame et les remarques de revue MP4 gardent leurs modèles, sélections et cycles de correction séparés.

## Page Texte/Audio

### Fenêtre large — 1920 × 1028

1. En-tête de vue avec le sélecteur de Composition et les actions **Ajouter texte**, **Piste audio** et **Média**.
2. Colonne gauche : compositions disponibles et clips de la Composition active; l’élément sélectionné est indiqué.
3. Zone centrale : aperçu vidéo de la Composition, transport et timecode partagé.
4. Inspecteur droit : propriétés du clip sélectionné.
5. Timeline de Composition en bas avec les lignes **Vidéo**, **Texte** et **Voix off**. Les lignes **Musique** et **Effets** apparaissent quand ces types de clips sont ajoutés. Le playhead de cette vue et celui de l’aperçu restent synchronisés.

### Fenêtre compacte — 980 × 780

- Remplacer la liste de scènes par un sélecteur compact.
- Garder l’aperçu et l’inspecteur côte à côte; ne pas réduire les champs sous leur hauteur de saisie.
- Garder la Timeline dans un panneau distinct; les contrôles **− / + / Ajuster** changent l’échelle. Le déplacement horizontal de la fenêtre temporelle reste à implémenter.
- Faire défiler l’inspecteur lorsqu’un élément a davantage de propriétés; aucun panneau ne passe derrière la Timeline.

## Objets éditables et commandes

### Texte à l’écran — clip `T1`

- Modifier le texte visible (titre, carton ou sous-titre/caption) dans l’inspecteur.
- Régler son début, sa fin, son style, son alignement et sa position.
- Ajouter un clip au playhead, sélectionner un clip depuis la Timeline, le déplacer, le raccourcir ou le supprimer.
- Le script narratif n’est pas confondu avec le texte dessiné à l’écran.

### Narration et audio — clips `A1` et `A2`

- Relire et modifier le texte de narration associé au clip audio; conserver sa relation explicite avec le média source.
- Voir la forme d’onde de la source réellement chargée; l’image de maquette est uniquement schématique.
- Ajouter ou remplacer une source audio depuis le Studio, puis régler le décalage, le début et la fin de source, le gain et les fondus.
- Garder voix off, musique et effets sonores comme types de clips distincts; la Timeline affiche Musique et Effets lorsqu’ils sont utilisés.
- Le champ de narration éditable est un aide-mémoire lié au clip audio; il ne régénère pas la voix. Un avertissement automatique de divergence entre le champ et l’audio reste à faire.

### Actions de la Timeline de Composition

| Contrôle | Comportement proposé |
|---|---|
| **Sélection** | Sélectionner un élément et afficher son inspecteur. |
| **Couper** | Scinder le clip sélectionné au playhead, en conservant les bornes source de l’audio. |
| **Glisser un clip** | Déplacer le début du clip sur l’axe temporel; mettre à jour l’aperçu et l’inspecteur. |
| **Poignées du clip** | Ajuster les bornes de timeline; pour l’audio, préserver ou régler séparément les bornes source. |
| **Playhead** | Cliquer dans la règle règle le même temps que dans l’aperçu; Space lit/met en pause. Le déplacement horizontal de la fenêtre temporelle reste à implémenter. |
| **Ajouter texte** | Créer un clip de texte à l’instant courant et l’ouvrir dans l’inspecteur. |
| **Piste audio** | Choisir/importer une source puis l’insérer comme voix, effet ou musique dans la Composition. |
| **Annuler / Rétablir** | Parcourir l’historique des modifications de la Composition active. |

## Modèle et frontières de code

Le modèle `Composition` est lié au `projectId` et persiste les médias, clips, bornes source, révisions et date de mise à jour. Les imports sont copiés dans le dossier Desktop du montage. Le store SQLite utilise une révision optimiste. Les erreurs d’import et de sauvegarde restent visibles dans l’éditeur.

- Conserver un contexte projet unique à la racine du Studio.
- Le `Workspace` garde l’état de revue, l’éditeur de Composition et le contrôleur de rendu comme sous-états séparés; ces méthodes restent dans l’agrégat existant.
- Faire consommer le même service Composition par `text_audio_ui` et `timeline_ui`; le lecteur de Composition utilise ce même playhead. Le lecteur de rendu garde sa sélection de version et ses commentaires distincts.
- Garder `editing_studio_ui.rs` comme coordination du contexte et des actions écran; extraire ensuite les panneaux lecteur/revue et Timeline selon leurs données/actions. Ne pas créer un second store dans les fichiers UI.
- Le bandeau **Exporter la timeline** démarre un rendu depuis **Texte/Audio** ou **Timeline** après sauvegarde; l’opération reste dans le Studio.
- Le rafraîchissement d’événements Studio ouvert encore la base SQLite depuis `editing_studio_screen` chaque seconde; rejoindre le worker asynchrone existant selon le lot L15 avant d’étendre les rafraîchissements.

## Détails livrés et limites

- Texte : ajout de titres statiques, texte, taille, couleur, position, alignement, gras, durée, déplacement, raccourcissement, scission, suppression et historique annuler/rétablir.
- Audio : import de voix off, musique ou effet sonore, forme d’onde, position, bornes source, gain, fondus d’entrée/sortie et champ de narration associé. Formats d’import : AAC, FLAC, M4A, MP3, OGG, OPUS et WAV.
- Vidéo : import MP4 H.264, clips d’une piste vidéo sans chevauchement, aperçu et édition temporelle. À la première vidéo, le canevas est ajusté aux limites de sortie sans modifier la source. Le texte de la Composition et la Timeline partagent le même playhead.
- Rendu : PixiJS 8.19.0 + WebGL 2 dessine les images; WebCodecs encode H.264; FFmpeg muxe l’audio AAC et vérifie codec, dimensions, cadence, nombre d’images, couleur SDR BT.709 et décodage complet. Le fichier est importé à **Rendus** sans navigation vers une autre page; un reçu conserve la révision, les empreintes de médias et les paramètres du rendu.
- Limites actuelles : export 360–3840 px par dimension, dimensions paires, 1–60 i/s, au plus 10 minutes et 48 clips audio. L’export est refusé si l’estimation d’espace dépasse la limite du flux temporaire.
- Hors portée : animation de titres, sous-titres automatiques, génération/régénération de voix, indicateur de divergence script/audio, superposition de plusieurs vidéos, reliaison d’une source supprimée et gestion de scènes/storyboard distinctes. Le modèle gère une Composition sans entité Scene.

## Vérification et preuve visuelle

`cargo check --locked --offline --jobs 2 --bin track-content-desktop` et `cargo build --features gui-diagnostics --locked --offline --jobs 2 --bin track-content-desktop` ont réussi; le bundle PixiJS a été construit et les scripts du rendu, du lecteur, de la page embarquée et de la capture ont passé le contrôle syntaxique. Des captures natives de **Texte/Audio** avec une Composition de fixture persistée sont disponibles en [1920 × 1028](post-build-reviewed-1920x1028-v2/editing-studio-text-audio.png) et [980 × 780](post-build-reviewed-980x780/editing-studio-text-audio.png). La revue egui confirme que la navigation, l’inspecteur, l’aperçu et les rangées actives de la Timeline tiennent dans les deux fenêtres; les pistes Musique et Effets sont ajoutées lorsqu’elles contiennent des clips. La fixture et ses médias sont synthétiques et isolés.

La capture native de [Frame sélectionnée](post-build-reviewed-frame-1920x1028/editing-studio-frame.png) confirme que **Frames de conception** se trouve dans l’en-tête de son panneau, sous la navigation **Frame sélectionnée**.

Le framebuffer egui ne capture pas les pixels du WebView2 enfant. Le rectangle de prévisualisation est donc noir dans les captures et son état **Préparation des médias…** ne valide pas la lecture. Quatorze tests Rust ciblés couvrent les limites de canevas et de cadence, les trims audio, le placement des clips vidéo, le zoom, l’annulation groupée, la garde pendant l’import, la reprise après échec de chargement et l’état de sélection/révision de l’historique; trois tests Node couvrent les dépendances média de l’export. L’export MP4 réel avec vidéo et audio n’a pas été lancé. La lecture dans le WebView2 et le cycle d’export complet restent à qualifier en session live.

L’audit complémentaire a également conservé la lecture vidéo/audio pendant les modifications de composition, harmonisé l’aperçu audio avec le gain (0–4), le volume principal et le silence, empêché les médias non utilisés de bloquer le rendu, bloqué l’export durant un dialogue ou un import de média, rendu le chargement des montages relançable après une erreur et conservé la dernière révision SQLite lors des opérations d’historique. Ces corrections sont vérifiées par les tests ciblés et le contrôle de syntaxe; elles ne remplacent pas la qualification live du WebView2 et de l’export.

## États nécessaires

- Aucun projet actif : demander un projet, sans montrer de clips fictifs.
- Aucune Composition dans le projet : proposer d’en créer une et afficher ses pistes vides.
- Composition chargée : afficher les clips, médias et formes d’onde correspondant aux données persistées. Le modèle livré ne possède pas d’entité **Scène**.
- Sauvegarde en cours / enregistrée / erreur : indiquer l’état et préserver les modifications non persistées.
- Source absente ou déplacée : conserver le clip et son contexte, montrer l’erreur. La reliaison de source reste à implémenter.
- Texte/script modifié mais audio non actualisé : le champ de narration est un aide-mémoire et ne modifie pas l’audio; la détection de divergence reste à implémenter.
- Les données visibles dans ces maquettes sont des références du storyboard et une disposition de démonstration; elles ne prétendent pas exister comme Composition dans le Studio.
