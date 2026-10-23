# Spécification — Voix · Nettoyage et narration

## Portée et statut

- Surface : logiciel natif Rust/eframe/egui, `module:voice`; la page web `/tools` n’est pas redessinée.
- Demande : refonte ciblée du seul écran Voix, d’après les trois captures jointes.
- État : maquettes de proposition, non approuvées pour implémentation. Une capture fraîche du build courant manque.
- Viewport des maquettes : 1920 × 1080, shell Windows natif visible, page en thème clair avec une zone de revue sombre.
- Images : `proposal-main-loaded.png`, `proposal-main-session-error.png`, `proposal-lower-scroll.png`; leurs sources SVG et le rendu reproductible sont dans ce dossier.

## Preuves et comparaison code–captures

### Captures utilisateur

Les fichiers de référence sont `references/user-capture-01.png`, `user-capture-02.png` et `user-capture-03.png`. Le build indiqué par ces images n’est pas identifié.

- **Capture 1** : titre et contexte Desktop, choix Vivienne en attente, puis carte principale **Nettoyer un enregistrement importé** et éditeur TTS. Elle montre la composition antérieure de la page.
- **Capture 2** : chargement du registre et erreur **Session Desktop locale indisponible**, choix Vivienne toujours en attente, carte **Créer deux versions de ma voix**, options cochées **Voix plus grave** et **Voix plus claire**, nettoyage avancé replié et éditeur TTS. Les actions dépendantes restent désactivées sans source ou texte.
- **Capture 3** : fin du formulaire TTS, **Actions natives déjà raccordées**, bouton **Nettoyer un fichier audio local**, puis **Historique et comparaison simultanée** sans auditions et commandes de comparaison désactivées.

### Code actuel

Propriétaires vérifiés :

- `native/track-content-desktop/src/app/voice_ui.rs::voice_module_screen` compose l’en-tête, le contexte, la revue, les deux profils, l’accordéon de nettoyage avancé, l’historique et les résultats conditionnels.
- `voice_ui.rs::render_voice_review_center` rend le chargement, l’erreur, les demandes en attente, l’écoute Desktop, les décisions et l’accordéon **Décisions synchronisées**. `native/track-content-desktop/src/voice_review.rs` construit le message de session locale indisponible.
- `voice_ui.rs::render_voice_profiles_import` contient les deux cases, les sélecteurs de prise et de dossier, l’état vide, la note MP3 et l’action de création. `render_voice_polish_import` reste dans l’accordéon **Nettoyer un enregistrement sans changer le timbre · outil avancé**.
- `native/track-content-desktop/src/app/voice_tts_editor_ui.rs::render_voice_tts_editor` possède les étapes d’audition/narration, le mode batch, le texte, la langue, la voix, le profil, les six `DragValue`, le précontrôle et l’action de génération.
- `native/track-content-desktop/src/app/script_ui.rs::render_module_action_shortcuts` fournit les actions natives filtrées par garde, dont **Nettoyer un fichier audio local** dans l’état montré.

### Écarts constatés

La capture 1 est périmée pour la hiérarchie de la colonne gauche : le code courant présente **Créer deux versions de ma voix**; le nettoyage sans changement de timbre reste disponible dans l’accordéon avancé. Les captures 2 et 3 montrent cette composition plus récente. La ligne d’erreur de la capture 2 appartient au centre natif de revue; dans le code, elle est rendue avant l’élément en attente. L’image ImageGen exploratoire la plaçait après toute la carte de revue; la maquette finale corrige ce point.

La session Desktop n’est pas ouverte (`agent-control status` : `running: false`). Aucune capture native récente du code courant, aucun build matching et aucun état de clic/audio n’ont été observés. Les captures utilisateur prouvent seulement les pixels qu’elles montrent. Les propositions ne sont donc pas qualifiées de fidélité vérifiée.

## Hiérarchie et mise en page proposées

