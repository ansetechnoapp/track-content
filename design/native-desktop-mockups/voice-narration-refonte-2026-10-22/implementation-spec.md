# Spécification — Voix · Nettoyage et narration

## Portée et statut

- Surface : application Windows native Rust/eframe/egui, **module:voice**.
- Périmètre : une page, deux positions de défilement du même état chargé.
- Statut : disposition appliquée dans `native/track-content-desktop/src/app/voice_ui.rs`; audit typographique corrigé dans la source, mais pas encore recompilé ni recapturé. Les captures `post-build/` documentent le build précédent.
- Viewport : 1920 × 1032, 1 px par point, shell Windows natif visible.
- Projet affiché : **projet-3f424433-6d23-4ac7-8b78-56d34be295d7**; **draftId : aucune liaison**.
- Médias : les SVG/PNG `proposal-*` sont les explorations déterministes de la direction initiale; `post-build/` contient les captures du framebuffer egui après application.

## Sources vérifiées

### Capture et build

La session native répondait à **node native/track-content-desktop/agent-control.mjs status**. L’état initial était **Comparaison**; **navigate module:voice** a ouvert l’écran demandé sans changer de projet ni déclencher une action métier. La fenêtre a été capturée à 1920 × 1032 :

- Position haute : [baseline-current-top-1920x1032.png](references/baseline-current-top-1920x1032.png), SHA-256 **f339d29d1be7be52e3d59d1c3005513ac5abedd65c9e7306146a0548218d8308**.
- Position basse : [baseline-current-lower-1920x1032.png](references/baseline-current-lower-1920x1032.png), SHA-256 **2535db78d6d832f4be4c56adb264307bf27ad7aa70342a0e7efc695188e0239d**.
- Exécutable courant : **native/track-content-desktop/target/debug/track-content-desktop.exe**, SHA-256 **1455D83D11B61C274F71B6AFBDDE6F21DF7A152AC04956D33C4C0107B916E218**.
- Le binaire ci-dessus correspond aux captures baseline et précède les changements de cette refonte.

### Capture après application

La fenêtre de l’exécutable Debug a été contrôlée après le changement de `voice_ui.rs`, avec le panneau commun masqué pour obtenir la même pleine largeur que les captures de référence. Le projet actif n’a pas été changé. Les captures n’incluent aucune commande métier :

- Position haute : [voice-top-1920x1032.png](post-build/voice-top-1920x1032.png), SHA-256 **F6B788341A6AF376840594DE5C657629F5006BBA49CBFCE8D65DF90888716916**.
- Position basse : [voice-lower-1920x1032.png](post-build/voice-lower-1920x1032.png), SHA-256 **19732A833DF36FC2275C774041ED2C7E86DCD856FF93EB9D9334A9AAC687445A**.
- Exécutable Debug capturé : SHA-256 **3797538378A5E395232119538073DF01D43F5B6BCBEA8C24B6C846D765556246**; il contient la disposition appliquée décrite ici.
- Le framebuffer capture egui; il n’inclut pas le contenu de pages enfants CEF/WebView2. Aucun changement de projet, lecture audio, validation ou rejet n’a été effectué.

Les captures live reprennent les deux positions fournies par l’utilisateur. La barre de travail contient un onglet supplémentaire **Assembler Vidéo A + Vidéo B** déjà ouvert dans la session native; il est conservé dans les maquettes comme état du shell, sans changement de la page Voix.

### Propriétaires de l’interface

- **native/track-content-desktop/src/app/voice_ui.rs::voice_module_screen** : titre, contexte, revue, colonnes, profils, accordéon avancé, actions natives et historique.
- **voice_ui.rs::render_voice_review_center** : actualisation, état en attente, fichier et durée, avertissement, écoute, décisions et historique synchronisé.
- **voice_ui.rs::render_voice_profiles_import** : cases, sélection de fichiers, état vide, note MP3 et bouton conditionnel de création.
- **voice_ui.rs::render_voice_polish_import** : nettoyage avancé replié.
- **native/track-content-desktop/src/app/voice_tts_editor_ui.rs::render_voice_tts_editor** : étape TTS, texte, langue, voix, profil, six réglages numériques et boutons de préparation.
- **native/track-content-desktop/src/app/script_ui.rs::render_module_action_shortcuts** : **Actions natives déjà raccordées** et **Nettoyer un fichier audio local**.
- **native/track-content-desktop/src/voice_review.rs** : construction des états du registre partagé.

## Comparaison code–captures

| Zone | État observé | Correspondance après application |
|---|---|---|
| Shell et contexte | Onglet Voix actif; projet exact et aucun brouillon lié; rail et menus natifs visibles. Le sélecteur de projet est dans la barre supérieure. | Carte **Contexte Desktop** supprimée pour éviter de répéter le projet; le shell et l’onglet déjà ouvert restent inchangés. |
| Revue | **Actualiser**; aucune erreur ou chargement; narration Vivienne en attente; **v1.mp3**, **61.92 s**; écoute Desktop; avertissement complet; deux décisions; **Décisions synchronisées (3)** replié. | Rangée pleine largeur; actualisation alignée à droite; statut en attente mis en évidence par un repère et un filet ambre. Les décisions restent inchangées. |
| Création de profils | **Voix plus grave** et **Voix plus claire** cochées; aucune source; sélection de fichier active, dossier et création désactivés; note MP3 à 192 kbit/s. | Même état, mêmes libellés et mêmes activations. |
| Nettoyage avancé | **Nettoyer un enregistrement sans changer le timbre · outil avancé** replié. | Accordéon toujours replié, mêmes mots. |
| Edge TTS | **Audition courte** sélectionnée; **Narration complète** inactive; batch décoché; texte vide, **0 / 1 500 caractères · 0 mots**; langue **auto**, voix **female**, profil **natural**. | Mêmes contrôles et valeurs. |
| Réglages TTS | **Cadence · 2 %**, **Tonalité · 0 Hz**, **Volume · 0 %**, **Graves · 0 dB**, **Présence · 0 dB**, **Brillance · 0 dB**; deux actions de génération désactivées. | Les six réglages restent des champs numériques à incréments; aucune barre de réglage n’est substituée. Les actions restent désactivées. |
| Actions natives | **Actions natives déjà raccordées**, bouton actif **Nettoyer un fichier audio local**, texte expliquant les précontrôles et la confirmation Desktop. | Même action et même statut; le style ne suggère pas une exécution directe. |
| Historique | Aucune audition disponible; zéro élément sélectionné; préparation, lecture simultanée, arrêt et fermeture désactivés. | État vide et quatre commandes désactivées conservés. |

