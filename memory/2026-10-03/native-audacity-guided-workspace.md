# Parcours guidé Audacity dans Track Content Desktop — 3 octobre 2026

## Faits observés

- Le registre natif contient déjà les 13 actions Audacity, les gardes du runner, les approbations Desktop, les reçus SQLite et le préflight/apply CapCut append-only.
- L’écran Audio réutilisait surtout le formulaire générique. Le fichier `.aup3`, les identifiants de piste et de run, la variante et plusieurs champs de liaison devaient être copiés ou ressaisis.
- La GUI avait déjà le catalogue des sorties d’un run, l’ouverture/copie/enregistrement des artefacts et la comparaison audio A/B. La liste des runs provenait de `audacity.watch-status`, sans actualisation périodique dans l’écran métier.

## Cause confirmée

Les actions backend étaient raccordées, mais le module Audio ne possédait pas de workflow qui conservait et transmettait le contexte entre `project-info`, `link-preflight`, `link-save`, `watch-status`, `run-files`, `run-approve` et les actions CapCut.

## Résolution appliquée

- L’écran egui Audio dédié propose un sélecteur Windows filtré sur `.aup3`, vérifie l’existence du fichier et impose l’égalité exacte entre son titre et le titre du projet Desktop.
- Les pistes, liaisons et runs sont lus par les commandes allowlistées existantes. L’interface reprend les valeurs du fichier sélectionné, de la piste choisie, du projet Desktop et du run sélectionné; les champs d’identité restent en lecture seule, y compris dans le formulaire générique.
- Les opérations de liaison, surveillance, sélection de variante et CapCut sont regroupées par étape. Le statut du watcher se rafraîchit toutes les cinq secondes quand le service et la surveillance sont actifs, en utilisant un plan puis une exécution de la commande de lecture seule existante.
- Les sorties `run-files` restent affichées pendant que le statut est rafraîchi. Les approbations audio et transcription ont des contrôles séparés; les états d’approbation Desktop existants sont conservés. Le snapshot public d’un run expose désormais seulement `variantProfile`, `audioApproved` et `transcriptionApproved` depuis son approbation persistée. Desktop utilise cette approbation lorsqu’elle est présente et ne consulte le reçu d’opération local qu’avec un snapshot historique qui omet encore le champ. Une approbation publique explicitement nulle bloque l’ajout. Le préflight exige toujours que la variante choisie corresponde exactement au profil approuvé et soit prête.
- La variante choisie doit figurer parmi les sorties prêtes. Le préflight CapCut est lié au projectId, au draftId, au titre, au run et à la variante courants; l’application conserve les gardes et l’écriture append-only existantes.
- Les 13 actions allowlistées restent accessibles dans une section avancée. La matrice `native/track-content-desktop/docs/tool-parity.md` décrit le nouveau parcours et ses validations restantes.

## Prévention

- Ne jamais recopier ou retaper les projectId, draftId, chemin, identifiant de piste ou runId que le Desktop peut reprendre du projet actif ou des reçus allowlistés.
- Une approbation audio reste distincte de l’approbation de transcription; la confirmation Desktop est une troisième garde séparée.
- Toute écriture CapCut doit garder son préflight courant et confirmer encore le draftId/titre exacts côté runner avant d’ajouter une piste.
- L’actualisation automatique reste limitée à `audacity.watch-status` et ne lance pas d’action d’écriture.

## Validation

- Revue statique des contrats et des structures de sortie de `tools/agent-script-registry.mjs`, `tools/audacity-native-runner.mjs`, `tools/audacity-pipeline-service.mjs` et de l’interface native.
- Un test de contrat dédié couvre la sérialisation des trois champs d’approbation et la distinction entre `approval: null` et l’absence du champ dans les anciens runs. Des cas unitaires Rust couvrent la priorité du snapshot et le repli historique; ni ce test Node ni ces tests Rust n’ont été exécutés pendant l’assemblage partagé.
- Aucun Cargo/build, test Node, traitement FFmpeg ou lancement d’Audacity n’a été exécuté pendant cette tranche, selon la consigne d’assemblage partagé. Ces validations doivent être exécutées par le coordinateur après l’assemblage.

## Limites restantes

- Le comportement d’egui, la lecture réelle des sorties, l’actualisation du watcher contre une session Audacity réelle, la reprise du run et l’écriture sur une copie CapCut restent à valider. Le test de sérialisation et les tests Rust ajoutés restent à exécuter après l’assemblage.
- L’installateur doit être reconstruit et testé après intégration de l’assemblage complet. Cette tranche ne valide pas la parité de tous les modules Desktop avec `/tools`.
