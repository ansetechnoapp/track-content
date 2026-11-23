# Fiche d'implementation — Atelier Audio : Generer une voix TTS

**Date** : 2026-11-09
**Maquette** : `design/native-desktop-mockups/audio-tts-generation-2026-11-09/mockup-audio-tts-workshop.html`

> Décision du 10 novembre 2026 : le module natif distinct « Voix · Nettoyage et narration » a été supprimé avec ses fichiers d’écran et son audition batch. Cette fiche concerne uniquement le TTS de **Montage vidéo**; ses anciennes références au module Voix ne doivent pas être réimplémentées.

---

## 1. Perimetre

Ajouter la generation de voix TTS directement dans l'atelier Audio natif (Rust/egui), sans quitter le montage. L'utilisateur saisit son texte, choisit une voix classee par langue/region, ecoute le resultat, puis decide de l'inserer ou non dans la timeline.

### Hors perimetre
- Nouveau moteur TTS (reutilisation d'Edge TTS via `audio.tts-preflight` et `audio.tts-generate`)
- Nouveau schema de persistance (les artefacts TTS restent dans leur stockage existant)
- Réintroduction du module natif historique « Voix · Nettoyage et narration », supprimé le 10 novembre 2026

---

## 2. Architecture des changements

### 2.1 Catalogue TTS partage (source unique de verite)

**Fichier** : `tools/tts-voice-catalog.mjs`

Le catalogue existe deja avec 16 voix (Henri inclus mais interdit). Il doit devenir la reference pour :
- Le runner Node.js (`tools/native-tts-runner.mjs`)
- Les schemas JSON v1/v2
- L'UI Rust (egui)
- L'UI React (voice-polish-panel.tsx)

**Actions** :
1. Exporter une constante `TTS_ALLOWED_VOICES` (15 voix, sans Henri)
2. Ajouter une fonction `getVoicesByLanguageRegion()` pour le classement UI
3. S'assurer que `TTS_FORBIDDEN_VOICE_KEYS` et `TTS_FORBIDDEN_VOICE_IDS` sont respectes cote Rust

### 2.2 Schéma JSON individuel

**Fichier utilisé** :
- `native/track-content-desktop/schemas/voice-tts-request.v1.schema.json`

Le schéma batch v2 a été supprimé avec l’ancien écran Voix le 10 novembre 2026.

**Changement** : Etendre l'enum `voice` de `["male", "female", "henri"]` a :
```json
{
  "voice": {
    "enum": [
      "male", "female", "denise", "ariane", "charline",
      "male", "female"
    ]
  }
}
```

**Note** : Les cles `male`/`female` sont resolues selon la langue. Le schema doit accepter toutes les cles du catalogue, mais le runner valide la coherence voix/langue.

### 2.3 Module UI TTS dans l'atelier Audio

**Nouveau fichier** : `native/track-content-desktop/src/app/editing_studio_audio_ui/tts_generation.rs`

Ce module contient :
- `TtsGenerationModal` : etat de la fenetre modale
- `render_tts_generation_modal()` : rendu egui de la fenetre
- `TtsVoiceSelector` : selecteur de voix avec recherche et classement
- `TtsProfileSelector` : selecteur de profil (Naturelle, Chaleureuse, Claire, Dynamique)
- `TtsGenerationStatus` : etat de generation (idle, preflight, generating, ready, error)

### 2.4 Integration dans le panneau Sources

**Fichier** : `native/track-content-desktop/src/app/editing_studio_audio_ui/sources.rs`

**Changements** :
1. Ajouter un bouton "+ Generer une voix TTS" dans l'etat vide (ligne 146-163)
2. Ajouter le meme bouton au-dessus de la liste de clips existants
3. Clic → ouvre la modale TTS (etat dans `EditingStudioUiState`)

**Décision ultérieure du 22 novembre 2026** : le raccourci Sources décrit ci-dessus est retiré à la demande de l’utilisateur. L’accès au générateur passe par l’onglet **Voix** du panneau Audio; le formulaire et le pipeline TTS restent disponibles. Voir la maquette de retrait dans le [README](README.md#décision-du-22-novembre-2026--retrait-du-raccourci-sources).

### 2.5 Etat UI

**Fichier** : `native/track-content-desktop/src/app/app_state.rs`

Ajouter dans `EditingStudioUiState` :
```rust
pub audio_tts_modal_open: bool,
pub audio_tts_text: String,
pub audio_tts_language: String,  // "auto", "fr", "en", "es", "it", "de", "pt"
pub audio_tts_voice: String,     // "male", "female", "denise", etc.
pub audio_tts_profile: String,   // "natural", "warm", "clear", "dynamic"
pub audio_tts_settings: HashMap<String, i32>,  // rate, pitch, volume, etc.
pub audio_tts_status: TtsGenerationStatus,
pub audio_tts_result_path: Option<String>,
pub audio_tts_result_duration_us: Option<i64>,
```

### 2.6 Generation TTS

**Flux** :
1. L'utilisateur saisit le texte et choisit langue/voix/profil
2. Clic "Generer l'audition" → Rust ecrit une requete v1 dans `agent-inputs/`
3. Rust declenche `audio.tts-preflight` via le systeme de scripts
4. Apres preflight reussi → Rust declenche `audio.tts-generate`
5. Le runner Node.js produit le MP3 + SRT + rapport JSON
6. Rust valide les artefacts et les enregistre dans SQLite
7. L'UI affiche le lecteur de preview avec le resultat

**Réutilisation actuelle** : les fonctions de préparation TTS individuel sont isolées dans `native/track-content-desktop/src/app/voice_tts.rs` et restent appelées par **Montage vidéo**. Elles partagent l’empreinte de demande et la validation d’audition sans conserver l’ancienne page Voix.

### 2.7 Insertion dans la timeline

**Fichier** : `native/track-content-desktop/src/editing_studio/composition.rs`

**Methode existante** : `insert_asset_clip()` (lignes 908-999)

**Flux d'insertion** :
1. Apres generation reussie, le bouton "Inserer dans la timeline" devient actif
2. Clic → appelle `insert_asset_clip()` avec :
   - `asset_id` : chemin du MP3 TTS
   - `track_id` : piste "Voix" (row 1 dans la timeline)
   - `kind` : `AudioClipKind::Voiceover`
   - `start_us` : position de la tete de lecture
   - `narration_text` : texte saisi dans la modale
3. Si la piste est verrouillee ou la composition invalide → message d'erreur, pas d'insertion
4. Si chevauchement → la logique existante ajuste la position et affiche l'heure reelle
5. Le nouveau clip est selectionne automatiquement
6. L'annulation via Ctrl+Z fonctionne (snapshot avant insertion)

---

## 3. Classement des voix par langue et region

### 3.1 Structure de donnees

```rust
pub struct TtsVoiceEntry {
    pub key: &'static str,           // "male", "female", "denise", etc.
    pub edge_id: &'static str,       // "fr-FR-VivienneMultilingualNeural"
    pub label: &'static str,         // "Vivienne"
    pub language: &'static str,      // "fr"
    pub region: &'static str,        // "France"
    pub gender: &'static str,        // "Feminine"
    pub is_default: bool,            // true pour Vivienne en fr, female en autres langues
}

pub const TTS_VOICES: &[TtsVoiceEntry] = &[
    // Francais — France
    TtsVoiceEntry { key: "male", edge_id: "fr-FR-RemyMultilingualNeural", label: "Remi", language: "fr", region: "France", gender: "Masculine", is_default: false },
    TtsVoiceEntry { key: "female", edge_id: "fr-FR-VivienneMultilingualNeural", label: "Vivienne", language: "fr", region: "France", gender: "Masculine", is_default: true },
    TtsVoiceEntry { key: "denise", edge_id: "fr-FR-DeniseNeural", label: "Denise", language: "fr", region: "France", gender: "Feminine", is_default: false },
    // Francais — Suisse romande
    TtsVoiceEntry { key: "ariane", edge_id: "fr-CH-ArianeNeural", label: "Ariane", language: "fr", region: "Suisse", gender: "Feminine", is_default: false },
    // Francais — Belgique
    TtsVoiceEntry { key: "charline", edge_id: "fr-BE-CharlineNeural", label: "Charline", language: "fr", region: "Belgique", gender: "Feminine", is_default: false },
    // Anglais — Etats-Unis
    TtsVoiceEntry { key: "male", edge_id: "en-US-AndrewMultilingualNeural", label: "Andrew", language: "en", region: "Etats-Unis", gender: "Male", is_default: false },
    TtsVoiceEntry { key: "female", edge_id: "en-US-AvaMultilingualNeural", label: "Ava", language: "en", region: "Etats-Unis", gender: "Female", is_default: true },
    // Espagnol — Espagne
    TtsVoiceEntry { key: "male", edge_id: "es-ES-AlvaroNeural", label: "Alvaro", language: "es", region: "Espagne", gender: "Masculina", is_default: false },
    TtsVoiceEntry { key: "female", edge_id: "es-ES-ElviraNeural", label: "Elvira", language: "es", region: "Espagne", gender: "Femenina", is_default: true },
    // Italien — Italie
    TtsVoiceEntry { key: "male", edge_id: "it-IT-GiuseppeMultilingualNeural", label: "Giuseppe", language: "it", region: "Italie", gender: "Maschile", is_default: false },
    TtsVoiceEntry { key: "female", edge_id: "it-IT-IsabellaNeural", label: "Isabella", language: "it", region: "Italie", gender: "Femminile", is_default: true },
    // Allemand — Allemagne
    TtsVoiceEntry { key: "male", edge_id: "de-DE-FlorianMultilingualNeural", label: "Florian", language: "de", region: "Deutschland", gender: "Mannlich", is_default: false },
    TtsVoiceEntry { key: "female", edge_id: "de-DE-SeraphinaMultilingualNeural", label: "Seraphina", language: "de", region: "Deutschland", gender: "Weiblich", is_default: true },
    // Portugais — Bresil
    TtsVoiceEntry { key: "male", edge_id: "pt-BR-AntonioNeural", label: "Antonio", language: "pt", region: "Brasil", gender: "Masculina", is_default: false },
    TtsVoiceEntry { key: "female", edge_id: "pt-BR-FranciscaNeural", label: "Francisca", language: "pt", region: "Brasil", gender: "Feminina", is_default: true },
];
```

### 3.2 Filtrage UI

- Si langue = "auto" ou "fr" → afficher les 5 voix francaises (Remi, Vivienne, Denise, Ariane, Charline)
- Si langue = "en" → afficher Andrew, Ava
- Si langue = "es" → afficher Alvaro, Elvira
- Si langue = "it" → afficher Giuseppe, Isabella
- Si langue = "de" → afficher Florian, Seraphina
- Si langue = "pt" → afficher Antonio, Francisca

### 3.3 Recherche

- Champ de recherche en haut du selecteur de voix
- Filtrage en temps reel sur `label`, `region`, `gender`
- Aucun resultat → message "Aucune voix trouvee"

### 3.4 Audition rapide

- Bouton ▶ a droite de chaque voix
- Genere un extrait court (5 secondes du texte saisi) avec cette voix
- Permet de comparer les voix avant de lancer la generation complete

---

## 4. Profils de rendu

Les profils sont **separés des voix** et s'appliquent a toutes les voix.

| Profil | Rate | Pitch | Volume | Bass | Presence | Brilliance |
|--------|------|-------|--------|------|----------|------------|
| Naturelle | 0 | 0 | 0 | 0 | 0 | 0 |
| Chaleureuse | -5 | -10 | +5 | +3 | -1 | -2 |
| Claire | +5 | +5 | 0 | -1 | +2 | +3 |
| Dynamique | +10 | +15 | +10 | +2 | +3 | +4 |

**UI** : Selecteur segmente (4 options) au-dessus des reglages.

**Audition individuelle uniquement** : le comparatif batch à quatre profils et son schéma v2 ont été retirés avec l’ancien écran Voix.

---

## 5. Flux de validation

### 5.1 Preflight

1. L'utilisateur clique "Generer l'audition"
2. Rust ecrit la requete v1 dans `agent-inputs/`
3. Rust declenche `audio.tts-preflight`
4. Le runner Node.js verifie :
   - Python et edge-tts installes
   - FFmpeg disponible
   - Espace disque suffisant
   - Voix disponible pour la langue choisie
5. Rust recoit le receipt et l'affiche dans l'UI

### 5.2 Generation

1. Apres preflight reussi, l'utilisateur clique "Lancer la generation"
2. Rust declenche `audio.tts-generate`
3. Le runner Node.js :
   - Appelle `edge-tts-word-sync.py` pour generer le MP3 + SRT
   - Applique les filtres FFmpeg (tone, bass, presence, brilliance)
   - Produit un rapport JSON
4. Rust valide les artefacts (SHA-256, duree, format)
5. Rust enregistre dans SQLite
6. L'UI affiche le lecteur de preview

### 5.3 Audition avant narration

- Si l'utilisateur veut generer une narration complete (> 1500 caracteres)
- Il doit d'abord generer et valider une audition
- La signature de l'audition approuvee est stockee dans `tts_approved_signature`
- La narration complete reference cette signature via `approved_audition_request_id`

---

## 6. Insertion dans la timeline

### 6.1 Conditions

- Generation TTS reussie
- Composition active valide
- Piste "Voix" (row 1) presente et non verrouillee
- Chemin du MP3 TTS connu

### 6.2 Action

1. L'utilisateur clique "Inserer dans la timeline"
2. Rust appelle `composition.insert_asset_clip()` avec :
   ```rust
   InsertAssetClipParams {
       asset_path: tts_result.mp3_path,
       track_id: "voice".to_string(),
       kind: AudioClipKind::Voiceover,
       start_us: workspace.playhead_position_us,
       narration_text: editor_ui.audio_tts_text.clone(),
       gain: 1.0,
   }
   ```
3. Si la position chevauche un clip existant → ajustement automatique
4. Le nouveau clip est selectionne
5. La modale reste ouverte (l'utilisateur peut fermer manuellement)

### 6.3 Echec d'insertion

- Si la piste est verrouillee → message "Piste Voix verrouillee, deverrouillez-la pour inserer"
- Si la composition est invalide → message "Composition modifiee, rechargez-la"
- Si l'import echoue → message "Echec de l'import du fichier audio"
- Dans tous les cas, le resultat TTS reste disponible (pas de suppression)

### 6.4 Annulation

- Ctrl+Z apres insertion → supprime le clip ajoute (snapshot avant insertion)
- Ctrl+Y → retablit le clip

---

## 7. Tests

### 7.1 Tests unitaires

**Fichier** : `native/track-content-desktop/src/editing_studio/tts_catalog.rs` (nouveau)

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allowed_voices_count() {
        assert_eq!(TTS_VOICES.len(), 15);
    }

    #[test]
    fn test_henri_excluded() {
        assert!(!TTS_VOICES.iter().any(|v| v.label == "Henri"));
    }

    #[test]
    fn test_french_voices_by_region() {
        let french = TTS_VOICES.iter().filter(|v| v.language == "fr").collect::<Vec<_>>();
        assert_eq!(french.len(), 5);
        assert!(french.iter().any(|v| v.region == "France"));
        assert!(french.iter().any(|v| v.region == "Suisse"));
        assert!(french.iter().any(|v| v.region == "Belgique"));
    }

    #[test]
    fn test_default_voices() {
        let defaults = TTS_VOICES.iter().filter(|v| v.is_default).collect::<Vec<_>>();
        assert_eq!(defaults.len(), 6);  // 1 par langue
    }

    #[test]
    fn test_voice_language_coherence() {
        for voice in TTS_VOICES {
            if ["denise", "ariane", "charline"].contains(&voice.key) {
                assert_eq!(voice.language, "fr", "Voix {} uniquement en francais", voice.label);
            }
        }
    }
}
```

### 7.2 Tests d'insertion

**Fichier** : `native/track-content-desktop/src/editing_studio/composition.rs` (tests existants a etendre)

```rust
#[test]
fn test_insert_tts_clip_at_playhead() {
    let mut comp = Composition::default();
    comp.playhead_position_us = 5_000_000;  // 5 secondes
    let result = comp.insert_tts_clip(
        "path/to/tts.mp3",
        AudioClipKind::Voiceover,
        "Texte de test",
    );
    assert!(result.is_ok());
    let clip = comp.audio_clips.last().unwrap();
    assert_eq!(clip.start_us, 5_000_000);
    assert_eq!(clip.narration_text, "Texte de test");
}

#[test]
fn test_insert_tts_clip_locked_track() {
    let mut comp = Composition::default();
    comp.set_track_locked("voice", true);
    let result = comp.insert_tts_clip(
        "path/to/tts.mp3",
        AudioClipKind::Voiceover,
        "Texte de test",
    );
    assert!(result.is_err());
}

#[test]
fn test_insert_tts_clip_overlap() {
    let mut comp = Composition::default();
    comp.insert_tts_clip("path/to/clip1.mp3", AudioClipKind::Voiceover, "Clip 1").unwrap();
    comp.playhead_position_us = 2_000_000;  // Chevauche clip1 (0-5s)
    let result = comp.insert_tts_clip("path/to/clip2.mp3", AudioClipKind::Voiceover, "Clip 2");
    assert!(result.is_ok());
    let clip2 = comp.audio_clips.last().unwrap();
    assert!(clip2.start_us >= 5_000_000);  // Ajuste apres clip1
}

#[test]
fn test_insert_tts_clip_undo_redo() {
    let mut comp = Composition::default();
    let initial_count = comp.audio_clips.len();
    comp.insert_tts_clip("path/to/tts.mp3", AudioClipKind::Voiceover, "Texte").unwrap();
    assert_eq!(comp.audio_clips.len(), initial_count + 1);
    comp.undo();
    assert_eq!(comp.audio_clips.len(), initial_count);
    comp.redo();
    assert_eq!(comp.audio_clips.len(), initial_count + 1);
}
```

### 7.3 Tests d'integration

**Fichier** : `native/track-content-desktop/tests/audio_tts_integration.rs` (nouveau)

```rust
#[test]
fn test_full_tts_workflow() {
    // 1. Ouvrir l'atelier Audio
    // 2. Cliquer "+ Generer une voix TTS"
    // 3. Saisir le texte
    // 4. Choisir langue = "fr", voix = "Vivienne", profil = "Naturelle"
    // 5. Cliquer "Generer l'audition"
    // 6. Verifier preflight reussi
    // 7. Verifier generation reussie
    // 8. Verifier lecteur de preview affiche
    // 9. Cliquer "Inserer dans la timeline"
    // 10. Verifier clip ajoute sur piste Voix a la tete de lecture
    // 11. Verifier clip selectionne
    // 12. Ctrl+Z
    // 13. Verifier clip supprime
}
```

---

## 8. Fichiers a modifier

### 8.1 Nouveau

| Fichier | Description |
|---------|-------------|
| `native/track-content-desktop/src/app/editing_studio_audio_ui/tts_generation.rs` | Module UI TTS dans l'atelier Audio |
| `native/track-content-desktop/src/editing_studio/tts_catalog.rs` | Catalogue TTS Rust (miroir de `tts-voice-catalog.mjs`) |
| `native/track-content-desktop/tests/audio_tts_integration.rs` | Tests d'integration |

### 8.2 Modifie

| Fichier | Changement |
|---------|------------|
| `tools/tts-voice-catalog.mjs` | Exporter `TTS_ALLOWED_VOICES` et `getVoicesByLanguageRegion()` |
| `native/track-content-desktop/schemas/voice-tts-request.v1.schema.json` | Etendre enum `voice` |
| `native/track-content-desktop/src/app/app_state.rs` | Ajouter etat TTS dans `EditingStudioUiState` |
| `native/track-content-desktop/src/app/editing_studio_audio_ui.rs` | Declarer module `tts_generation` |
| `native/track-content-desktop/src/app/editing_studio_audio_ui/sources.rs` | Ajouter bouton "+ Generer une voix TTS" |
| `native/track-content-desktop/src/editing_studio/composition.rs` | Methode `insert_tts_clip()` |
| `native/track-content-desktop/src/app.rs` | Reutiliser logique TTS existante |
| `tools/native-tts-runner.mjs` | Limiter le runner natif au schéma individuel v1 |

### 8.3 État après la décision du 10 novembre 2026

| Fichier | Raison |
|---------|--------|
| `native/track-content-desktop/src/app/voice_tts_editor_ui.rs` | Écran supprimé; le fichier n’existe plus |
| `native/track-content-desktop/src/app/voice_ui.rs` | Écran supprimé; le fichier n’existe plus |
| `native/track-content-desktop/src/app/voice_tts.rs` | Fonctions TTS individuelles conservées pour **Montage vidéo** |
| `tools/native-tts-runner.mjs` | Contrat v1 individuel conservé; traitement batch v2 supprimé |
| `app/components/voice-polish-panel.tsx` | UI React, non concernee par l'atelier Audio natif |

---

## 9. Dependencies

### 9.1 Existantes (reutilisees)

- `edge-tts` (Python) via `tools/edge-tts-word-sync.py`
- `FFmpeg` pour le post-traitement audio
- `audio.tts-preflight` et `audio.tts-generate` via le systeme de scripts
- `insert_asset_clip()` dans `composition.rs`
- Gestion undo/redo existante

### 9.2 Nouvelles

Aucune. Tous les composants necessaires existent deja.

---

## 10. Risques et mitigations

| Risque | Mitigation |
|--------|------------|
| Henri selectionne malgre l'interdiction | Validation cote runner + UI filtre |
| Voix non disponible pour la langue | `resolveTtsVoice()` leve une erreur |
| Chevauchement a l'insertion | Logique existante dans `insert_asset_clip()` |
| Piste verrouillee | Message d'erreur clair, pas d'insertion |
| Composition invalide | Verification avant insertion, message d'erreur |
| Echec de generation | Artefacts non supprimes, utilisateur peut reessayer |
| Espace disque insuffisant | Preflight verifie avant generation |

---

## 11. Validation finale

### 11.1 Tests unitaires

```bash
cd native/track-content-desktop
cargo test --lib tts_catalog
cargo test --lib composition::tests::insert_tts
```

### 11.2 Tests d'integration

```bash
cargo test --test audio_tts_integration
```

### 11.3 Verification UI

- Lancer l'application Desktop
- Ouvrir un projet avec l'atelier Audio
- Verifier a **1920 × 1032** (layout complet)
- Verifier a **980 × 780** (layout compact)
- Parcours complet :
  1. Clic "+ Generer une voix TTS"
  2. Saisie texte
  3. Selection langue/voix/profil
  4. Audition rapide (bouton ▶)
  5. Generation de l'audition
  6. Ecoute du resultat
  7. Validation de l'audition
  8. Generation de la narration complete
  9. Ecoute du resultat final
  10. Insertion dans la timeline
  11. Verification du clip sur piste Voix
  12. Annulation (Ctrl+Z)
  13. Retablissement (Ctrl+Y)

### 11.4 Verification des schemas

```bash
# Valider qu'une requete avec toutes les voix passe le schema
node tools/validate-tts-schemas.js
```

---

## 12. Livrables

- [ ] Maquette HTML (fait)
- [ ] Catalogue TTS Rust (`tts_catalog.rs`)
- [ ] Module UI TTS (`tts_generation.rs`)
- [ ] Bouton dans Sources (`sources.rs`)
- [ ] Methode `insert_tts_clip()` (`composition.rs`)
- [ ] Schemas JSON mis a jour
- [ ] Tests unitaires
- [ ] Tests d'integration
- [ ] Verification UI aux deux resolutions
- [ ] Documentation utilisateur (optionnel)

---

## 13. Notes d'implementation

### 13.1 Coherence des catalogues

Le catalogue Rust (`tts_catalog.rs`) doit etre **parfaitement synchronise** avec le catalogue Node.js (`tts-voice-catalog.mjs`). Envisager un script de generation automatique a partir d'une source unique (YAML ou JSON).

### 13.2 Reutilisation du code existant

Le code TTS individuel réutilisé par **Montage vidéo** est regroupé dans `native/track-content-desktop/src/app/voice_tts.rs`. Ne pas créer une seconde page Voix ni restaurer le comparatif batch supprimé.

### 13.3 Performance

La generation TTS est asynchrone (via le systeme de scripts). L'UI ne doit pas bloquer pendant la generation. Utiliser `ctx.request_repaint()` pour les mises a jour de statut.

### 13.4 Accessibilité

- Contraste AA respecte (voir test dans `editing_studio_theme.rs`)
- Navigation au clavier complete (Tab, Entree, Echap)
- Messages d'erreur clairs et actionnables

---

**Fin de la fiche d'implementation**

## Addendum — réglages vocaux dans la modale Audio (10 novembre 2026)

La modale **Générer une voix TTS** reprend les six ajustements Edge TTS sous un groupe `Réglages vocaux`, inséré après `Profil de rendu`. Le groupe est fermé par défaut; le chevron affiche/masque les champs. Les valeurs initiales de cette modale sont toutes zéro. Champs numériques et bornes : cadence `−30…30 %`, tonalité `−40…40 Hz`, volume `−20…20 %`, graves, présence et brillance `−6…6 dB`.

Les valeurs sont transmises à l’audition et à la narration par les clés déjà consommées par `audio.tts-preflight` et `audio.tts-generate`. Elles appartiennent à l’empreinte d’approbation : toute modification invalide le résultat précédent et impose une nouvelle audition validée avant une narration complète. Les valeurs par défaut s’appliquent à l’atelier **Audio / Montage vidéo**; aucun défaut n’est maintenu pour l’écran natif supprimé.

Maquette déterministe des deux états : `mockup/mockup-tts-vocal-settings-2026-11-10.png`. Elle illustre la disposition; elle ne prouve pas le rendu post-build.

## Addendum — parcours TTS unifié (10 novembre 2026)

La fenêtre Audio présente maintenant une seule page et une progression non cliquable : test de voix → narration complète → timeline. **Texte de narration** reste le texte complet (20 000 caractères maximum) dans tous les états. L’extrait de test est un état facultatif séparé; tant qu’il n’est pas personnalisé, il est calculé à partir des 1 500 premiers caractères du texte complet. Le sélecteur de voix ne lance plus une génération depuis chaque ligne; le bouton principal lance le test du choix courant.

Le premier résultat doit être lu en entier puis validé comme audition. Le curseur de position reste bloqué jusqu’à une fin de lecture naturelle; une commande agent peut demander la validation, sans forcer l’état d’écoute terminée. Cette validation approuve le projet et la signature voix/langue/profil/réglages, et déverrouille la génération du texte complet. La narration complète doit ensuite être lue en entier et validée à son tour. Seul un résultat dont le but est `narration`, dont le texte correspond au champ complet et dont le projet, l’identifiant, l’empreinte et le but du reçu correspondent à la demande courante peut être inséré. Cette garde est présente dans l’éligibilité UI et dans le gestionnaire d’insertion, y compris pour les commandes agent. Les étapes n’ajoutent ni moteur ni schéma de génération.

Maquettes déterministes pré-code : `mockup/mockup-unified-flow-2026-11-10-{test,voice-approved,narration-review,narration-ready}.png`; source : `render-unified-flow.mjs`. Comparaison et preuves sont consignées dans la [fiche de conception, section 9](README.md#9-unification-du-parcours-tts--demande-du-10-novembre-2026). La capture utilisateur de départ documente le rendu antérieur; faute de session live, elle ne peut pas confirmer le build courant.
