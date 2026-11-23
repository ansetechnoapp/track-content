# Atelier Audio — Générer une voix TTS et l'insérer dans la timeline

> Mise à jour du 10 novembre 2026 : cette proposition concerne uniquement le TTS de l’atelier **Audio / Montage vidéo**. L’écran distinct **Voix · Nettoyage et narration** a été supprimé définitivement; ses maquettes ne sont pas une cible d’implémentation. La génération dans cet atelier reste individuelle, sans comparatif batch.

## Décision du 22 novembre 2026 — retrait du raccourci Sources

À la demande de l’utilisateur, le bouton `+ Générer une voix` disparaît de **Sources**, en mode large comme compact et avec une liste vide comme avec des clips. Le champ **Rechercher…** récupère l’espace horizontal libéré; **Tri : Nom**, les filtres, les clips et leur comportement restent en place. Le générateur reste accessible depuis l’onglet **Voix** déjà présent dans la rangée d’onglets du panneau.

La capture live de référence avant modification est [baseline](C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/08b489f04f84eb1ce49102a6fb7546f564dd2235c729a4a989091e33e09108bd.png), 1920 × 1028 px, `pixels_per_point: 1`, vue **Audio**, projet `projet-93c33ff9-7199-4c6b-9bac-4342b2502069`, composition `de77dfcf-61b8-49c2-9d62-4d0d590c64fd`, révision 234. Elle montre les cinq onglets (`Sources`, `Repères`, `Skills`, `Bibliothèque`, `Voix`) et le bouton à retirer. SHA-256 : `b116052d6cad8a99c8e40cf6c1e99266a3eed3a9b70159c3220a8e61d21d1027`.

La cible [maquettée](mockup/source-button-removed-2026-11-22.png) agrandit la recherche jusqu’au tri et garde l’onglet **Voix** visible. Le rendu déterministe est produit par `render-source-button-removal.mjs` à partir d’une capture 1920 × 1028; SHA-256 `69ba1288f9ee2527c6257f733b9ba86720b3780585cfa9a97b10ed2349e9dcea`. Cette image est une proposition pré-code; elle ne prouve pas encore le rendu post-build.

## 1. Objectif

Ajouter **Générer une voix TTS** à l’atelier **Audio** natif de Track Content Desktop (Rust + egui). L’utilisateur saisit son texte, choisit une voix classée parmi les 15 voix autorisées du catalogue, écoute le résultat exact, puis décide ou non de l’insérer dans la timeline sur la piste Voix. La génération réutilise Edge TTS (`audio.tts-preflight` et `audio.tts-generate`) sans créer de second moteur vocal.

## 2. Capture de référence live et confrontation au code

- **Capture live de référence** : [baseline/baseline-audio-workbench.png](baseline/baseline-audio-workbench.png) (1920 × 1028 px, session `1653d3f2-bb96-4dd3-a65e-eaa70a0f6657` sur le projet actif `L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile`).
- **Confrontation capture vs code** :
  - **En-tête de fenêtre & onglets globaux** : `Studio de montage` actif, `Accueil agents`, `Navigateur`, bouton `+`.
  - **Barre de sous-navigation Studio** : Titre du projet, liens de navigation `Montage vidéo`, `Timeline`, `Texte`, `Audio` (actif en cyan), `Visuels du script`. À droite : statut d’enregistrement, boutons Annuler / Rétablir et `Exporter la timeline`.
  - **Panneau gauche (Sources & Skills)** : La capture live montre l’onglet `Skills` avec 6 cartes. Le code de `native/track-content-desktop/src/app/editing_studio_audio_ui/sources.rs` définit les 4 onglets : `Sources`, `Repères`, `Skills`, `Bibliothèque`. Dans l’onglet `Sources`, le bouton `+ Générer une voix TTS` est placé au sommet du défilement, accessible aussi bien quand des clips sont présents que dans l’état vide.
  - **Panneau central** : Lecteur d'aperçu du montage à 1920 × 1080 (16:9) avec commandes de transport.
  - **Panneau droit (Inspecteur)** : Propriétés audio du clip sélectionné (`Mixage & Dynamique`, gains, fondus, ancrage).
  - **Timeline basse** : 4 rangées persistantes (`Passages (repère)`, `Voix`, `Musique`, `Effets sonores`), tête de lecture à `00:04.400`, clip existant sur la piste Voix.

