# Skill Audio : Génération Voix Off (VoiceBooking)

## Intention artistique & fonctionnelle
Ce skill permet de générer une voix off française à partir d'un texte scripté dans le forfait sans paiement, si le compte et le quota requis sont déjà disponibles. Au 2026-11-11, la page officielle affiche 1 projet, 3 téléchargements et 1 000 caractères pour le forfait gratuit; le plafond de 1 500 caractères correspond à Bronze. Vérifier les conditions actuelles avant chaque usage.

## Site cible et accès navigateur
- **Lien direct obligatoire** : `https://www.voicebooking.com/fr/generateur-voix-off-gratuit`
- **Navigateur autorisé** : Exclusivement le navigateur CEF embarqué dans le logiciel Track Content (section **Sites et médias** / onglet Navigateur). Aucun navigateur externe (Chrome autonome, Edge, etc.) n'est autorisé.

## Parcours d'utilisation
1. Réutiliser la session CEF Track Content existante; ne pas créer de compte, ouvrir une session ou souscrire sans demande explicite.
2. Lire les commandes et choix de langue/voix réellement affichés. Respecter la préférence exprimée; ne pas imposer de sélecteur qui n'apparaît pas ni de nom historique.
3. Vérifier le quota et les limites avant d'envoyer le texte. Au 2026-11-11, la page officielle affiche 1 projet, 3 téléchargements et 1 000 caractères pour le forfait gratuit; le forfait Bronze, payant, affiche 1 500 caractères. Ces limites peuvent changer.
4. Utiliser le texte fourni sans le traduire ou réécrire sauf demande; tenir compte du compteur de caractères et des téléchargements restants. Si un paiement est demandé, arrêter et signaler le blocage.
5. Importer le fichier généré uniquement par l'import officiel du Studio. Si l'import échoue, ne pas modifier SQLite, les assets ou la composition à la main.

## Protocole opératoire pour l'agent

1. **Extraction du texte** : Récupérer le texte de narration cible issu de la composition (clip texte sélectionné, passage de l'atelier texte/audio, ou texte transmis dans le prompt).
2. **Ouverture du site** : Accéder à l'URL `https://www.voicebooking.com/fr/generateur-voix-off-gratuit` via le composant navigateur CEF; arrêter si l'accès exige un compte payant ou un moyen de paiement.
3. **Génération et écoute** : Saisir le texte fourni dans la limite et le quota vérifiés, générer puis écouter avant téléchargement.
4. **Téléchargement, import et synchronisation** : Télécharger dans le format proposé, utiliser l'import officiel du Studio, puis placer et écouter la piste voix off au minutage demandé. Si l'import officiel est indisponible, arrêter et signaler le blocage.
