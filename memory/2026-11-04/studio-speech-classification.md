# Classement natif des paroles par clip — 2026-11-04

## Contexte

Ajout dans Studio de montage → Montage vidéo d’une analyse locale du clip vidéo sélectionné, avec création de trois pistes natives classées. Le parcours ne résout ni ne modifie de projet CapCut.

## Symptôme observé

La première revue a révélé trois risques avant validation en fenêtre : une annulation forcée pouvait couper les nettoyages Node et laisser les temporaires; le détecteur visuel pouvait rendre « utilisé » avec zéro image décodée; et le bouton d’annulation disparaissait en quittant l’inspecteur vidéo. Un audit complémentaire a trouvé que des échantillons visuels partiels pouvaient aussi être pris pour une détection complète, qu’une panne du filtre INA optionnel arrêtait la transcription Whisper, que le runner hachait des médias trop volumineux avant leur rejet, et que le Python isolé du paquet n’avait pas NumPy/ONNX Runtime malgré le modèle copié.

## Cause confirmée

Le runner connaissait seul l’identifiant du dossier temporaire, tandis que l’état Rust tuait l’arbre de processus. La détection inférait l’absence de personne depuis une liste d’images vide ou incomplète. Le contrôle d’annulation appartenait à l’inspecteur, qui n’est pas présent dans toutes les vues et sélections. Le chemin INA relançait ses erreurs malgré son statut facultatif; la limite de 20 Gio était contrôlée après un hachage complet; enfin, runner et analyse relisaient plusieurs fois le même média. L’audit Rust a aussi trouvé qu’un arrondi indépendant à vitesse fractionnaire pouvait dépasser la fin du fichier d’une microseconde et qu’un lien « Voir » pouvait utiliser un résultat devenu périmé après déplacement du clip.

## Résolution

- Rust crée et transmet l’identifiant d’opération; le rapport et le sous-dossier de travail vivent sous ce dossier unique. Après annulation, le nettoyage attend l’arrêt du processus et la fin du lecteur de rapport. La cible Unix utilise aussi un groupe de processus.
- Python et le wrapper JavaScript rejettent une détection qui n’a décodé aucune image; les passages concernés deviennent incertains et requièrent un classement manuel.
- Python et le wrapper JavaScript vérifient la couverture d’échantillonnage complète. Une couverture partielle rend le contexte visuel indisponible, ce qui force la revue manuelle au lieu de classer les intervalles manqués comme « aucune personne détectée ».
- Une erreur INA, une sortie INA vide ou un filtre qui éliminerait toutes les paroles Whisper conserve la transcription confirmée sans filtre et affiche un avertissement.
- Le runner rejette les médias au-dessus de 20 Gio avant hachage, réutilise l’empreinte vérifiée par l’analyse locale et ne tolère qu’un écart de durée source de 50 ms. Les scripts et le modèle visuel sont déclarés critiques dans le paquet.
- La préparation du runtime embarque maintenant des wheels Windows CPython 3.14 versionnées pour NumPy, ONNX Runtime CPU et ses dépendances directes; elle charge le modèle et exécute une inférence CPU. Le précontrôle du paquet exige ces imports et le smoke d’installation exécute aussi une inférence depuis l’installation isolée.
- Les plages générées à vitesse fractionnaire bornent leur entrée source pour absorber l’écart d’arrondi d’une microseconde sans sortir du média. « Voir » vérifie les bornes et l’identité de la source liée avant de déplacer la tête de lecture; une simple désélection ou modification de sensibilité ne rend pas cette navigation invalide.
- Le statut et l’annulation sont affichés dans le Studio tant que l’analyse tourne.
- Les trois pistes vidéo sont masquées à la création et les copies n’ajoutent pas d’audio. Le clip source et son audio restent intacts; l’application est une seule modification annulable.

## Prévention

Une détection visuelle sans couverture complète doit rester inconnue, jamais devenir « aucune personne détectée ». Les filtres optionnels ne doivent pas bloquer l’analyse de base; leurs échecs doivent rester visibles et le signal Whisper confirmé doit être conservé pour revue. Rejeter une entrée volumineuse avant les opérations de lecture intégrale et éviter les hachages redondants. Tous les temporaires d’une analyse doivent appartenir à son identifiant d’opération afin que l’appelant puisse les nettoyer après l’arrêt forcé. Les commandes d’annulation d’un calcul long doivent rester accessibles hors de l’inspecteur qui l’a lancé.

## Validation

`node --test tests/speech-composition-analysis.test.mjs` réussit (6/6, dont création d’une vidéo muette synthétique); syntaxe Node/Python, rustfmt, parse des trois scripts PowerShell et `git diff --check` ciblés passent. Les tests Rust ciblés réussissent (7 tests de planification/création des pistes, 2 tests d’état et navigation, dont les deux régressions découvertes). Les cinq wheels PyPI CPython 3.14 ont été hachées et vérifiées, puis testées dans un dossier temporaire avec le Python embarqué : le modèle YOLO a complété une inférence CPU et le détecteur a analysé les 10 échantillons d’une vidéo synthétique de 10 secondes (19,9 secondes, démarrage inclus). `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit sous le scheduler partagé après attente d’un verrou Cargo déjà occupé; des avertissements sans erreur subsistent. Le runtime local existant n’a pas été remplacé et aucun paquet distribué, essai de fenêtre ni média utilisateur réel n’a été exécuté.

## Limites / risques

La préparation du runtime et l’assembleur du paquet ont été corrigés, mais le runtime local déjà préparé ne contient toujours pas NumPy/ONNX Runtime tant que `Prepare-DesktopRuntime.ps1` n’a pas été relancé; le précontrôle du paquet refuse donc de fabriquer silencieusement une installation incapable de détecter les personnes. Le développement local peut réutiliser `.venv-ina-speech`. La qualification visuelle sur un média utilisateur et l’interface dans une fenêtre reconstruite restent à faire. La branche Unix n’a pas été compilée sur cette machine Windows.