## 3. Maquettes déterministes pré-code

### Disposition complète (1920 × 1028)
![Maquette complète Atelier Audio TTS](mockup/mockup-audio-tts-modal-1920x1028.png)

### Disposition compacte (980 × 780)
![Maquette compacte Atelier Audio TTS](mockup/mockup-audio-tts-compact-980x780.png)

## 4. Décisions de conception d’interface

1. **Bouton déclencheur dans Audio → Sources** :
   - Intitulé : `+ Générer une voix TTS`.
   - Style : Bordure et texte cyan `ACCENT`, hauteur minimale 32 pt.
   - Position : Au-dessus de la liste des clips / état vide dans l'onglet Sources.
2. **Fenêtre modale dédiée (sans quitter le montage)** :
   - Centrée sur l'atelier Audio avec voile d'ombrage contextuel (ne masque pas la barre de fenêtre ni les onglets principaux).
   - Largeur : 560 pt (540 pt en compact), hauteur max 680 pt avec défilement vertical interne.
3. **Classement des 15 voix autorisées** :
   - Source unique : `tools/tts-voice-catalog.json` / `tts_catalog.rs`.
   - **Français** : France (Rémy, Vivienne par défaut, Denise), Suisse romande (Ariane), Belgique (Charline).
   - **Anglais (États-Unis)** : Andrew, Ava.
   - **Espagnol (Espagne)** : Álvaro, Elvira.
   - **Italien (Italie)** : Giuseppe, Isabella.
   - **Allemand (Allemagne)** : Florian, Seraphina.
   - **Portugais (Brésil)** : Antônio, Francisca.
   - **Exclusion stricte** : Henri (`fr-FR-HenriNeural`) et toute voix interdite sont exclus des sélecteurs et rejetés au preflight/generate.
   - Recherche textuelle filtrant en temps réel sur nom, région, genre et code pays.
   - Bouton d’audition directe ▶ à droite de chaque voix pour auditionner un extrait avec le texte saisi.
4. **Profils de rendu séparés des voix** :
   - 4 profils présentés sous forme de sélecteur horizontal : `Naturelle`, `Chaleureuse`, `Claire`, `Dynamique`.
5. **Précontrôle et génération intégrés** :
   - Pas de redirection vers l'écran Scripts : l'approbation Desktop et les états de traitement (`Préparation en cours…`, `Génération…`, `Prêt`) restent dans la modale Audio.
   - Validation d'audition requise avant toute narration complète (> 1 500 caractères).
6. **Écoute et insertion dans la timeline** :
   - Lecteur intégré avec transport (Lire, Pause, Recommencer, Scrubber, Volume).
   - Bouton de confirmation d'écoute : `J’ai écouté et je valide cet audio`.
   - Bouton facultatif : `Insérer dans la timeline`.
   - Insertion comme clip `AudioClipKind::Voiceover` à la position de la tête de lecture sur la piste `Voix`.
   - Si la tête de lecture chevauche un clip existant sur la piste Voix, calcul du premier créneau libre via `nearest_unblocked_start` et affichage de l'heure réelle d'insertion dans la notification.
   - Si la piste est verrouillée ou la composition invalide, l'insertion est désactivée avec explication claire sans perdre l'audio généré.
   - Support complet de l'annulation (`Ctrl+Z`) et rétablissement (`Ctrl+Y`).

## 5. Preuve live de la section « Langue et voix » — 9 novembre 2026

La section « Langue et voix » a d'abord été corrigée **dans la maquette** pour coller au code, puis confrontée à des pixels **venant de l'application en cours d'exécution**. Cette section consigne cette confrontation.

### Source de vérité

- Code contrôlé : `native/track-content-desktop/src/app/editing_studio_audio_ui/tts_generation.rs`, fonction `render_voice_section` (lignes 343 à 535) — titre `Langue et voix`, ligne `Langue :` + `ComboBox`, ligne distincte `Rechercher une voix :` + champ 180 pt, légende `Voix disponibles · N choix (sur 15 autorisées)`, `ScrollArea::vertical().max_height(135.0)`, bouton `▶ Audition` cyan aligné à droite sur chaque ligne.
- Binaire testé : `native/track-content-desktop/target/debug/track-content-desktop.exe`, 74 423 808 octets, buildé à 17:30, sha256 `6a9c750c6fbe782ae9f701281884c6f4041afd5fbcb96baf5088478e4f685076`.
- Les modifications non commitées de ce fichier sont bornées aux hunks `37-67` (coquille modale `Window` → `Modal`, voile, ombre, en-tête `✕`, `scroll_max_height` 130 → 160), `225` (`modal.should_close()`) et un bloc `#[cfg(test)]` ajouté après la ligne 881. `render_voice_section` n'est pas touchée : les pixels du build de 17:30 sont donc probants pour cette section.

