# Runtime natif Windows et HyperFrames hors ligne — 1 octobre 2026

## Faits observés

- `Build-DesktopPackage.ps1` copiait HyperFrames depuis le runtime d’entrée sous `resources/hyperframes`, alors que `tools/hyperframes-native-runner.mjs` cherche l’engin et Chrome sous `TRACK_CONTENT_DESKTOP_RUNTIME_DIR/hyperframes`. Le pont natif fournissait aussi à Remotion un chemin Chromium sous `resources/`.
- HyperFrames 0.8.41 contactait Google Fonts pour compléter les familles d’écriture pendant `check`, même lorsque ses fichiers WOFF2 étaient déjà en cache. Le manifeste du produit déclare cependant qu’aucune dépendance ne doit télécharger au lancement.
- Le dossier de runtime distribué était absent avant préparation. `Prepare-DesktopRuntime.ps1` a ensuite construit `native/track-content-desktop/runtime/` avec Node 22.23.3, Bun 1.3.5, FFmpeg/FFprobe n8.1.2, Python embarqué 3.14.8, VTracer 0.6.12, Pillow 12.3.0, HyperFrames 0.8.41 et Chrome Headless Shell 154.0.8037.92. La résolution HyperFrames a réutilisé 136 paquets pnpm verrouillés en cache.

## Cause

Le contrat des chemins de distribution n’était pas partagé entre l’assembleur, le runner HyperFrames et l’environnement Remotion. La dépendance HyperFrames était également installée sans lockfile stable dans le script de préparation, et le code compilé tentait encore de récupérer des polices sur le réseau.

## Résolution

- L’assembleur place maintenant le runtime HyperFrames sous `runtime/hyperframes`, l’exclut de la copie redondante de l’arborescence source et transmet le même Chrome Headless Shell à Remotion.
- `Prepare-DesktopRuntime.ps1` copie le manifeste et le lockfile versionnés de `packaging/hyperframes-runtime/`, puis utilise `pnpm install --frozen-lockfile --ignore-scripts`.
- Le script `patch-offline-fonts.mjs` cible exactement HyperFrames 0.8.41 et insère un marqueur contrôlé dans le bundle. Il est idempotent et échoue sans écrire si la version ou le point d’insertion change. Le précontrôle natif vérifie la présence du marqueur.
- Le runner exige maintenant un runtime cohérent, décrit les chemins absents directement et n’autorise aucun téléchargement d’engin, de navigateur ou de police.
- Le smoke test du paquet temporaire vérifie aussi les 3 presets/9 poses stickman, exporte le MP4 depuis le binaire installé et exige que son FFmpeg embarqué décode une image.
- Le premier essai étendu du smoke test s’est arrêté alors que PowerShell transformait le stderr informatif d’HyperFrames en exception via `2>&1` sous `$ErrorActionPreference = 'Stop'`. Le contrôle lance maintenant HyperFrames avec `Start-Process`, conserve stdout/stderr séparément et décide selon le code de sortie.

## Prévention

- Garder `runtime/hyperframes` comme emplacement commun aux runners et au pont Remotion; ne pas le ranger sous les ressources de composition.
- Conserver les dépendances HyperFrames dans le lockfile autonome, avec scripts d’installation désactivés.
- À chaque mise à jour d’HyperFrames, revoir le patch hors ligne et son point d’insertion, puis exécuter un `check` sans réseau avant de déclarer le runtime prêt.
- Dans les tests PowerShell, ne pas fusionner stderr natif avec `2>&1` quand une commande peut émettre un diagnostic informatif; préserver les deux journaux séparément et vérifier son code de sortie.
- Le correctif coupe les suppléments distants de Google Fonts; les glyphes non latins et les compositions multilingues restent à vérifier avant d’étendre la portée linguistique.

## Validation

- `Prepare-DesktopRuntime.ps1` : runtime assemblé; Node, Bun, Chrome, Python/VTracer/Pillow, FFmpeg/FFprobe et encodeur H.264 contrôlés par le script.
- `HyperFrames check --no-browser-gpu` depuis la composition versionnée : réussi, 0 erreur, 0 avertissement, 0 problème de mise en page; le journal n’affiche plus la récupération de polices Google Fonts.
- Tests Node ciblés HyperFrames, patch offline et options Chromium Remotion : 13/13 réussis.
- `pnpm run scripts:resources` : 24 026 Mio libres contre une réserve de 8 192 Mio; budget CPU fixé à 4 threads.
- L’archive 0.1.0 de 679 855 581 octets a été installée sous un `LOCALAPPDATA` temporaire; la CLI installée renvoie 18 modules et 2 pages, le précontrôle est prêt, le garde réseau ne relève aucun `fetch`, et la désinstallation préserve un fichier de données témoin.
- Le smoke test étendu de l’archive installée confirme les 3 presets et 9 poses, exporte son MP4 stickman et le décode avec `runtime/ffmpeg.exe`; HyperFrames `check` passe après capture séparée des flux, sans tentative réseau, puis la désinstallation conserve les données.

## Limites

Le runtime et le ZIP sont générés localement et ignorés par Git. Le parcours installé CLI, ressources stickman/FFmpeg, précontrôle et `check` est vérifié, mais la fenêtre egui, l’import utilisateur et le rendu HyperFrames réel depuis egui restent à valider. Cette correction de distribution ne termine pas la migration des 18 modules `/tools`.
