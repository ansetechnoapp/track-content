# Skill Audio : Génération Voix Off (VoiceBooking)

## Intention artistique & fonctionnelle
Ce skill permet de générer des fichiers audio de voix off française réalistes et expressives à partir d'un texte scripté, en utilisant le générateur en ligne gratuit de VoiceBooking. Il est destiné à la narration, au doublage de plans, à l'animation de personnages ou au remplacement temporaire/définitif de voix de synthèse directes.

## Site cible et accès navigateur
- **Lien direct obligatoire** : `https://www.voicebooking.com/fr/generateur-voix-off-gratuit`
- **Navigateur autorisé** : Exclusivement le navigateur CEF embarqué dans le logiciel Track Content (section **Sites et médias** / onglet Navigateur). Aucun navigateur externe (Chrome autonome, Edge, etc.) n'est autorisé.

## Règle impérative : Sélection préalable du Pays et du Nom de la voix (avant toute traduction ou saisie)

> [!CRITICAL]
> **Règle absolue avant de commencer la traduction ou la saisie** :
> **Il faut TOUJOURS sélectionner le pays / la langue ET le nom de la voix AVANT de commencer la traduction ou d'insérer le texte de narration.**
>
> 1. **Ordre d'exécution strict** :
>    - Ne jamais commencer la traduction ni saisir ou coller de texte tant que le pays et le nom de la voix française ne sont pas explicitement sélectionnés.
>    - Sélectionner le pays et la voix dès l'arrivée sur l'interface garantit que la zone d'édition est initialisée avec le profil linguistique français voulu, sans conflits d'effets ni blocages modaux.
> 2. **Séquence obligatoire à respecter à chaque utilisation** :
>    - **Étape 1** : Sélectionner d'abord le **Pays / la Langue** (`Français (France)`) dans le premier sélecteur.
>    - **Étape 2** : Sélectionner ensuite le **Nom de la voix** (ex. `Guy (M)` ou `Lucile (F)`) dans le second sélecteur.
>    - **Étape 3** : Seulement après ces deux sélections, insérer ou traduire le texte de narration dans l'éditeur.
> 3. **Plafond strict de 1500 caractères (`X / 1500`)** :
>    - Comme l'indique l'écran du générateur en bas à droite (`X / 1500`), chaque génération est strictement plafonnée à **1500 caractères maximum**. Toujours insérer au maximum 1500 caractères par bloc de narration (si le texte complet est plus long, le scinder en blocs de 1500 caractères).
> 4. **En cas de balise ou d'alerte : « Effacer les effets »** :
>    - Si des balises subsistent dans le texte, cliquer immédiatement sur le lien **« Effacer les effets »** situé en bas à gauche sous l'éditeur pour nettoyer les balises avant de relancer.

## Voix françaises configurées
Les voix françaises suivantes doivent être sélectionnées en priorité selon le genre attendu :

### Voix masculines (Hommes)
1. **Guy** (★ Voix préférée / choix par défaut pour les hommes) : ton posé, naturel et professionnel, idéal pour narration documentaire ou explicative.
2. **Yanisy** : voix jeune, dynamique et percutante.
3. **Martin** : voix posée, claire et institutionnelle.
4. **Florian** : voix chaleureuse et engageante.

### Voix féminines (Femmes)
1. **Lucile** (★ Voix préférée / choix par défaut pour les femmes) : ton naturel, fluide et captivant, idéal pour tutoriels, récits et présentations.
2. **Estelle** : voix claire, souriante et accessible.
3. **Célestine** : timbre doux, calme et posé.

## Protocole opératoire pour l'agent

1. **Extraction du texte** : Récupérer le texte de narration cible issu de la composition (clip texte sélectionné, passage de l'atelier texte/audio, ou texte transmis dans le prompt).
2. **Ouverture du site** : Accéder à l'URL `https://www.voicebooking.com/fr/generateur-voix-off-gratuit` (ou sous-jacent `https://vog.voicebooking.com/?lang=fr&cur=EUR`) via le composant navigateur CEF.
3. **Configuration préalable obligatoire (Pays puis Nom de voix AVANT toute traduction ou saisie)** :
   - **Règle absolue** : Toujours sélectionner le pays et le nom de la voix AVANT de commencer la traduction ou d'insérer le moindre texte.
   - **Étape 1** : Sélectionner le pays / la langue : **Français (France)** dans le premier sélecteur.
   - **Étape 2** : Sélectionner le nom de la voix demandée dans le second sélecteur :
     - Pour un profil masculin : **Guy** (sauf consigne contraire demandant **Yanisy**, **Martin** ou **Florian**).
     - Pour un profil féminin : **Lucile** (sauf consigne contraire demandant **Estelle** ou **Célestine**).
   - *Toujours vérifier visuellement ou via le DOM que le pays et le nom de la voix sont bien validés avant de commencer la traduction ou la saisie. Si des balises d'effets subsistent dans l'éditeur, cliquer sur « Effacer les effets ».*
4. **Saisie du script et génération (limite 1500 caractères)** :
   - Insérer le texte dans la zone de saisie du générateur (#content-editor) sans jamais dépasser la limite de 1500 caractères (`X / 1500`).
   - Déclencher la génération / pré-écoute du fichier audio (« Jouer à tous »).
5. **Téléchargement et enregistrement** :
   - Télécharger le fichier audio produit (WAV).
   - Enregistrer le fichier dans le dossier média du projet actif (`project/{projectId}/audio/` ou répertoire de travail canonique).
6. **Import et synchronisation dans le Studio de montage** :
   - **Règle impérative** : le lecteur du Studio n'ouvre que les médias situés dans le dossier Desktop contrôlé (`%USERPROFILE%\.track-content\TrackContent\Desktop\editing-studio\{projectId}\compositions\{compositionId}\assets\`). Un `path` vers `project/...` provoque l'erreur « Le lecteur n'ouvre que des médias publiés dans le dossier Desktop contrôlé du Studio. ».
   - Ne jamais écrire un chemin relatif ou externe dans la composition : utiliser l'import officiel (onglet Médias / `import_composition_asset`) qui copie le WAV en `assets\{uuid}.wav`, calcule le SHA-256 et enregistre le chemin absolu. En écriture directe inévitable, reproduire exactement ce résultat (copie, `asset_id` UUID v4, chemin absolu, SHA-256, révision incrémentée).
   - Importer l'audio dans les assets de la composition (`audio_clips`).
   - Positionner le clip sur la piste audio adéquate (Piste Voix off / Narration) au minutage spécifié.
   - Ajuster le gain pour préserver la clarté par rapport aux fonds musicaux ou bruitages.
