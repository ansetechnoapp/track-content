# Spécification — deux profils de voix enregistrée

## Objectif

Depuis une prise, créer les deux versions de timbre que l’utilisateur a déjà écoutées et validées : **Voix plus grave** et **Voix plus claire**. L’écran doit fonctionner sans connaissances audio : pas de curseurs de DSP, de seuils de détection ou de choix de compresseur. La source demeure intacte.

## Interaction

1. Afficher une carte **Créer deux versions de ma voix** après le centre de validation, sans modifier ce centre.
2. Présélectionner les deux variantes validées. Chaque option reste décochable pour un traitement ultérieur d’une seule variante.
3. **Choisir un enregistrement…** ouvre le sélecteur local pour WAV, FLAC, MP3, M4A, AAC, OGG, Opus, WMA et MP4 audio (notamment les messages vocaux WhatsApp). Le dossier de sortie prend par défaut le dossier de la source; un bouton permet d’en choisir un autre.
4. Afficher la source et le dossier, sans demander de saisir des paramètres. Une note indique **MP3 · 192 kbit/s · source conservée · aucun fichier remplacé**.
5. Activer **Créer les versions sélectionnées** seulement si la source existe, au moins un profil est coché, les chemins de sortie sont libres et les dépendances sont disponibles. Le clic prépare l’action `audio.voice-transform` dans le gestionnaire de scripts natif et laisse les contrôles ordinaires de précontrôle, planification et lancement prendre la suite.
6. Verrouiller les chemins pendant un run. Montrer l’état en cours, les erreurs d’installation ou de traitement et proposer de recalculer des noms libres si un conflit apparaît.
7. Après réussite, présenter chaque fichier séparément avec **Écouter** (lecteur intégré, jusqu’à 30 minutes), **Ouvrir le dossier** et **Copier le chemin**, puis le rapport. Ne pas marquer comme prête une sortie absente ou vide.
8. Garder **Nettoyer un enregistrement sans changer le timbre · outil avancé** replié par défaut; conserver son flux existant. La zone Edge TTS reste inchangée plus bas.

## Profil sonore de départ

Réglages fixes issus des deux exemples v10 approuvés le 20 octobre 2026; ce sont des profils de départ, pas une promesse de transformer une prise quelconque en la narration de référence.

- Convertir en interne en mono, 48 kHz PCM 24 bits.
- Calculer un seul changement de timbre PSOLA par profil avec Praat / Parselmouth `Change speaker`, plancher 60 Hz, plafond 400 Hz, formants et plage de hauteur conservés (`formant_factor=1`, `pitch_range_factor=1`, `duration_factor=1`). Profil grave : −3 demi-tons. Profil clair : +3 demi-tons.
- Grave : EQ paramétrique +1,0 dB à 160 Hz et −0,7 dB à 3 000 Hz (Q 0,8).
- Clair : EQ −0,7 dB à 250 Hz et +0,8 dB à 1 800 Hz (Q 0,8).
- Mesurer le niveau et le true peak de la source et des deux rendus; appliquer seulement le gain de sortie nécessaire pour conserver un niveau d’écoute comparable et un plafond inférieur à −1 dBTP. Ne pas ajouter le compresseur dur du profil de nettoyage v8.
- Exporter chaque profil en MP3 192 kbit/s. Conserver l’original et les pauses; ne pas modifier la vitesse ni raccourcir les silences.
- Vérifier la durée à ±20 ms, la présence d’échantillons finis, le décalage médian de hauteur à ±1 demi-ton de la cible, l’intégrité du MP3 et l’existence de tous les fichiers annoncés.

## Fichiers et sécurité d’écriture

Noms par défaut : `<source>-voix-grave.mp3`, `<source>-voix-claire.mp3`, `<source>-profils-voix-rapport.json`. En cas de collision, choisir `-2`, `-3`, etc. avant l’extension jusqu’à trouver un nom libre pour chaque variante cochée et le rapport. Vérifier les collisions à nouveau juste avant l’écriture. Publier via fichiers temporaires uniques et ne jamais remplacer un fichier préexistant. Si une étape échoue, nettoyer uniquement les temporaires créés par ce run et garder la source intacte.

Le rapport enregistre les versions de l’outil, l’empreinte et la durée de la source, les paramètres appliqués, les mesures de niveau, les résultats des vérifications, ainsi que les chemins finaux. Il ne copie pas la voix dans le rapport.

## Dépendance de traitement

FFmpeg reste fourni par le projet. Le décalage PSOLA utilise `praat-parselmouth` (GPL-3.0-or-later), installé à la première utilisation dans un environnement local séparé et appelé comme processus externe; les roues libres de Praat/Parselmouth et NumPy sont téléchargées depuis PyPI au premier traitement si elles manquent. Il n’y a aucun coût, mais une connexion est alors nécessaire. Le code ne vendore pas ces paquets et ne les embarque pas dans le binaire Rust. La préparation est automatique et n’expose aucune configuration audio à l’utilisateur. L’entrée est limitée à 200 Mio et 30 minutes; les durées sont vérifiées avant le téléchargement éventuel du moteur et la conversion PCM. Le lancement réserve jusqu’à 3 Gio pour l’étape PSOLA et libère chaque variante avant de traiter la suivante.

## Vérification de l’interface

La capture avant code est une capture de diagnostic projetless. La capture live privée ne doit pas être archivée, car elle révèle un contexte utilisateur et une décision de narration en attente. La revue post-build doit utiliser un état synthétique du même écran à taille identique; noter le build, inspecter les états vide, sélectionné, en cours et résultat, et ne pas confondre la maquette avec la capture de code.
