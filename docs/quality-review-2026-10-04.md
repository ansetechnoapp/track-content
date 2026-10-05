# Revue qualité du code — 4 octobre 2026

## Portée

Cette revue établit un premier état des lieux de l’organisation du dépôt, de la séparation des responsabilités et des erreurs de persistance visibles dans l’application web et le logiciel natif. Elle s’appuie sur `AGENTS.md`, `project/AGENTS.md`, `project/Index.md`, `memory/index.md`, le plan/rapport Desktop hybride et les sources concernées. Ce n’est pas un audit ligne par ligne de toutes les routes, scripts et modules.

## État observé

- Les frontières principales de l’application web sont déjà identifiées : routes HTTP sous `app/api/`, règles pures sous `app/domain/`, cas d’usage sous `app/features/`, services sous `app/server/`, et façade client Redux/RTK Query sous `app/store/`. Les règles de persistance et de sérialisation sont également explicites dans `AGENTS.md`.
- Le shell Rust/egui est réparti en modules, mais `native/track-content-desktop/src/app.rs` contient encore environ **29 155 lignes**. La mémoire du projet décrit plusieurs extractions récentes; il reste un monolithe qui rend les changements d’interface plus difficiles à isoler et à relire.
- Plusieurs composants web gardent beaucoup de responsabilités dans un seul fichier : `content-production-studio.tsx` (**2 147 lignes**), `content-thought-tree-v3.tsx` (**1 611**), `unified-studio-shell.tsx` (**1 490**), `video-comparison-builder.tsx` (**1 412**) et `capcut-speech-studio.tsx` (**1 382**). `app/store/api.ts` concentre aussi **1 326 lignes** d’endpoints.
- Le rapport hybride distingue correctement la compilation, les tests automatisés et les essais en fenêtre. Cette distinction doit rester la règle : les tests et la compilation ne prouvent pas le comportement réel de WebView2, l’affichage egui ou les parcours CapCut.

## Défaut corrigé pendant cette revue

Dans `SpeechRemover`, l’enregistrement différé des décisions ignorait les rejets réseau et ne vérifiait pas `response.ok`. Le contrat serveur peut aussi renvoyer une réponse positive portant une révision plus récente si une écriture concurrente a déjà été enregistrée. Ces cas pouvaient laisser l’utilisateur croire que ses dernières décisions étaient sauvegardées.

Le composant expose maintenant les états « en attente », « enregistrement », « enregistré » et « échec ». Un échec montre la cause lisible et un bouton de reprise; les réponses HTTP non réussies sont traitées comme des erreurs, les attentes réseau sont bornées, la révision renvoyée doit confirmer celle envoyée et les réponses d’un ancien projet ne remplacent pas le statut du projet courant. Le rendu de cet état est isolé dans `SpeechProjectSaveNotice`.

Validation de cette tranche : ESLint ciblé et `pnpm run typecheck` passent; `git diff --check` passe. Aucun test ni essai graphique n’a été exécuté.

## Priorités de structuration

1. **Protéger les données avant toute extraction.** Pour chaque flux de sauvegarde, rendre visibles les erreurs de transport, les réponses HTTP négatives et les conflits; ne pas assimiler une erreur de lecture à un résultat vide. Garder l’identifiant de projet et la révision dans le contexte de la réponse, offrir une reprise et ne pas annoncer un succès sans accusé fiable.
2. **Réduire `app.rs` par tranches cohérentes.** Extraire un écran ou un flux complet à la fois vers un module dédié. Laisser dans le shell la navigation et la composition de haut niveau; garder les types et helpers privés au plus petit périmètre utile. Vérifier chaque extraction avant de commencer la suivante.
3. **Décomposer les composants web volumineux sans déplacement d’état opportuniste.** Séparer présentation, orchestration et sous-flux autonomes. Garder l’état métier partagé dans Redux/RTK Query ou dans l’autorité de persistance prévue; ne laisser local que l’état d’interface temporaire. Ne pas effectuer une migration Redux au détour d’un simple découpage visuel.
4. **Fractionner les définitions RTK Query par domaine.** Garder un seul `createApi` et son cache, mais déplacer les définitions métier vers des modules injectés par domaine afin de réduire les conflits et de rapprocher les invalidations de leurs contrats.
5. **Garder les preuves de validation par niveau.** Pour chaque tranche, enregistrer séparément contrôles statiques, tests/contrats, compilation, puis parcours utilisateur réellement observé. Un état « compilé » ne vaut pas « accepté en fenêtre ».

## Critères de revue pour chaque tranche

- La responsabilité extraite a un contrat d’entrée/sortie identifiable et un seul propriétaire de persistance.
- Chargement, vide, erreur, actualisation, reprise et état périmé sont distingués lorsque le flux est asynchrone.
- Les erreurs exposées à l’utilisateur expliquent l’action possible et conservent la cause utile; elles n’exposent pas de secret ou de trace interne brute.
- Une réponse tardive ne peut pas écraser les données ou le statut d’un autre `projectId`.
- Les dépendances, commandes et pages touchées respectent les règles du projet; `/tools` reste prioritaire et `/studio` n’est pas étendu.
- La validation rapporte précisément les commandes exécutées et les vérifications manuelles restant ouvertes.

## Suivi de la tranche registre projets

Le diagnostic de la liste des projets a abouti à une projection d’identités séparée des données métier : le script allowlisté vérifie deux snapshots, les titres et IDs exacts, l’inventaire CapCut, le bail du scheduler et le reçu SQLite. Le contrôle transactionnel des lignes a été déplacé avant le commit pour qu’une erreur de relecture ne fasse pas annoncer un échec après une écriture persistée.

Validation observée : compilation native hors ligne, puis `projects list` depuis le binaire compilé. La CLI retourne 7 identités (6 actives, 1 archivée). `00000003` reste bloqué sur le titre CapCut discordant; `00000004` reste archivé avec son brouillon indisponible documenté. Les sept objets signalent `native_business_available=false` : la projection ne charge aucun historique, révision ou artefact métier. Le contrôle global reste `divergent`; cette tranche ne prouve ni la parité complète, ni l’acceptation visuelle de la fenêtre native.

Le premier échec a exposé une redirection AppX propre au profil Windows : le chemin logique `Desktop/agent-inputs` et son chemin réel différaient. Le correctif garde le sous-dossier logique fixe, vérifie son parent réel et n’accepte que les emplacements locaux attendus. La leçon opérationnelle est de comparer les chemins résolus au parent réellement utilisé par la création temporaire, tout en gardant l’allowlist étroite. La revue a aussi corrigé deux rapports d’erreur ambigus : l’échec de l’audit après écriture précise désormais que le reçu validé reste appliqué et rejouable, et l’échec de nettoyage ne remplace plus l’erreur principale.

Le coordinateur partagé pour créer, archiver, renommer ou changer une liaison reste à construire; ces actions restent refusées. La projection de la liste n’alimente pas le cache documentaire `%LOCALAPPDATA%/TrackContent/Desktop/project-dossiers`.

## Limites de cette revue

Les tailles de fichiers sont des indicateurs de risque, pas une preuve qu’un fichier doit être découpé. Une extraction n’est utile que si elle renforce une frontière de responsabilité et réduit le couplage. Les services, scripts vidéo, routes serveur, toutes les surfaces d’erreur, les parcours natifs et les comportements visuels n’ont pas encore été audités intégralement; les prochaines tranches doivent donc partir d’un flux précis et de preuves observables.