L’état chargé et en attente est visible dans le code et dans les deux captures fraîches. La session locale indisponible, le chargement, l’approbation, le rejet, l’audition enregistrée et la narration terminée existent comme états conditionnels, mais ne sont pas montrés dans les captures de cette demande. Aucun résultat audio fictif, waveform, lecteur intégré, métrique ou texte d’exemple n’est ajouté.

## Direction visuelle et mise en page appliquée

### Tokens

| Rôle | Règle appliquée |
|---|---|
| Fond, panneaux, textes et états | Tokens du thème actif `egui`; aucun thème ou palette de page imposé. |
| Statut en attente | Couleur d’avertissement du thème et repère latéral pour guider vers la décision à prendre. |
| Sélection TTS | Accent de sélection déjà défini dans le thème. |

La demande privilégie la hiérarchie et la disposition par rapport à un changement de palette. Les textes longs de la revue gardent la largeur disponible; l’avertissement reste lisible sans réduire les contrôles de décision.

### Organisation

1. Titre et description sur toute la largeur. Aucun panneau de contexte local : le projet actif se choisit une seule fois dans la barre supérieure.
2. Revue pleine largeur; le statut, le fichier et la durée, l’écoute, l’avertissement et les décisions gardent cet ordre. **Actualiser** est aligné à droite du titre de section.
3. Sous la revue, profils à gauche et éditeur Edge TTS à droite à partir de 1 280 points; sous ce seuil, la pile suit l’ordre profils, nettoyage avancé, Edge TTS.
4. Accordéon avancé encadré selon les visuels du thème et placé sous les profils.
5. La position basse garde le formulaire TTS, puis les actions natives, leur note d’aide et l’historique vide.

Les contrôles et textes ne sont pas déplacés hors de leur garde métier; aucun bouton n’est renommé ou supprimé. Les champs numériques restent des champs à incréments egui. La proposition ne redessine pas la page /tools.

## Motion d’interface conservé

| Déclencheur | Élément / intention | Timing et easing | Résultat et faisabilité |
|---|---|---|---|
| Changement d’étape **Audition courte** / **Narration complète** | Filet de sélection sous l’étape active. | 160 ms, **quadratic_out**. | Animation existante dans l’éditeur TTS; conservée. |
| Ouverture/fermeture du nettoyage avancé | Hauteur de l’accordéon. | Animation native egui. | Comportement standard conservé. |

La refonte ne rajoute pas d’animation de statut ni de transition de décision. Pas d’animation d’entrée décorative, de waveform animée ni de mouvement retardant la disponibilité d’un contrôle. Les captures statiques valident la disposition, pas les timings.

## Revue ImageGen et revue des maquettes finales

Outil utilisé : ImageGen intégré. L’image [exploration](explorations/imagegen-concept-v1.png) conserve l’organisation haute, les profils, la revue en attente et l’éditeur TTS. Elle ne couvre qu’un viewport, ce qui ne montre pas les six réglages, les actions natives et l’historique. Les microtextes produits par ImageGen ne sont pas la source exacte; cette image n’est pas le rendu final.

Les maquettes `proposal-*` sont composées par **render_mockups.mjs** et correspondent à la piste visuelle antérieure. L’utilisateur a ensuite précisé que la palette n’était pas la priorité et a signalé la carte de contexte comme redondante; ces visuels n’ont donc pas été appliqués tels quels. Les captures `post-build/` font foi pour la hiérarchie et la disposition implémentées. Aucun contenu métier n’a été inventé ou dupliqué.

## Mouvement restant à qualifier

- Le viewport étroit n’est pas représenté; le repli sous 1 280 points est déclaré par le code mais n’a pas été capturé dans ce lot.
- Les états d’erreur de session, de chargement et de succès n’ont pas été capturés dans cette session.
- `rustfmt --edition 2024 --check native/track-content-desktop/src/app/voice_ui.rs` passe; le binaire Debug qui contient la disposition appliquée a été ouvert et vérifié visuellement dans la fenêtre native. L’audit a repéré `●`, `✓` et `×` affichés comme carrés; ces glyphes ont été retirés des libellés dans le code source. La recompilation sous scheduler a expiré après 45 secondes faute de créneau CPU pendant la réservation durable CEF; aucun build supplémentaire ni contrôle visuel post-correction n’est revendiqué.
- Aucun test n’a été lancé. La revue n’a pas testé les états d’erreur, de chargement, de succès, le focus clavier ou la largeur étroite.
- Les captures `post-build/` montrent encore les carrés du build précédent. Dans la source corrigée, le statut et les boutons utilisent des libellés textuels sans ces glyphes; le résultat visuel de cette correction reste à confirmer après un build autorisé par le scheduler.
- Aucune lecture audio, validation ou décision de rejet n’a été effectuée.
