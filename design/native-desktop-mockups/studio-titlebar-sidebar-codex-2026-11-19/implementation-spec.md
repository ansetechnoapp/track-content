# Spécification d'implémentation — Barre de titre, Suppression sous-bandeau et Panneau Codex

## 1. Jetons visuels et dimensions (egui)

| Jeton / Propriété | Valeur visuelle | Équivalent Rust `egui::Color32` |
|---|---|---|
| **Fond général fenêtre** | `#141416` | `egui::Color32::from_rgb(20, 20, 22)` |
| **Barre de titre** | `#1E1E22` | `egui::Color32::from_rgb(30, 30, 34)` |
| **Rail d'activité gauche** | `#141416` | `egui::Color32::from_rgb(20, 20, 22)` |
| **Panneau latéral (Sidebar)** | `#18181C` | `egui::Color32::from_rgb(24, 24, 28)` |
| **Fond sélection active (Capsule)**| `#282830` | `egui::Color32::from_rgb(40, 40, 48)` |
| **Bordure sélection active** | `#383844` | `egui::Color32::from_rgb(56, 56, 68)` |
| **Séparateurs / Lignes fines** | `#26262B` | `egui::Color32::from_rgb(38, 38, 43)` |
| **Accent principal (Cyan)** | `#00C1CD` | `egui::Color32::from_rgb(0, 193, 205)` |
| **Accent surbrillance (Cyan vif)** | `#00E5FF` | `egui::Color32::from_rgb(0, 229, 255)` |
| **Texte principal** | `#F0F0F5` | `egui::Color32::from_rgb(240, 240, 245)` |
| **Texte secondaire** | `#B0B0BA` | `egui::Color32::from_rgb(176, 176, 186)` |
| **Texte discret / Labels** | `#7E7E8A` | `egui::Color32::from_rgb(126, 126, 138)` |

### Métriques d'agencement
- **Hauteur barre de titre** : `38.0` points.
- **Largeur rail d'activité** : `50.0` points.
- **Largeur panneau latéral** : `270.0` points (redimensionnable de `220.0` à `340.0`).
- **Hauteur des rangées d'arborescence** : `28.0` points.
- **Rayon de courbure des capsules (CornerRadius)** : `egui::CornerRadius::same(6)`.

---

## 2. Structure et modules cibles dans le code Rust

### A. Barre de titre native (`native/track-content-desktop/src/app/shell_ui.rs`)
Dans `application-window-titlebar` :
1. **Centre (Demande Image 5)** :
   - Remplacer l'espace vide de drag par un widget capsule centré :
     - Affiche l'icône de projet, le titre actif avec troncature automatique (`truncate()`), et un chevron `▾`.
     - Au clic ou au survol, ouvre le sélecteur rapide de projet (`active_project_selector` ou popup dédiée).
     - Conserve le comportement de drag de la fenêtre sur les zones libres adjacentes.
2. **Droite (Demande Image 6)** :
   - Insérer juste avant les boutons utilitaires de la fenêtre :
     - L'indicateur d'état `● Enregistré`.
     - Le bouton de disposition `[≡]` (`studio_view_visibility_control`).
     - Le bouton d'action cyan `[Exporter la timeline]` (`composition_export_button`).

### B. Suppression du sous-bandeau (`native/track-content-desktop/src/app/editing_studio_ui.rs`)
- Dans `editing_studio_ui.rs`, supprimer le rendu de la barre d'en-tête intermédiaire (`studio_project_heading`, les conteneurs horizontaux de sous-titres et la rangée d'onglets).
- Le moniteur de prévisualisation vidéo et le panneau latéral de médias démarrent immédiatement sous `application-window-titlebar`.

### C. Panneau latéral gauche (`native/track-content-desktop/src/app/project_selector_ui.rs` et `shell_ui.rs`)
1. **En-tête de panneau (Style Codex)** :
   - Remplacer `draw_global_workspace_selector` (gros bouton vert) par un titre textuel élégant avec chevron déroulant (`Track Content ▾`).
   - Ajouter à droite de l'en-tête les icônes de notification (cloche avec badge) et de recherche (loupe).
2. **Bouton d'action proéminent** :
   - Ajouter un bouton capsule `[+ Nouveau projet / montage]` au style sobre (fond `#222228`, contour `#32323A`, texte clair).
3. **Section Vues du Studio (Demande Image 4)** :
   - Intégrer la liste des 7 vues du Studio sous forme de liste cliquable :
     - Montage vidéo (`EditingStudioView::MontageVideo`)
     - Timeline (`EditingStudioView::Timeline`)
     - Texte & Script (`EditingStudioView::TextAudioWorkshop`)
     - Audio & Voix (`EditingStudioView::AudioWorkshop`)
     - Visuels (`EditingStudioView::ScriptVisuals`)
     - Frame sélectionnée (`EditingStudioView::FrameReview`)
     - Lecteur vidéo (`EditingStudioView::VideoReview`)
   - Chaque vue dispose d'une icône discrète, d'un libellé clair, et la vue courante utilise la capsule active `#282830` avec accent cyan `#00C1CD`.
4. **Arborescence des Projets (Style Codex)** :
   - Remplacer les boutons rectangulaires blancs actuels par une liste arborescente compacte :
     - Sections en accordéon : `Épinglés >`, `Projets ▾` (avec bouton d'ajout et options), `Récents >`.
     - Chaque projet affiche une icône de dossier `📁`, son numéro et son titre sur une seule ligne propre.
     - Le projet actif utilise une capsule sombre à bords arrondis (`#24242C`) et un point bleu de statut.