1. Conserver le shell natif observé : barre de titre et menus, sélecteur **Espace**, projet actif **Une minute pour commencer**, bouton **+**, onglets et rail d’icônes. Le contenu de la page reçoit une composition distincte.
2. Garder le titre et **Contexte Desktop** côte à côte, avec `projectId` et `draftId` exacts de l’état visible.
3. Donner la priorité à **À écouter et valider**. Le conteneur sombre distingue la décision en attente du travail de préparation. Le statut et le fichier sont suivis du bouton d’écoute, de l’avertissement intégral, des deux décisions et de **Décisions synchronisées (3)** replié.
4. En dessous, conserver deux colonnes : la carte **Créer deux versions de ma voix** et le nettoyage avancé replié à gauche; l’éditeur **Narration Edge TTS** à droite.
5. Réserver l’état de session indisponible à l’intérieur de la zone de revue, avant le choix en attente. La maquette principale affiche à la fois **Lecture des demandes partagées…** et l’erreur, comme dans la capture 2; l’autre variante montre le même état sans ces messages.
6. Le défilement bas garde les actions natives et l’historique à leur place. Aucun résultat de profil, aucune audition enregistrée et aucun lecteur n’est ajouté à l’état vide montré.

À 1920 × 1080, toutes les commandes de l’audition courte et les actions désactivées sont visibles. Le code empile les colonnes sous 1 280 points; cette variante étroite n’a pas été maquetée dans ce lot et reste à revoir avant une implémentation.

## Correspondance des contrôles

| Zone | Texte, valeur et état illustrés | Action et garde du code |
|---|---|---|
| Contexte | `projectId : projet-3f424433-6d23-4ac7-8b78-56d34be295d7`, `draftId : aucune liaison`, **Changer le projet actif…** | Le bouton ouvre Projets; les identifiants reflètent le contexte actif. |
| Revue | **Actualiser**, **Lecture des demandes partagées…**, erreur `Session Desktop locale indisponible : error sending request for url (http://127.0.0.1:3100/api/desktop/session)` | Les deux états sont conditionnels et peuvent apparaître dans la zone de revue. |
| Choix en attente | **Narration complète · Narration complète · Voix féminine · Vivienne**, **L’agent attend votre choix.**, `Narration complète · Voix féminine · Vivienne · v1.mp3`, `61.92 s` | Données de la capture, pas un résultat ajouté. |
| Écoute/décision | **Écouter dans Desktop**, avertissement sur les 189 repères, les 191/192 mots et le SRT provisoire, **Valider ce choix**, **Écarter ce choix** | L’écoute ouvre le lecteur Desktop; les décisions écrivent `approved`/`rejected` dans le registre partagé. Elles se désactivent pendant l’écriture. |
| Historique de décision | **Décisions synchronisées (3)** replié | Affiche au plus huit décisions persistées lorsqu’il est ouvert. |
| Profils importés | **Créer deux versions de ma voix**, cases cochées **Voix plus grave** et **Voix plus claire**, **Choisir un enregistrement…**, **Choisir le dossier de sortie…** désactivé, **Aucun enregistrement sélectionné.**, note MP3, **Créer les deux versions** désactivé | Le dossier attend une source. La création attend une source et des chemins validés; le libellé peut devenir **Créer la version sélectionnée** selon les cases. |
| Nettoyage avancé | **Nettoyer un enregistrement sans changer le timbre · outil avancé** replié | Le contenu de nettoyage importé et ses résultats restent accessibles à l’ouverture. Aucun état de sortie n’est inventé. |
| Étape TTS | **Audition courte** sélectionnée, **Narration complète**, batch décoché | La limite est de 1 500 caractères en audition et 20 000 en narration. Le mode batch ne s’applique qu’à l’audition. |
| Texte TTS | **Texte d’audition représentatif**, champ vide, compteur `0 / 1 500 caractères · 0 mots` | Le texte reste dans la demande Desktop locale; aucune phrase d’exemple n’est injectée. |
| Sélecteurs TTS | **Langue** `auto`, **Voix** `female`, **Profil** `natural` | Options et règles restent celles du code. Le profil est remplacé par les réglages par profil en batch. |
| Réglages vocaux | **Cadence · 2 %**, **Tonalité · 0 Hz**, **Volume · 0 %**, **Graves · 0 dB**, **Présence · 0 dB**, **Brillance · 0 dB** | Restent des contrôles numériques `DragValue`, sans remplacement par sliders. |
| Actions TTS | **Préparer l’audition et le précontrôle**, **Passer à la génération Edge TTS >**, tous deux désactivés | Le texte vide et l’absence de précontrôle empêchent la préparation/la génération dans l’état illustré. |
| Actions natives | **Actions natives déjà raccordées**, **Nettoyer un fichier audio local** | Le choix sélectionne l’action raccordée; son formulaire/précontrôle est distinct de l’exécution. |
| Historique | **Historique et comparaison simultanée**, aucune audition disponible, `0 audition(s) sélectionnée(s)` et quatre commandes désactivées | **Préparer le comparatif** exige deux à quatre auditions; écoute, arrêt et fermeture dépendent des lecteurs présents. |

