# Modèles Whisper dans le paquet natif

## Faits observés

Le paquet r32 contient `tools/whisper/Release/whisper-cli.exe` et ses DLL, mais pas `models/ggml-base.bin` ni `models/ggml-silero-v6.2.0.bin`. Speech et Audacity cherchent ces fichiers sous leur répertoire de travail, qui est la racine de l’installation native. Les fichiers existent dans le dépôt (59 707 625 et 885 098 octets), avec l’en-tête GGML `6C-6D-67-67`; le moteur local démarre avec `--help`.

## Cause confirmée

Le packager copiait `tools/`, les ressources et le runtime, sans inclure le dossier des modèles. La présence des scripts et du binaire ne suffisait donc pas à rendre la transcription autonome.

## Résolution appliquée

- Le packager vérifie les deux modèles et le moteur avant les étapes coûteuses; `-ModelRoot` permet une autre source locale explicite.
- Copies vérifiées dans `models/`, provenance sans chemin machine, SHA-256 et tailles; modèles, test de chargement, moteur et backends CPU dans le manifeste.
- Nouveau test installé : WAV synthétique 16 kHz mono de deux secondes, décodage Whisper CPU, résultat JSON et chargement VAD, sources et modèles inchangés. Estimation conforme au runner Speech existant : 6144 Mio, 2 threads, réserve système intacte.

## Prévention

Auditer les fichiers de modèles, pas seulement les points d’entrée. Vérifier les dépendances et leur destination avant l’inférence. Ne pas utiliser un chemin du dépôt ou un override hôte pour valider l’autonomie du paquet.

## Validation

Le test passe 1/1 sur une distribution minimale copiée sous `%TEMP%`, puis 1/1 depuis le ZIP r33 extrait et installé dans un profil temporaire hors dépôt. Whisper produit son JSON et charge le VAD; le WAV et les modèles gardent leurs empreintes. ESLint et syntaxe du packager passent. L’assembleur vérifie 85 fichiers critiques; 7-Zip et le smoke complet embarqué r33 passent avec code 0. Détails dans [le compte rendu r33](native-release-package-r33.md).

## Limites

Cette validation prouve le chargement des modèles; elle ne valide pas une transcription de voix réelle, l’analyse Speech approuvée dans egui, les modes retirer/séparer, ni les parcours Audacity réels. Aucun source, dossier ou brouillon utilisateur n’est modifié.