### Capture

- Commande : `node native/track-content-desktop/agent-control.mjs status` puis `… snapshot`.
- Image : `C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/32df9c2985528cbee3f86a72bce9cc2e518ead3b0894c689dc67729df786802b.png`, 1920 × 1028 px, capture de 18:40, sha256 du fichier `6bf2eb11a95deba9c2911f89eec565b7f57f909c2ab878dd714f0766ca86e1a7`.
- Session live déclarée par l'application : `c05a344b-cd60-4b83-ac88-b237b1c5ef2b`, PID `11628`.
- Projet et état au moment de la capture : `projet-93c33ff9-7199-4c6b-9bac-4342b2502069` — *L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile*, gabarit `0A6785C7-AD27-4875-83E4-18B98475B878`, écran `editing-studio`, vue `audio_workbench`, `audio_tts_modal_open: true`, `audio_tts_language: "auto"`, `audio_tts_voice: "female"`, `audio_tts_profile: "natural"`, `audio_tts_status: "idle"`, aucune erreur ni notification.

### Ce que l'image live montre

- Titre `Langue et voix` sans mention du nombre de voix.
- `Langue :` avec la combo `Auto · selon le texte` sur une ligne, `Rechercher une voix :` avec le champ et son placeholder `Nom, région, genre` sur la ligne suivante.
- Légende `Voix disponibles · 5 choix (sur 15 autorisées)` en `auto` / français.
- Liste dans l'ordre du catalogue : `Rémy` (`France · Masculine · fr-FR`), `Vivienne · défaut` (libellé cyan sur fond `selection.bg_fill`, bordure `ACCENT`), `Denise`, puis `Ariane` (`Suisse romande · Féminine · fr-CH`) coupée à mi-hauteur ; `Charline` reste sous le bord du viewport. Chaque ligne visible porte sa méta région · genre · locale à gauche et `▶ Audition` en cyan à droite.
- Les pixels live sont conformes à la maquette régénérée, ligne par ligne, sur ces quatre points.

### Files de preuve

Les images de preuve sont **locales** : `.gitignore:189` (`/design/native-desktop-mockups/**/*.png`) et `.gitignore:190` (`**/*.svg`) excluent ce dossier, maquettes comprises. Seuls `README.md`, `implementation-spec.md`, `mockup-audio-tts-workshop.html` et `render-mockup.mjs` sont suivis par git. Les empreintes sha256 sont consignées ici pour que chaque pièce reste vérifiable sans engager de binaires dans l'historique.

| Fichier | Empreinte sha256 | Contenu |
|---|---|---|
| [live-live-tts-modal-2026-11-09.png](live-live-tts-modal-2026-11-09.png) | `fc1a68a4…de17ca28` | Modale TTS complète telle que rendue par l'application (610 × 730, recadrée depuis la capture live). |
| [live-langue-et-voix-2026-11-09.png](live-langue-et-voix-2026-11-09.png) | `05cdbee2…558189cf` | Section « Langue et voix » en live (590 × 300). |
| [maquette-langue-et-voix-2026-11-09.png](maquette-langue-et-voix-2026-11-09.png) | `b44ded11…3def7061` | Même zone dans la maquette 1920 × 1028 régénérée (590 × 300). |
| [comparaison-live-vs-maquette-2026-11-09.png](comparaison-live-vs-maquette-2026-11-09.png) | `a9fd050c…3e7c6036` | Live en haut, maquette en bas (590 × 616) — lecture directe des écarts restants. |
| [mockup/mockup-audio-tts-modal-1920x1028.png](mockup/mockup-audio-tts-modal-1920x1028.png) | `61ae0ada…1063cf6f` | Maquette large, régénérée après la preuve §7 (empreinte actuelle). |
| [mockup/mockup-audio-tts-compact-980x780.png](mockup/mockup-audio-tts-compact-980x780.png) | `0cbcc430…a0eb2871` | Maquette compacte, régénérée après la preuve §7 (empreinte actuelle). |

