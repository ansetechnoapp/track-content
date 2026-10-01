# Module HyperFrames natif — 1 octobre 2026

## Faits observés

- La page `/tools?tool=hyperframes` expose un rendu de laboratoire de 10 secondes en portrait, les qualités `preview` et `final`, et les commandes HyperFrames 0.8.41/FFmpeg à copier. Le moteur existant appelle `pnpm dlx` et cherche la composition dans `work/hyperframes-lab`.
- La composition `index.html`, son manifeste, sa metadata et GSAP local étaient uniquement présents dans le dossier de travail ignoré par Git. Le paquet HyperFrames et Chrome Headless Shell n’étaient pas présents dans les ressources natives du dépôt.
- Le produit natif suit les opérations et sorties depuis l’allowlist du registre; le pont conservait seulement les journaux d’un processus après sa fin, sans progression de frame exploitable par egui.

## Cause

Le catalogue HyperFrames était seulement descriptif. Son ancien parcours supposait le dépôt et pouvait télécharger le moteur ou le navigateur pendant le rendu; il n’était donc pas adapté à une application installée sans dépôt ni réseau au lancement. La composition utilisée par l’exemple n’était pas versionnée avec le prototype natif.

## Résolution

- Versionné sous `native/track-content-desktop/resources/hyperframes-lab/` la composition HTML, la configuration, les métadonnées et GSAP avec son fichier de licence.
- Ajouté `tools/hyperframes-native-runner.mjs` avec les actions fermées `preflight`/`render`, vérification SQLite du `projectId`, des chemins Desktop, du moteur, de Chrome Headless Shell, FFmpeg, H.264 logiciel, de l’espace et du bail de rendu. Le runner n’appelle aucun téléchargement; si une dépendance manque, le précontrôle expose les blocages.
- Ajouté `hyperframes.preflight` et `hyperframes.render` au registre, la confirmation Desktop obligatoire pour le rendu, le budget `heavy-render`, l’annulation via marqueur et le journal de progression par run/projet sous `Desktop/agent-progress`.
- Ajouté l’écran egui dédié avec choix aperçu/standard, contexte `projectId`, précontrôle/rendu depuis le registre, progression du job, résultats MP4/WebM/rapport, ouverture des fichiers, copie des chemins/rapports et historique des opérations.
- Les reçus v1, rapports et sorties sont vérifiés par projet, taille et SHA-256 puis enregistrés dans SQLite; une erreur de validation ou de persistance produit un état visible.
- Ajouté les schémas HyperFrames v1, le manifeste des ressources requises, `pnpm run hyperframes:desktop` pour les commandes d’inspection/plan, la doc des outils vidéo et la matrice de parité.

## Prévention

- Ne pas réintroduire `pnpm dlx`, de téléchargement Chrome ou de rendu cloud dans le runner natif.
- Avant l’installation, fournir HyperFrames `0.8.41`, Chrome Headless Shell et FFmpeg aux chemins exacts du manifeste `resources/runtime-requirements.json`; le précontrôle doit continuer à échouer clairement quand un fichier manque.
- Garder l’action de rendu derrière l’approbation GUI et le bail RAM/CPU. Vérifier les chemins des artefacts contre la racine Desktop et les empreintes avant l’inscription SQLite.
- Conserver le statut `partiel` tant que le runtime complet, le rendu de bout en bout, le lecteur et l’installateur autonome ne sont pas validés.

## Validation réalisée

- `node --check` du runner et du gestionnaire de scripts : réussi.
- `node --test tests/hyperframes-native-runner.test.mjs tests/agent-script-manager-contract.test.mjs tests/local-runtime.test.mjs` : 13/13 réussis.
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 48/48 réussis après ajout de l’écran, du reçu SQLite et du pont de progression.
- `pnpm run scripts:doctor` : catalogue cohérent, 53 scripts, 5 raccourcis, 57 commandes pnpm.
- `cargo fmt -- --check` n’a pas pu tourner : le composant `rustfmt` n’est pas installé dans le toolchain actif.

## Limites

Le paquet moteur HyperFrames, Chrome Headless Shell et FFmpeg n’est pas encore construit/distribué; aucun rendu HyperFrames réel n’a été lancé depuis egui. La vérification du reçu couvre le JSON, la taille et les empreintes; un contrôle média ffprobe et la lecture vidéo intégrée restent à faire. Ce module n’achève ni la migration des autres outils, ni l’installateur. `/tools` reste actif pendant la transition.
