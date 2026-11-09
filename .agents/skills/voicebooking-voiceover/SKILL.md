---
name: voicebooking-voiceover
description: Générer des fichiers audio de voix off française avec VoiceBooking (https://www.voicebooking.com/fr/generateur-voix-off-gratuit) dans le navigateur CEF de Track Content, avec sélection prioritaire des voix (Guy/Lucile préférés).
---

# Générateur de Voix Off VoiceBooking dans Track Content

Skill de production audio pour le logiciel Track Content, accessible dans la section **Studio de montage**, partie **Skills**, sous la catégorie **Sites**.

## Références et règles transversales obligatoires
- **Lien direct du service** : `https://www.voicebooking.com/fr/generateur-voix-off-gratuit`
- **Navigateur autorisé** : Exclusivement le navigateur CEF embarqué dans le logiciel Track Content (voir `memory/agents/07-logiciel-de-bureau.md`, section *Collaboration dans le Studio et navigateur autorisé*). Les navigateurs externes (Chrome autonome, Edge, navigateurs de plugins...) sont formellement interdits.
- **Règle budgétaire** : Utilisation 100 % gratuite, aucun abonnement, aucun renseignement de moyen de paiement (voir `memory/agents/02-budget-automatisation.md`).

## Règle impérative : Sélection préalable du Pays et du Nom de la voix (avant toute traduction ou saisie)

> [!CRITICAL]
> **Règle absolue avant de commencer la traduction ou la saisie** :
> **Il faut TOUJOURS sélectionner le pays / la langue ET le nom de la voix AVANT de commencer la traduction ou d'insérer le texte de narration.**
>
> 1. **Ordre d'exécution strict** :
>    - Ne jamais commencer la traduction ni saisir ou coller de texte tant que le pays et le nom de la voix française ne sont pas explicitement sélectionnés.
>    - Sélectionner le pays et la voix dès l'arrivée sur l'interface garantit que la zone d'édition est initialisée avec le profil linguistique français voulu, sans conflits d'effets ni blocages modaux.
> 2. **Séquence obligatoire à respecter à chaque utilisation** :
>    - **Étape 1** : Sélectionner d'abord le **Pays / la Langue** (`Français (France)`) dans le premier menu déroulant.
>    - **Étape 2** : Sélectionner ensuite le **Nom de la voix** (ex. `Guy (M)` ou `Lucile (F)`) dans le second menu déroulant.
>    - **Étape 3** : Seulement après ces deux sélections, insérer ou traduire le texte de narration dans l'éditeur.
> 3. **Plafond strict de 1500 caractères (`X / 1500`)** :
>    - Comme affiché en bas à droite de l'écran du générateur (`X / 1500`), chaque génération est strictement limitée à **1500 caractères maximum**. Toujours insérer au maximum 1500 caractères par bloc (découper les narrations plus longues en segments).
> 4. **En cas de balise ou d'alerte : « Effacer les effets »** :
>    - Si des balises d'effets subsistent dans le texte, cliquer immédiatement sur le lien **« Effacer les effets »** situé en bas à gauche sous l'éditeur pour assainir le champ.

## Voix françaises et hiérarchie de sélection

Lors de la configuration de la voix sur le générateur, appliquer strictement la hiérarchie suivante selon le profil vocal souhaité :

### Voix masculines (Hommes)
1. **Guy** (★ Voix préférée — choix par défaut pour narration masculine)
2. **Yanisy** (alternative dynamique)
3. **Martin** (alternative claire et posée)
4. **Florian** (alternative chaleureuse)

### Voix féminines (Femmes)
1. **Lucile** (★ Voix préférée — choix par défaut pour narration féminine)
2. **Estelle** (alternative souriante et vivante)
3. **Célestine** (alternative douce et calme)

## Procédure opératoire pour l'agent

1. **Extraction du texte** :
   - Récupérer le texte du clip ou du passage ciblé dans la composition active du Studio de montage, ou le script transmis dans la demande.
2. **Navigation et pré-sélection obligatoire dans CEF (Pays puis Voix avant traduction ou saisie)** :
   - Ouvrir la cible `https://www.voicebooking.com/fr/generateur-voix-off-gratuit` (ou sous-jacent `https://vog.voicebooking.com/?lang=fr&cur=EUR`) dans la surface CEF intégrée.
   - **Règle absolue** : Toujours sélectionner le pays et le nom de la voix AVANT de commencer la traduction ou d'insérer du texte.
   - **Étape préalable 1** : Sélectionner impérativement le pays / la langue : `Français (France)` dans le premier menu déroulant.
   - **Étape préalable 2** : Sélectionner immédiatement le nom de la voix souhaitée dans le second menu déroulant (par défaut **Guy** pour profil masculin, **Lucile** pour profil féminin). Ne pas toucher au texte ni démarrer de traduction avant d'avoir validé ces deux sélections.
   - **Contrôle visuel** : Vérifier que l'éditeur est vierge de toute balise parasite. Si des balises d'effets sont présentes, cliquer sur **« Effacer les effets »**.
3. **Saisie du script et génération (limite 1500 caractères)** :
   - Saisir ou injecter le texte de narration dans le champ dédié (#content-editor) en veillant à ne jamais dépasser la limite de 1500 caractères (`X / 1500`).
   - Lancer la pré-écoute / génération audio (« Jouer à tous »).
   - Récupérer / télécharger l'enregistrement audio produit (format WAV ou MP3 de haute fidélité).
4. **Dépôt et intégration au projet** :
   - Enregistrer le fichier téléchargé dans l'arborescence média du projet actif (`project/{projectId}/audio/voiceover/` ou `project/{folderId}/production/audio/`) pour archivage.
   - **Règle impérative : le lecteur du Studio n'ouvre que les médias situés dans le dossier Desktop contrôlé** (`%USERPROFILE%\.track-content\TrackContent\Desktop\editing-studio\{projectId}\compositions\{compositionId}\assets\`). Un chemin vers `project/...` provoque l'erreur « Le lecteur n'ouvre que des médias publiés dans le dossier Desktop contrôlé du Studio. » et un lecteur noir.
   - **Ne jamais écrire dans `studio_compositions` un `path` relatif ou pointant vers `project/...`**. Toujours passer par l'import officiel du Studio (onglet Médias de l'interface, ou `import_composition_asset`), qui copie le fichier dans `assets\{uuid}.wav`, calcule le SHA-256 et enregistre le chemin absolu.
   - Si l'import officiel est inaccessible et qu'une écriture directe est inévitable, reproduire exactement son résultat : copier le WAV vers `assets\{uuid}.wav`, utiliser ce `uuid` (UUID v4) comme `asset_id`, enregistrer le chemin absolu de la copie et son SHA-256, puis incrémenter la `revision`.
   - Positionner et caler l'audio sur la piste voix off en synchronisation avec la timeline.
5. **Vérification** :
   - Contrôler la synchronisation, la clarté et le volume sonore dans le lecteur du Studio de montage.