Le générateur `render-mockup.mjs` (suivi par git) produit les deux PNG/SVG de façon déterministe : `node design/native-desktop-mockups/audio-tts-generation-2026-11-09/render-mockup.mjs`.

### Limites assumées

- La capture `snapshot` n'encode **que le framebuffer egui** ; les pages CEF/WebView2 intégrées ne sont pas couvertes.
- Preuve **visuelle et d'état** uniquement : aucun clic, aucune audition Edge TTS ni génération n'a été qualifié par cette capture.
- Hauteurs de ligne egui ≈ 32 px avec `max_height(135.0)` : la capture live affiche environ 3,7 lignes (`Rémy`, `Vivienne · défaut`, `Denise` entières, `Ariane` coupée à mi-hauteur, `Charline` sous le bord du viewport), alors que les deux maquettes montrent les 4 mêmes lignes entièrement visibles avec `Charline` hors du viewport. Les deux rendus coupent donc la liste au même endroit à un arrondi de rendu près ; l'écart exact est visible dans l'image de comparaison.
- L'application est refermée depuis la capture (nouveau `agent-control.mjs status` : `running: false`, `sessions: []`) ; le PNG consigné ci-dessus reste la pièce d'origine, vérifiable par son sha256.

## 6. Preuve live de la modale popup et de son arrière-plan — 9 novembre 2026

La section 5 est antérieure à la transformation de la fenêtre en vraie modale. Depuis, `render_tts_generation_modal` utilise `egui::Modal` avec le jeton `BACKDROP` (`Color32::from_black_alpha(132)`) : voile noir translucide sur tout le `content_rect`, clic sur ce voile = fermeture, Escape = fermeture, et plus aucun clic ne traverse vers l'interface derrière.

Dossier de preuve : [live-proof/README.md](live-proof/README.md) — deux captures du framebuffer de la fenêtre réelle (modale ouverte, puis modale fermée par un clic réel à `(200, 400)`), le détail des quatre gestes testés en live, et la mesure du voile (ratio de luminance 0,4820–0,4825 sur trois régions hors panneau, pour 0,4824 attendu avec un alpha de 132).

Rappel utile pour la lecture de la section 7 : un clic envoyé à `(870, 468)` a fermé la modale pendant cette phase. C'est le comportement du voile mesuré ici, pas un défaut.

## 7. Preuve live de la section « État & Lecteur audio » et de l'audition — 9 novembre 2026

Les sections 5 et 6 couvraient la liste des voix et la coquille modale. Restait à qualifier le chemin `▶ Audition` et les lignes du résultat, que la capture de repos ne montre pas toutes.

### Source de vérité

- Exécutable : `native/track-content-desktop/target/debug/track-content-desktop.exe`, 74 429 952 octets, buildé à 19:02, sha256 `bf0a39ecc3a3d73aaa6066f124a061af97afe742f9531dea99cf42b31987a6e9` — le même que celui de la section 6.
- `tts_generation.rs` porte une date de modification de 19:00, antérieure au binaire : le code ci-dessous est bien celui qui rend ces pixels.
- `git diff -U0` sur ce fichier ne montre que des hunks dans `render_tts_generation_modal` (lignes 38-67 et 227) et un bloc `#[cfg(test)]` ajouté après la ligne 883. `render_status_section` (578-650) et `render_preview_controls` (652-729) ne sont pas touchées : leurs chaînes sont donc probantes telles quelles.
- Session live : `178ce543-e0ad-4421-8e99-99efb4e6ad03`, PID `23004`, viewport `1280 × 820`, `pixels_per_point = 1`.

### Audition réellement générée dans l'application

Un clic sur `▶ Audition` d'une ligne de voix a engagé le pipeline : `audio_tts_purpose` passe à `audition`, l'état traverse `preflight → generating → ready`, et le reçu `status` renvoie :

- `audio_tts_status: "ready"`, `audio_tts_error: null`
- `audio_tts_request_id: 110d2f4d-0b72-49f2-9ccd-a4c0223137e1`
- `audio_tts_result_path: …/Desktop/artifacts/voice/81f4caee6ffab719e55c64cb/tts-110d2f4d-0b72-49f2-9ccd-a4c0223137e1/narration.mp3` — fichier réellement présent, 52 128 octets, daté de 19:22.
- `audio_tts_notice: "Audition générée. Écoute puis insère si utile."`
- `audio_tts_voice: "female"`, `audio_tts_language: "auto"`, `audio_tts_profile: "natural"`
- `audio_tts_preview_completed: false`, `audio_tts_result_approved: false`

