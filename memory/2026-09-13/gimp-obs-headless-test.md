# Test GIMP et OBS en automatisation sans interface — 2026-09-13

## Contexte

Test réel des deux logiciels par scripts locaux, sans ouvrir leur interface de travail, sur Windows 11 de `C:\Users\kevin\Allproject\track_content`.

## Symptôme observé

- OBS 32.2.1 est pilotable en WebSocket après lancement réduit dans la zone de notification.
- Un lancement OBS avec `Start-Process -WindowStyle Hidden` reste bloqué avant l’écoute WebSocket.
- GIMP 3.2.6 démarre en console sans interface et affiche des avertissements répétés sur `libpango-1.0-0.dll` pendant le chargement des greffons Python.

## Cause confirmée

- Le serveur WebSocket OBS était désactivé dans la configuration initiale (`server_enabled=false`) ; le port et le mot de passe passés en ligne de commande ne suffisent pas à l’activer.
- Le mode Windows totalement caché empêche le démarrage fiable d’OBS dans cette installation ; `--minimize-to-tray` avec une fenêtre réduite fonctionne.
- L’installation GIMP contient une incompatibilité locale libpango/PyGObject pour plusieurs greffons Python. Le moteur Script-Fu batch reste exécutable après le chargement lent des greffons.

## Résolution

- Activation locale du serveur OBS dans `C:\Users\kevin\AppData\Roaming\obs-studio\plugin_config\obs-websocket\config.json`.
- Script réutilisable : `work/automation-tests/obs-headless-test.ps1`.
- Le script démarre OBS avec `--minimize-to-tray`, se connecte en WebSocket, lance puis arrête un enregistrement, attend l’arrêt confirmé et vérifie un fichier non vide.
- Script Script-Fu réutilisable pour le test GIMP : `work/automation-tests/gimp-headless-test.scm`.

## Prévention

- Pour OBS, utiliser `--minimize-to-tray` et `-WindowStyle Minimized`; ne pas utiliser `-WindowStyle Hidden` avec cette configuration.
- Activer et protéger le WebSocket avant les commandes de contrôle, avec un port local et un mot de passe non partagé.
- Pour GIMP, utiliser Script-Fu batch plutôt que les greffons Python tant que l’incompatibilité libpango n’est pas corrigée ; accepter un démarrage lent et vérifier le code de sortie et le fichier créé.
- Ne jamais tuer OBS après un enregistrement si la commande WebSocket `Shutdown` peut fermer proprement le processus.

## Validation

- OBS : `PASS`, version OBS `32.2.1`, WebSocket `5.7.4`, `windowHandle=0`, `recordingActiveAfterStop=false`, MP4 produit à `C:\Users\kevin\Videos\2026-09-13 13-45-54.mp4`, taille `1 675 693` octets.
- GIMP : `EXIT=0`, message `batch command executed successfully`, PNG produit à `work/automation-tests/gimp-headless-output.png`, signature PNG valide, dimensions `320×320`, taille `114 123` octets.
- Après les tests : `obsProcesses=0` et `gimpProcesses=0`.

## Contrôle visuel complémentaire

- Inspection du MP4 OBS : les captures à `0,1 s`, `1,1 s` et `2,1 s` sont entièrement noires ; FFmpeg confirme `black_start=0`, `black_end=2,2` et `black_duration=2,2`.
- Le MP4 est techniquement valide mais mesure `1280×720` en `16:9`, avec une durée de `2,266667 s` ; il ne correspond pas encore au format vertical cible `1080×1920` du projet.
- La collection OBS `Untitled.json` contient la scène `Scene` avec `items: []` : aucune source d’écran, de fenêtre, d’image ou de média n’est enregistrée. Les seules entrées actives sont `Desktop Audio` et `Mic/Aux`, ce qui explique l’image noire et le faible niveau audio moyen (`-46,4 dB`).

## Option GIMP seul et revalidation

- Un script Script-Fu dédié a chargé les trois images originales disponibles, les a répétées pour former 9 calques, a redimensionné la composition en `320×568` et a exporté un GIF animé sans interface.
- La sortie `work/automation-tests/gimp-headless-animation-v2.gif` est lisible : 9 images, `320×568`, `5,04 s`, délai `560 ms` par image, taille `710 196` octets. Une image extraite au milieu montre bien la scène et n’est pas noire.
- Le premier essai de re-test OBS avec création automatique de scène/source n’a pas rendu la main après le démarrage ; il a été interrompu et le processus OBS a été arrêté. Cette correction n’est donc pas encore marquée comme validée.

## Limites / risques

- OBS reste un processus actif pendant la capture, même si aucune fenêtre n’est visible.
- Le lancement GIMP est lent et bruyant à cause de libpango ; cela doit être corrigé avant une production par lots fréquente.
- Le test OBS a produit un MP4 dans le dossier Vidéos Windows ; ce fichier est un artefact de test et ne constitue pas un montage final CapCut.
- GIMP seul peut donc préparer les images et générer un GIF/image animée, mais pas fournir le flux final MP4 vertical avec audio et montage CapCut ; cette étape reste à faire avec CapCut ou un outil de rendu vidéo autorisé par le projet.
