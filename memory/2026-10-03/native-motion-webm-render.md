# Portage du rendu WebM Motion vers Desktop

## Faits observés

- L’ancien export Motion dessinait ses 53 séquences dans Canvas et produisait des WebM à 30 i/s; la vue éditeur peut inclure l’audio sélectionné et n’utilise une vidéo que pour `house-5s-pro`.
- Le premier runner Remotion a exigé le Chromium Headless Shell déjà installé, car Remotion télécharge un navigateur si `browserExecutable` n’est pas fourni. Aucun runtime Headless Shell n’est disponible dans ce checkout; le smoke WebM réel n’a donc pas été lancé et aucun navigateur n’a été téléchargé.
- Le premier contrôle `node --check` a trouvé `SyntaxError: Missing catch or finally after try` dans `tools/motion-sequence-desktop-runner.mjs`. La cause confirmée était un `try` supplémentaire autour de l’import Remotion sans bloc de nettoyage correspondant; le `catch/finally` existant était destiné au `try` englobant.
- L’action registre initiale omettait `gracefulCancellation`; sans ce marqueur le gestionnaire Desktop n’ajoutait pas `TRACK_AGENT_CANCEL_FILE`, donc le signal d’arrêt du runner n’était jamais déclenché depuis l’interface.
- Le contrat pur reste fermé/versionné, lié au projet et à sa révision. Le runner exige les versions locales, les médias hashés, les encodeurs requis, la destination, l’espace disque, le bail `heavy-render`, puis contrôle la sortie avec FFprobe et un décodage complet FFmpeg.

## Résolution appliquée

- Le bloc `try` excédentaire a été retiré et le suivi des PID Remotion déplacé dans la portée du nettoyage afin de toujours restaurer `child_process.spawn`.
- Chromium et FFmpeg Remotion sont maintenant inscrits au bail partagé et reçoivent l’environnement du bail; les fonctions ESM de `node:child_process` sont synchronisées pendant l’instrumentation pour inclure les imports nommés.
- Le signal d’annulation du fichier d’arrêt est relié au callback `cancelSignal` de Remotion. Les vérifications FFprobe et FFmpeg sont asynchrones, enregistrent elles aussi leurs PID, réagissent à l’annulation et le nettoyage supprime les sorties partielles, le serveur loopback et le dossier de travail.
- L’entrée `video.motion-sequence-render` active maintenant `gracefulCancellation`; un test de contrat vérifie l’approbation, le bail, la commande allowlistée et le chemin du marqueur jusqu’au runner.
- Le préflight renvoie l’empreinte SHA-256 des octets exacts de la demande et celle du snapshot JSON. Le rendu exige l’empreinte précontrôlée, refuse les octets modifiés avant le bail, puis relit la demande et vérifie encore les empreintes après admission.
- Le smoke de paquet `tests/motion-sequence-render-runtime-smoke.mjs` vérifie désormais un WebM local de 90 images, observe un PID enfant dans le bail, puis annule un rendu de 8 secondes et vérifie la suppression des fichiers et la libération du bail. Le script d’empaquetage n’a pas été modifié.

## Prévention

- Quand le runner ouvre un nouveau bloc `try`, associer explicitement chaque `catch/finally` au bloc concerné et exécuter `node --check` avant les validations plus larges.
- Pour tout rendu lourd, inscrire les PID des outils enfants au même bail que le runner et propager l’annulation jusqu’au moteur de rendu; vérifier ces garanties dans le smoke installé.
- Ne pas remplacer le smoke du paquet par un test synthétique du contrat. Ne pas télécharger un navigateur pour rendre le smoke possible; livrer le runtime dans le paquet puis relancer ce test hors ligne.

## Validation et limites

- `node --check` passe pour le runner et le smoke.
- ESLint ciblé passe sur les fichiers Motion, Remotion et les tests concernés.
- Les tests Node du gestionnaire et du contrat Motion ont été relancés sous un bail scheduler léger (512 Mio, 1 thread, verrou `motion-sequence-contract-tests`), avec PID du processus enfant enregistré : 5/5 tests Motion + 14/14 tests gestionnaire, soit 19/19 après ajout du contrôle `gracefulCancellation`.
- Après ajout du contrôle d’empreinte, `node --check` et ESLint ciblé passent; les tests ont été relancés sous un bail scheduler léger (3 072 Mio, 1 thread, même verrou) avec le PID enfant enregistré : 7/7 tests du cœur Motion + 14/14 tests du gestionnaire, soit 21/21.
- `pnpm run agent:scripts -- show video.motion-sequence-render` confirme le risque de rendu, l’approbation Desktop, l’enregistrement d’artefact et les ressources du bail.
- Le smoke de rendu réel demeure non vérifié ici faute de Chromium Headless Shell livré. Le `tsc` global déjà exécuté a 14 diagnostics dans les routes API hors de ce lot, sans diagnostic Motion.
- La GUI native, l’enregistrement du reçu dans SQLite, l’affichage dans Opérations et résultats et la parité complète Motion restent à valider.