Une première tentative avait rendu `status: "error"` avec `edge_tts.exceptions.NoAudioReceived` affiché tel quel dans la modale. Deux sondes directes avec la même voix `fr-FR-VivienneMultilingualNeural` et la même prosodie `--rate +2%` ont produit des mp3 valides : l'échec était transitoire, côté service Microsoft, et la relance depuis l'application a réussi. Le paquet `edge-tts` de `.venv-tts` est déjà en 7.3.1.

### Le corps de la modale défile : la capture de repos ne suffisait pas

Mesure sur la capture de repos : à `x = 901`, la molette du `ScrollArea` est un aplat plus clair qui s'étend exactement de `y 261` à `y 567`, soit **307 px**. La piste elle-même n'est pas encodée dans le framebuffer (aucune colonne surélevée entre x 905 et x 918 à part le bord du cadre) : sa longueur totale, et donc le pourcentage visible, ne sont pas mesurables ici. Le dépassement de contenu, en revanche, est directement prouvé par les trois états observés du même corps — la vue de repos, la vue haute (`Étape vocale` et le haut du texte, absents de la vue de repos) et la vue basse (légende de position, bouton de validation, aide et notice, absents de la vue de repos). Deux événements `input/scroll` (`disposition: delivered_to_native_ui`) ont été injectés pour les obtenir :

| Geste | Effet | Capture | sha256 du PNG |
|---|---|---|---|
| `scroll (600, 400) delta_y +500` | ramené en haut du corps (`Étape vocale`, `Texte d'audition`, `134 / 1500 caractères`) | `live-proof/live-modal-scrolled-top-2026-11-09.png` | `0bac33a5…0d72d8c7` |
| `scroll (600, 400) delta_y -1200` | amené en bas du corps, toutes les lignes du résultat visibles | `live-proof/live-modal-scrolled-bottom-2026-11-09.png` | `34e9a17f…88083fd4` |

### Ce que la capture défilée en bas montre, ligne par ligne

1. `Audio généré et résultat vérifié. Écoute-le en entier avant validation.` — vert `COMMENT_RESOLVED`.
2. `Durée : 8.7 s`.
3. Transport : `Lire`, `Recommencer`, `Fermer l'écoute`.
4. Curseur de **volume** : piste courte, poignée en bout de piste, lecture `100`, libellé `Volume`.
5. Curseur de **position** : piste courte, poignée à gauche, lecture `0.00 s`, libellé `Position`.
6. `0.00 s / 8.69 s · lecture audio Desktop`.
7. `J'ai écouté et je valide cet audio` — bouton **désactivé** (texte `#6a6a72`).
8. `Le bouton de validation s'active à la fin de la lecture.`
9. `Audition générée. Écoute puis insère si utile.` — vert.
10. Pied : `Fermer`, `Générer l'audition` (accent), `Insérer dans la timeline` (désactivé).

### Écarts relevés par cette preuve, et corrections appliquées aux maquettes

