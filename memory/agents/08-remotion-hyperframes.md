# Moteur de rendu vidéo officiel et historique de migration

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

## Décision officielle : Canvas 2D + WebCodecs

- Le moteur canonique de composition vidéo de Track Content est un rendu déterministe **Canvas 2D + WebCodecs H.264**. Son contexte de navigateur suit la règle de [07 — navigateur autorisé](./07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé). L’image de chaque frame est dessinée sur Canvas, puis remise directement à `VideoEncoder`; le temps d’une frame dépend d’un index/frame ou d’un temps explicite, jamais de délais `sleep`.
- La méthode ne requiert pas Playwright. Le runner du logiciel orchestre la page de rendu intégrée, la progression, l’annulation, les ressources et les reçus. L’accélération matérielle est demandée et rapportée à partir de ce que WebCodecs a réellement sélectionné, sans la présumer.
- WebCodecs encode le flux vidéo. FFmpeg demeure l’outil de finition pour le muxage AAC de l’audio, les conversions explicitement requises et les contrôles FFprobe/lecture complète; il ne réencode pas chaque frame du rendu Canvas en fonctionnement normal.
- Ce moteur sert à composer les scènes graphiques et animations générées dans Track Content. Il ne remplace ni CapCut comme éditeur final, ni les outils dédiés à la capture, à la voix, aux médias importés ou aux opérations de montage.
- **Aucune nouvelle composition ne doit être créée pour HyperFrames.** Les compositions, modèles et runners HyperFrames déjà présents sont désormais le chemin historique à migrer; conserver leurs sources, reçus et sorties comme références tant que la parité Canvas n’est pas validée.
- État honnête de l’intégration au 9 octobre 2026 : la décision d’architecture est officielle, mais le runner natif existant appelle encore HyperFrames. Le test Canvas/WebCodecs disponible est synthétique et n’est pas encore un rendu de composition réelle avec audio. Ne pas décrire l’application comme déjà migrée ni annoncer un gain de production établi. La migration du runner, des modèles et de leurs interfaces doit remplacer les points d’entrée HyperFrames avant que l’exécution ne soit exclusivement Canvas/WebCodecs.
- Mise à jour du 15 octobre 2026, sur preuve documentaire et non sur un rendu de cette session : le projet `00000009` a produit un master Canvas 2D + WebCodecs réel avec narration (60 s, 1080 × 1920, 30 i/s, `production/canvas-webcodecs/renders/8c267d0b-b3f5-4544-bfaa-f8d671604354-final.mp4`, empreinte et décodage consignés dans son `production/quality-review.md`). La phrase ci-dessus « pas encore un rendu de composition réelle avec audio » est donc périmée sur ce point. Ce qui reste non établi : le **runner natif du logiciel** (les modèles et interfaces qui appellent encore HyperFrames) et un gain de production mesuré.
- Conséquence pratique pour les dossiers de production : l’étiquette « HyperFrames Canvas/WebCodecs » dans un `Info.md` ou un `Prompts.md` n’est pas un choix de moteur. Écrire explicitement **Canvas 2D + WebCodecs** pour toute nouvelle composition ; ne pas ouvrir de projet HyperFrames pour cela.

## Contrat des compositions Canvas

- Séparer les données de composition, le dessin Canvas et l’orchestration de rendu. Le code de frame est déterministe, sans état caché dépendant de l’ordre d’appel, et permet de rendre directement n’importe quelle frame.
- Fixer dimensions, cadence, durée, ordre des calques, polices, profils colorimétriques et règles d’alpha dans un manifeste versionné. Le même manifeste alimente l’aperçu et le rendu final; seule la résolution ou le niveau de qualité déclaré peut varier.
- Préserver visuels, médias, cadence, transitions, durée et synchronisation audio lors de la migration. Comparer des frames échantillonnées et l’export complet avant de retirer un chemin HyperFrames historique.
- Tous les rendus lourds passent par `tools/resource-scheduler.mjs`, réservent `heavy-render`, inscrivent les processus enfants, appliquent l’annulation et publient un reçu lié au projet et à la somme SHA-256 des entrées.
- Le précontrôle doit vérifier la surface intégrée selon le fichier 07, la disponibilité réelle de H.264 WebCodecs, FFmpeg/FFprobe, l’audio, la destination, l’espace, les identifiants projet et le bail avant de démarrer le rendu.

## HyperFrames, Remotion et historique

- HyperFrames n’est plus le moteur officiel pour de nouvelles compositions. Ne pas ajouter de dépendance, runner, bootstrap ou nouveau contenu HyperFrames; les points d’entrée historiques restent des références de migration. Toute reprise d’exécution suit le contexte du fichier 07 avant de démarrer leur ancien runner.
- Toute découverte fortuite de Remotion encore exploitable — dépendance dans `package.json`, import, composition, script de rendu ou fixture — doit être évaluée pour migration vers le moteur officiel Canvas/WebCodecs; retirer le code et les dépendances Remotion uniquement après validation de la parité visuelle et sonore. L’interdiction porte sur le code exécutable, pas sur les traces de preuve : les skills `.agents/skills/remotion-to-hyperframes/` et `.agents/skills/hyperframes*`, les médias conservant leur provenance, les commits, journaux et notes historiques ne sont pas nettoyés.
- Les anciennes sources Remotion déjà migrées restent supprimées. Toute reprise explicite d’une source historique suit le contrat Canvas officiel, garde le fichier source intact et compare les rendus de référence avant de clôturer la migration.
- Les anciens MP4/MOV et manifestes conservent leur provenance réelle. Ne pas les renommer ni prétendre qu’ils ont été rendus par Canvas/WebCodecs sans nouveau rendu vérifié.
- Conserver l’état vérifiable et les limites de parité dans `memory/index.md` et le compte rendu daté; respecter le scheduler partagé pour tout rendu.