## Direction d’interface et mouvement

La surface ivoire garde une lecture calme pour les formulaires. Le panneau sombre sert uniquement à la revue et fait ressortir les éléments en attente. Le vert est réservé à la sélection ou à la validation; l’ambre signale l’attente et l’avertissement; le corail signale l’indisponibilité. Les contrôles numériques restent reconnaissables comme champs à incréments. Aucun waveform, compteur audio, lecteur intégré, glisser-déposer ou fichier fictif n’est ajouté.

| Déclencheur | Élément et intention | Timing/easing | État final et faisabilité |
|---|---|---|---|
| Sélection de **Audition courte** ou **Narration complète** | Le filet vert sous l’étape indique le changement sans retarder les libellés ou la saisie. | 160 ms, `quadratic_out`. | Déjà implémenté par `animate_bool_with_time_and_easing` dans l’éditeur TTS; à conserver. |
| Début/réponse de **Actualiser** | Le message de chargement apparaît; à la réponse, sa couleur de statut devient neutre, ambre ou corail selon le résultat. | Proposition : 120 ms, ease-out; le spinner conserve son mouvement existant. | Texte et disponibilité des contrôles restent immédiats. Faisable avec l’animation egui; non implémenté dans cette maquette. |
| Accusé de réception d’une décision | Le choix approuvé/écarté se replie visuellement vers **Décisions synchronisées** après l’écriture confirmée. | Proposition : 180 ms, ease-out. | Si l’écriture échoue, la demande reste visible sans animation de retrait. Faisable via une animation de hauteur/opacité locale; nécessite une validation native après build. |

## Revue de l’exploration ImageGen et de la maquette finale

Outil utilisé : ImageGen intégré. Le fichier source généré est conservé dans `explorations/imagegen-concept-v1.png`; il n’est pas présenté comme final. Le modèle a conservé la demande Vivienne, les profils, l’éditeur TTS, les six réglages et l’état de boutons désactivés. Il a placé l’erreur de session en dessous de la carte de revue, alors que le code la rend dans **À écouter et valider**, avant l’élément en attente; sa composition est aussi restée proche de l’ancien écran et son microtexte est trop petit. Ces écarts sont corrigés dans les SVG finaux.

Les trois PNG finaux sont rendus depuis les SVG par `render_mockups.mjs`. Leur revue visuelle a confirmé la présence, la valeur et l’état des contrôles listés ci-dessus, l’avertissement complet, la position de l’erreur et l’état vide de l’historique. Ils ne comportent ni contrôle supplémentaire ni résultat fictif. Cette comparaison source–image n’équivaut pas à une comparaison avec un build natif courant.

## Limites et étapes avant implémentation

- Le Desktop était arrêté pendant cette tâche; le build des captures jointes n’est pas identifié.
- Il manque une capture native fraîche du code courant dans les états chargement/erreur, revue chargée, profil vide et historique vide.
- Le point de rupture sous 1 280 points, le thème sombre global, le focus clavier, les lecteurs WebView2 et toute animation de retrait restent à qualifier.
- Aucun changement Rust, build ou test n’a été effectué. Cette proposition ne prouve pas que la disposition est déjà rendue ni que les actions ont été exécutées.