- **Compteur de caractères** : le live rend `134 / 1500 caractères` (`format!("{count} / {max_chars} caractères")`, sans séparateur de milliers ni compte de mots). Les maquettes affichaient `142 / 1 500 caractères · 22 mots` → corrigé, et le second paragraphe ramené au texte réellement saisi (`… les relevés horodatés.`).
- **Curseurs** : les maquettes dessinaient une piste de seek pleine largeur portant `0.00 s / 8.70 s`, sans ligne `Position`. Le live a deux sliders courts distincts (`Volume`, `Position`) **plus** une légende séparée `0.00 s / 8.69 s · lecture audio Desktop` → corrigé dans les deux variantes.
- **Validation** : il manquait sous le slider de position la ligne d'aide `Le bouton de validation s'active à la fin de la lecture.` et la notice verte `Audition générée. Écoute puis insère si utile.` → ajoutées à la maquette large.
- **Hauteur du corps** : la maquette large empilait toutes les sections dans un cadre de 814 px ; le cadre passe à 866 px pour contenir le bloc résultat complet (boîte de 150 → 196 px, pied repoussé à 802 / 818).
- **Compacte** : à 980 × 780, le bloc résultat complet ne tient pas au-dessus du pied — ce que le live résout en rognant le contenu. La compacte reproduit maintenant cette coupe (le viewport s'arrête après la légende de position, avec la molette visible à droite et la mention explicite de la coupe) ; la maquette large reste la référence « contenu complet ».

### Files de preuve

| Fichier | Empreinte sha256 | Contenu |
|---|---|---|
| [live-proof/live-modal-scrolled-top-2026-11-09.png](live-proof/live-modal-scrolled-top-2026-11-09.png) | `0bac33a5…0d72d8c7` | Framebuffer complet, corps défilé en haut (1280 × 820). |
| [live-proof/live-modal-scrolled-bottom-2026-11-09.png](live-proof/live-modal-scrolled-bottom-2026-11-09.png) | `34e9a17f…88083fd4` | Framebuffer complet, corps défilé en bas (1280 × 820). |
| [live-modal-shell-2026-11-09.png](live-modal-shell-2026-11-09.png) | `8317121e…8c7b280e` | Capture de repos, avant défilement (copie de `70d7ec38…`). |
| [live-resultat-audio-2026-11-09.png](live-resultat-audio-2026-11-09.png) | `4e35c67b…f0d20672` | Section résultat live, recadrée (560 × 300). |
| [maquette-resultat-audio-2026-11-09.png](maquette-resultat-audio-2026-11-09.png) | `0329c594…875ba7b6` | Même zone dans la maquette large régénérée (540 × 300). |
| [comparaison-resultat-live-vs-maquette-2026-11-09.png](comparaison-resultat-live-vs-maquette-2026-11-09.png) | `e758ba17…131cd7c9` | Live en haut, maquette en bas (560 × 670). |
| [mockup/mockup-audio-tts-modal-1920x1028.svg](mockup/mockup-audio-tts-modal-1920x1028.svg) | `5b067c13…e18dfe4a` | Source vectorielle de la maquette large. |
| [mockup/mockup-audio-tts-compact-980x780.svg](mockup/mockup-audio-tts-compact-980x780.svg) | `c6f712a2…d03fafb2` | Source vectorielle de la maquette compacte. |

Régénérer : `node design/native-desktop-mockups/audio-tts-generation-2026-11-09/render-mockup.mjs`.

### Limites assumées

- La capture décrit le framebuffer egui uniquement.
- **L'audio n'a jamais été écouté jusqu'à sa fin** : `audio_tts_preview_completed` est resté `false`, donc le bouton `J'ai écouté et je valide cet audio` n'a été observé que désactivé. Son état activé, la validation et l'insertion sur la piste Voix ne sont pas qualifiés par cette preuve — la validation reste une décision éditoriale de l'utilisateur.
- Une seconde instance de l'application (PID `5108`) a été lancée par erreur pendant cette phase et arrêtée ; seule la session `178ce543…` / PID `23004` a servi aux captures.

## 8. Réglages vocaux repliables — demande du 10 novembre 2026

### Décision d’interface

- Ajouter **Réglages vocaux** dans la modale **Générer une voix TTS**, juste après **Profil de rendu** et avant l’état/résultat.
- Le groupe est replié par défaut et utilise le chevron egui natif. La ligne reste discrète avec le texte secondaire existant; aucun nouveau panneau ni écran n’est ajouté.
- Une fois ouvert, afficher six champs numériques en deux colonnes : **Cadence**, **Tonalité**, **Volume**, **Graves**, **Présence**, **Brillance**. Les six valeurs initiales de cette modale sont `0`.
- Bornes reprises de l’éditeur TTS existant : cadence `−30…30 %`, tonalité `−40…40 Hz`, volume `−20…20 %`, graves/présence/brillance `−6…6 dB`.
- Une sélection explicite d’un profil applique ses valeurs prédéfinies dans les champs; les changements manuels restent associés à la demande en cours.

### Contrat de génération

- Les réglages modifient le précontrôle Edge TTS envoyé pour l’audition et la génération complète. Les six clés existantes (`rate`, `pitch`, `volume`, `bass`, `presence`, `brilliance`) restent le contrat du runner; aucun moteur ni schéma de demande n’est ajouté.
- Modifier un réglage rend le résultat prêt obsolète et la narration complète exige une nouvelle audition écoutée et validée avec les mêmes valeurs.
- Cette valeur initiale à zéro concerne le générateur du Studio Audio; elle ne change pas les profils ou défauts du module **Voix**.

