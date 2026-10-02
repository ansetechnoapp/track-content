# Ressources de référence HyperFrames Desktop

## Faits observés

- La page web HyperFrames inclut un MP4 de référence de 10 secondes et télécharge séparément le MP4, le WebM et le VTT d’origine.
- Le workspace Desktop rend ses propres projets mais ne fournissait pas le clip de démonstration depuis sa GUI.
- Fichiers source locaux inspectés : `public/demos/hyperframes-lab.mp4` (50 401 octets), `hyperframes-lab.webm` (83 629 octets) et `hyperframes-lab.vtt` (104 octets). FFprobe : MP4 et WebM 1080×1920, 30/1, 10,000 s.

## Résolution

- `src/hyperframes_resources.rs` incorpore les trois fichiers au binaire et expose un catalogue JSON v1 avec noms, formats MIME, tailles et SHA-256.
- CLI allowlistée : `hyperframes resources` et `hyperframes export-reference <mp4|webm|captions> <absolute-directory>`. L’export refuse le chemin relatif et les ressources inconnues; il conserve un fichier préexistant, ajoute un suffixe SHA-256 en cas de conflit et ne remplace jamais des octets différents.
- L’écran HyperFrames propose le lecteur partagé asynchrone du MP4 et une boîte de sauvegarde pour chaque fichier original. Le média de démonstration reste une ressource de référence, il ne s’inscrit pas comme résultat produit d’un projet.
- Le smoke `test-runtime-package.ps1` contrôle le catalogue et les commandes installées, exporte les trois fichiers dans son profil temporaire, compare tailles/empreintes et vérifie les deux vidéos avec FFprobe.

## Validation

- Build et test Rust avec `gui-diagnostics` : 121 réussis, 0 échec, 1 import D1 local ignoré; build du binaire diagnostique passe.
- CLI source lancée dans un dossier TEMP : trois sorties concordent exactement avec leurs empreintes; export inconnu refusé; les deux vidéos se décodent par FFprobe et satisfont durée/dimensions/FPS.
- Capture framebuffer `hyperframes` sur fixture sans contenu réel : les contrôles de lecture et sauvegarde sont visibles. Cette capture n’actionne pas la lecture/le choix de fichier et n’est pas une validation Release.
- La nouvelle CLI, le lecteur GUI et le smoke étendu sont postérieurs au paquet r33. Ils n’y sont pas inclus tant qu’un nouveau paquet n’est pas assemblé.
