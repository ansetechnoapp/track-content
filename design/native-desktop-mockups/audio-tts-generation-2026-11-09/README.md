# Atelier Audio — Générer une voix TTS et l'insérer dans la timeline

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