### Maquette et preuves

- Maquette pré-code des deux états : [mockup/mockup-tts-vocal-settings-2026-11-10.png](mockup/mockup-tts-vocal-settings-2026-11-10.png). L’image reprend les couleurs du thème, le profil existant, le chevron fermé/ouvert et les six champs à zéro.
- Maquettes de page actualisées : [large](mockup/mockup-audio-tts-modal-1920x1028.png) et [compacte](mockup/mockup-audio-tts-compact-980x780.png). Leur contenu TTS de référence reste celui du mockup antérieur; seule la nouvelle ligne repliée est ajoutée.
- La capture utilisateur jointe le 10 novembre est la référence visuelle immédiate de la modale. `agent-control.mjs status` a renvoyé `running: false`; son empreinte de build ne peut donc pas être confrontée à un framebuffer live durant cette modification. La preuve live du 9 novembre reste historique et ne remplace pas la revue post-build.
- Évaluation de la maquette : le volet fermé ajoute une seule ligne après les profils; l’état ouvert présente les six champs sans modifier le sélecteur de voix, le lecteur ni les actions de pied. La maquette est déterministe et n’est pas une capture de l’application.

### Implémentation et validation du 10 novembre

- État avant modification : l’éditeur audio possède déjà les clés de réglages et transporte le profil, les réglages et l’approbation dans les empreintes de demande; il manquait leur édition dans cette modale. Le chemin de préparation/génération réutilise le runner et sa vérification existants.
- Implémentation : `src/app/editing_studio_audio_ui/tts_generation.rs` place le volet repliable; `tts_settings.rs` rend les six contrôles en deux colonnes et normalise chaque clé absente à zéro. `editing_studio_audio_ui.rs` expose ces valeurs effectives au précontrôle et à la génération; un clic explicite sur un profil charge son préréglage.
- Le premier `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`, après l’ajout du volet, a réussi. Au nouvel audit du 10 novembre, le worktree a reçu entre-temps le déplacement de l’ancien écran Voix vers `app/voice_tts.rs`; la compilation actuelle échoue avec 10 erreurs d’intégration dans cette refonte (champs `VoiceTtsState` retirés encore utilisés, méthodes de comparaison/aperçu absentes et champs `VoiceTtsLoaded` incohérents). Aucun diagnostic ne vise `tts_settings.rs` ni les nouveaux points d’appel de réglages.
- `rustfmt --edition 2024 --check` passe sur le nouveau composant `tts_settings.rs`; `git diff --check` passe sur les fichiers concernés. Aucun test ni audio TTS n’a été lancé pour cette modification.
- `agent-control.mjs status` après la compilation indique `running: false` et aucune session Desktop. Une capture native post-build n’est donc pas disponible; la maquette déterministe ne prouve pas le framebuffer compilé. Aucun test ni audio TTS n’a été lancé pour cette modification.

## 9. Unification du parcours TTS — demande du 10 novembre 2026

### Analyse

La capture utilisateur montre deux étapes, **Audition de voix** et **Narration complète**, avec les mêmes commandes de langue, voix, profil et texte. Le code confirme que les deux étapes partagent déjà un seul `audio_tts_text` et la même préparation/génération TTS; le basculement change surtout le libellé, la limite (1 500 ou 20 000 caractères), le texte demandé et les gardes d’approbation. Le sélecteur de voix porte en plus un bouton **Audition** sur chaque ligne, alors que le pied de fenêtre propose déjà de générer une audition.

La duplication est donc surtout dans la présentation et les actions, mais les deux validations restent différentes : l’audition approuve une combinaison projet/voix/langue/profil/réglages; le résultat narratif doit être écouté entièrement et approuvé avant l’insertion. La proposition garde cette séquence et la rend visible dans un écran unique.

### Parcours unifié

- Un champ principal **Texte de narration** contient toujours le texte complet (maximum 20 000 caractères).
- **Extrait pour tester la voix** est replié par défaut et reprend automatiquement les 1 500 premiers caractères. L’utilisateur peut le personnaliser et revenir au début de la narration.
- Langue, voix, profil et réglages vocaux restent uniques. La liste de voix ne répète plus une action de génération par ligne; un bouton principal lance le test.
- Un indicateur non cliquable montre les trois étapes : tester et valider la voix, générer et valider la narration complète, insérer dans la timeline.
- L’approbation de la voix déverrouille la génération complète. L’insertion exige un résultat `narration`, son texte identique au champ complet, le même identifiant de demande que le résultat courant, un reçu correspondant au projet/but/empreinte attendus, une écoute terminée et l’approbation dans le projet courant. Un résultat `audition` n’est jamais insérable.
- Le lecteur désactive le curseur de position jusqu’à la première fin de lecture naturelle. Le contrôleur agent peut demander une validation, mais ne peut pas fabriquer l’état de lecture terminée; le lecteur local doit l’avoir atteint.

