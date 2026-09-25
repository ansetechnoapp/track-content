# Dossiers numériques et projet Flow « Maison dans la forêt »

## Contexte

Le 24 septembre 2026, création du projet de production demandé par l’utilisateur dans `project/00000003`, avec Google Flow pour les images/clips et CapCut pour le montage. L’utilisateur a demandé l’analyse du code, l’usage de scripts et de ne pas piloter le navigateur.

## Symptôme observé

- `project/` contenait deux dossiers numérotés (`00000001` et `00000002`) et `Index.md` indiquait `00000003` comme prochain identifiant.
- Aucun script de parité dossier ↔ Studio ↔ CapCut n’existait.
- L’inventaire de départ confirmait deux projets Studio liés et 20 projets CapCut. Le titre `Maison dans la forêt` n’était présent ni dans Studio ni dans CapCut.
- Une première route Next pour lire les fichiers locaux a échoué : son environnement s’exécutait depuis `/bundle`, qui ne contient pas `project/`.

## Cause confirmée

Les fichiers `project/*.md` appartiennent au système de fichiers local Windows; l’API de l’application exécutée dans le worker isolé ne peut pas les lire avec `process.cwd()`. Les projets Studio sont persistés par l’API locale; leur chargement normal dans `/tools` réhydrate ensuite l’espace Redux/IndexedDB. Il fallait garder l’accès fichier côté service Node local et ne pas écrire directement dans D1.

## Résolution

- Ajout de `tools/project-dossier-manager.mjs` avec `audit`, `preview` et `create`. Il calcule le prochain identifiant par maximum compteur/noms numériques, contrôle parité et titres, crée CapCut puis Studio par les API locales prises en charge, garde une tentative partielle pour reprise, puis écrit le dossier et `Index.md`.
- Ajout de `project.dossier-audit` et `project.dossier-create` au registre d’exécution des scripts, et de la commande `pnpm run project:dossiers`.
- Création vérifiée de `00000003` : `Maison dans la forêt`, Studio `projet-5c3f3d60-6c94-4061-af22-78567e96cd5c`, CapCut `7900113B-A39C-40E1-9791-198FD3D29032`. Le brouillon CapCut est vide, vertical 9:16; aucun média ni piste n’a été modifié. La durée structurée Studio est `null`, car l’utilisateur ne l’a pas encore fixée.
- Création des fichiers `Info.md`, `plan.md`, `users.md` (resté vide) et `Prompts.md`. Le pack contient neuf images d’étapes, neuf prompts vidéo détaillés, un gabarit de repères et des règles de continuité. Le style bois/verre, les ouvriers et les 45 secondes sont explicitement des propositions; la durée finale reste à définir.
- Ajout du service Node local limité aux quatre fichiers autorisés, sur `127.0.0.1:8790`, puis d’un outil `/tools` « Dossiers et prompts » pour lire le plan, copier/télécharger le pack et enregistrer les remarques de l’utilisateur dans `users.md` avec détection des modifications concurrentes.
- Le redémarrage de l’ancien service CapCut a été refusé par la politique d’exécution; il est resté intact. Le service dossier séparé a été utilisé pour ne pas interrompre CapCut.
- Mise à jour des règles dans `project/AGENTS.md`.

## Évolution demandée après le démarrage

L’utilisateur a précisé que le script doit servir à toutes les créations futures. L’inspection a trouvé que la première version reprenait des valeurs propres à « Maison dans la forêt » pour chaque nouveau projet. Le gestionnaire a été rendu générique : le titre devient obligatoire, l’identifiant est calculé automatiquement, et les métadonnées connues peuvent être passées en options. Sans information, Studio et les fichiers restent à préciser; l’agent complète ensuite le brief du projet. Le projet existant `00000003` n’est pas réécrit.

L’utilisateur a également demandé que tout futur agent LLM sache découvrir et faire évoluer cet outil. `AGENTS.md` à la racine pointe maintenant vers les consignes de `project/`; celles-ci imposent la routine preview → create → enrichissement → audit et décrivent le diagnostic/réparation en cas d’échec. Le registre des scripts expose les identifiants `project.dossier-create` et `project.dossier-audit`; l’aide CLI indique que l’outil est destiné à l’agent LLM du dépôt.

## Prévention

- Lancer `pnpm run project:dossiers -- audit` avant toute création; le résultat final doit garder le même nombre de dossiers et de projets Studio.
- Utiliser le titre exact pour reconnaître une paire, et `projectId`/`draftId` uniques pour conserver la liaison. Ne jamais calculer un numéro à partir du nombre de dossiers.
- Reprendre une opération interrompue avec le même titre et le même fichier d’état dans `work/project-dossier-operations/`; ne pas recréer CapCut pour une tentative existante.
- Pour une nouvelle création, laisser le script attribuer l’ID. `00000007` ne doit être attribué que si le compteur ou le plus grand dossier indique que `00000006` est déjà consommé; ne jamais forcer un numéro ni combler un trou.
- Fournir uniquement les métadonnées établies; les valeurs inconnues restent ouvertes afin qu’un projet précédent n’impose pas sa catégorie, son format ou son générateur au nouveau.
- À l’entrée dans le dépôt, suivre le renvoi d’`AGENTS.md` vers `project/AGENTS.md`; ne pas présumer qu’un agent découvre un script uniquement par son nom de fichier.
- Démarrer la pile complète avec `pnpm run dev` pour lancer automatiquement le service dossier. Si seule l’application est lancée par `pnpm run dev:app`, lancer aussi `pnpm run project:dossier-server`.
- Lire `users.md` avant d’adapter les prompts; ne pas paraphraser ni supprimer les propos de l’utilisateur.
- Vérifier le quota Flow avant une génération et s’arrêter si un paiement, un abonnement ou des crédits payants sont demandés.

## Validation

- `pnpm run project:dossiers -- audit` après la création : 3 dossiers, 3 projets Studio, 21 projets CapCut inventoriés, prochain ID `00000004`, aucune erreur.
- API Studio relue : titre exact et identifiant CapCut concordants, format `Vidéo verticale 9:16`, durée cible `null`.
- Service dossier relu par HTTP : trois dossiers listés, `00000003` et ses 25 803 caractères de prompts accessibles; `users.md` est vide. Le preflight CORS `PUT` répond 204.
- `pnpm run typecheck` réussi; `node --check` réussi pour le gestionnaire de dossiers, le service local et le lanceur local.
- Suite à la demande de réutilisation, `create` n’a plus de titre ou de brief de maison par défaut; les options descriptives sont facultatives et l’aperçu n’écrit rien.
- Aucun navigateur n’a été piloté; aucun prompt n’a été exécuté dans Flow et aucun test automatisé de génération n’a été lancé.

## Limites

La génération d’images et de vidéos dans Google Flow, la confirmation des choix de direction, l’apport des clips et le montage CapCut restent à faire avec l’utilisateur. Le panneau `/tools` lit le dossier par le service Node local sur le port `8790`.