### Fichiers et maquettes pré-code

Les quatre états déterministes sont [test de voix](mockup/mockup-unified-flow-2026-11-10-test.png), [voix approuvée](mockup/mockup-unified-flow-2026-11-10-voice-approved.png), [narration à écouter](mockup/mockup-unified-flow-2026-11-10-narration-review.png) et [narration approuvée, prête à insérer](mockup/mockup-unified-flow-2026-11-10-narration-ready.png). Le rendu est généré par `render-unified-flow.mjs` à partir du shell de la maquette précédente. Le document [implementation-spec.md](implementation-spec.md#addendum--parcours-tts-unifié--10-novembre-2026) conserve la décision et les règles de transition.

Le contraste avec la capture reçue est direct : les deux boutons d’étape disparaissent au profit de la progression, le texte complet reste visible pendant le test et la rangée d’actions **Audition** est retirée du sélecteur. Les couleurs, le shell, le profil, les réglages et le lecteur reprennent la référence existante. Les états de maquette sont synthétiques et ne sont pas des captures de l’application.

### Implémentation et limites de vérification

Le formulaire unifié est rendu dans `native/track-content-desktop/src/app/editing_studio_audio_ui/tts_generation.rs`; `EditingStudioUiState` conserve séparément le texte complet et l’éventuel extrait personnalisé. Les actions de pied sélectionnent le but de la demande et réutilisent le pipeline existant. Le chemin agent fixe aussi explicitement le but `audition`. Le résultat de génération doit correspondre à la demande courante dans son projet, son identifiant, son empreinte et son but. La garde d’insertion vérifie le but du résultat et le texte complet dans le rendu comme dans `insert_audio_tts_into_timeline`, y compris lorsque l’action arrive par le contrôleur agent. L’écoute terminée est atteinte seulement depuis une lecture locale sans saut préalable; la commande de validation agent ne peut plus la simuler.

La compilation diagnostique `node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics` a réussi le 10 novembre 2026. Le bundle local est `74725f0673dcc9d046d9703b762f89be039f99ee7334a45834c4fe80b35ed138` (SHA-256 de l’exécutable : `12b0a6dbd0ed8327a8369e4b372bfb54fc3ddd4825e3fac85d0255858441857b`). `git diff --check` passe. Le contrôleur Desktop indique `running: false`; la revue post-build reste donc fondée sur la compilation et les maquettes déterministes, sans capture live ni génération audio revendiquée ici. Le bundle diagnostic n’a pas été activé.

### Audit correctif — 10 novembre 2026

La relecture du flux complet a révélé que la préparation effaçait `audio_tts_result_purpose` après le clic de génération. Le filtre de fin comparant ce champ au but de la demande rejetait donc chaque reçu; le build précédent avait vérifié la compilation, mais pas cette transition runtime. La préparation conserve désormais le but courant jusqu’à la réception du reçu.

L’audit a aussi resserré trois gardes : un changement de voix par le contrôleur invalide le résultat prêt (et est refusé pendant une génération); l’insertion recompare la voix/langue/profil/réglages à l’audition approuvée; et une composition sans piste **Voix/Voice** ne retombe plus sur sa première piste. La fin d’écoute TTS est reconnue à la position réellement terminée du lecteur, dont la tolérance WinMM est limitée à 1 ms pour la troncature de position. Le build `Build-AgentUpdate.mjs --diagnostics` après correction a réussi; bundle `096afe021feb5c5c7442bc82ac92e54ff8551203bbfabae96013a9cd8b1f30b2` (SHA-256 exécutable `b24351d270490d1553c92587cbd97b9a58720ea34434fe8a31ac5fa23804be4e`). `git diff --check` passe. Le contrôleur Desktop indique `running: false`; aucune capture live ni génération audio n’a été faite. Le build a émis un avertissement Rust non bloquant (`unused_mut` dans `script_ui.rs`).
