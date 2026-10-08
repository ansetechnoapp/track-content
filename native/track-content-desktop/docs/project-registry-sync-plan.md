# Registre projet commun — analyse CTO et plan de synchronisation

## État vérifié du 5 octobre 2026

La création par le gestionnaire journalisé est raccordée au formulaire natif, à la CLI et au web via le service Node des dossiers. Le profil Desktop est partagé hors AppX, et les listes lisent directement le registre source. Les anciens blocages de création décrits ci-dessous sont historiques pour ce parcours; archivage et changement de liaison restent séparés. Voir [la résolution et ses limites de validation](../../../memory/2026-10-05/desktop-project-coordinator-resolution.md). Les audits actuels comptent sept projets (six actifs et une archive), le titre `00000003` est aligné et une capture native montre la liste depuis un profil vide.

Date de décision : **4 octobre 2026**. Cette décision remplace l’ancienne règle D08 qui interdisait toute synchronisation d’identité entre D1/web et SQLite/Desktop. Elle ne fusionne pas leurs historiques, brouillons, opérations ou données métier.

Le parcours utilisateur natif détaillé, son vocabulaire, l’assistant de création, le contrat de reprise et le phasage UI sont dans le [plan CTO de création de projet](./native-project-creation-ux-plan.md).

## Avancement — 4 octobre 2026

L’audit partagé v3 et sa présentation dans le gestionnaire `/tools` sont livrés. Depuis l’écran natif **Projets**, **Créer un projet** ouvre ce même gestionnaire dans la WebView de la fenêtre Desktop. Le titre est demandé en premier; les identifiants restent attribués par le service. La création, l’archivage et les modifications d’identité restent refusés côté serveur tant que le coordinateur n’exécute pas et ne vérifie pas toutes les projections.

Une tentative antérieure d’importer D1 vers SQLite au démarrage/toutes les 30 secondes a été retirée : elle importait les données métier avec `apply_d1_import`, sans vérifier le nom réel dans l’inventaire CapCut ni prendre le bail du scheduler. Elle a été remplacée par une projection séparée et limitée aux identités.

Le 4 octobre 2026, `projects sync` a projeté avec succès les sept identités dans `project_registry` SQLite sous le script allowlisté et le verrou `project-registry-write`. Le reçu confirme 7 projets (6 actifs, 1 archivé), 7 lignes insérées, aucune mise à jour et 2 liaisons non vérifiées. L’audit après écriture compte 7 dossiers à la racine canonique Desktop (son pointeur vise directement le `project/` du dépôt), 7 identités SQLite et 7 projets Studio/D1. Cela ne représente pas une copie de fichiers dans `%LOCALAPPDATA%\\TrackContent\\Desktop\\project-dossiers`; le cache documentaire local reste séparé. L’audit conserve exactement les deux constats CapCut suivants : le nom observé du `draftId` de `00000003` diffère du titre canonique; le brouillon lié de `00000004` est absent, tandis que Studio confirme l’archive et les documents attendent explicitement une décision de remplacement. Le statut global reste donc « divergence », sans fausse parité.

`projects list`, `projects show` et `agent context` relancent le même précontrôle/synchronisation avant de répondre; l’interface Projets est raccordée à une tentative au démarrage et à un rafraîchissement toutes les 60 secondes. Le parcours agent `projects list` a renvoyé les sept identités et les deux états de liaison non vérifiés. Les lignes projet indiquent explicitement que les données métier natives ne sont pas importées; aucune révision, opération ou artefact n’est fabriqué. La création/archivage/mutation d’identité et leur coordination de bout en bout entre `/tools` et Desktop restent hors de cette tranche.

Le premier essai de projection s’est arrêté avant SQLite : dans ce profil Windows, le chemin logique `%LOCALAPPDATA%\\TrackContent\\Desktop\\agent-inputs` est redirigé sous `Packages\\OpenAI.Codex_*\\LocalCache\\Local\\TrackContent\\Desktop\\agent-inputs`, alors que le chemin `Desktop` renvoyé par `realpath` reste l’alias logique. Le contrôle a été corrigé pour exiger le sous-dossier fixe `agent-inputs`, refuser un lien symbolique ordinaire et vérifier le fichier temporaire contre le chemin réel de ce parent, en n’autorisant que l’emplacement AppX observé. La tentative suivante a réussi; aucun contrôle de confinement n’a été retiré.

## Reprise du cache dans l’interface — 5 octobre 2026

La capture Desktop montrait zéro projet après l’échec du script de synchronisation. L’audit en lecture seule du 5 octobre a pourtant relu sept identités dans le cache `project_registry` SQLite (six actives, une archivée); Studio/D1 ne répondait pas (`fetch failed`). L’écran conservait donc une ancienne liste en mémoire après l’échec au lieu de relire la projection déjà commitée.

L’écran relit maintenant le cache Desktop avant chaque tentative automatique et après un échec. Il affiche les lignes disponibles avec un avis explicite de synchronisation non vérifiée; une liaison CapCut précédemment vérifiée est présentée comme une observation de la dernière synchronisation tant qu’un reçu frais n’est pas revenu. L’état d’échec affiche la dernière ligne `stderr` du run plutôt que seulement son code de sortie. Les tentatives automatiques restent au démarrage, toutes les 60 secondes après succès et toutes les 30 secondes après échec; `projects list`, `projects show` et `agent context` continuent de pré-synchroniser avant réponse.

Les consignes racine et `project/AGENTS.md` demandent aussi aux agents d’appeler `projects sync` et de contrôler `projects list` immédiatement après chaque création réussie, sans attendre que l’utilisateur le redemande.

La correction n’a pas modifié les identités. Tant que Studio/D1 ne répond pas, aucune nouvelle projection n’est appliquée et aucune parité actuelle n’est annoncée. Le contrôle `cargo check --locked --jobs 2` a réussi sous le bail partagé du scheduler. La fenêtre Desktop après reconstruction reste à vérifier.

## Décision

`project/` est le registre canonique commun des identités et du nombre total de projets de production. Chaque dossier numérique représente un projet. `Info.md` porte son `folderId`, son `projectId`, son titre exact et son `draftId`; `Index.md` est une vue générée à partir du registre et des systèmes concernés. Les projets archivés restent dans le registre et dans le décompte. Les brouillons CapCut non liés n’augmentent pas ce décompte.

Les catalogues Studio/D1 et SQLite/Desktop restent nécessaires à leurs fonctions respectives, mais leur identité projet est une projection du registre. Leurs contenus métier restent dans leur base d’origine. Il faut synchroniser les identités au moyen d’un coordinateur unique et contrôlé; ne pas recopier les bases entières ni réaliser une fusion générale des données.

## Constat établi dans le dépôt

Le contrôle initial du 4 octobre 2026 a observé :

| Source | État constaté |
|---|---:|
| Dossiers numériques dans `project/` | **7** (`00000001` à `00000007`) |
| Entrées dossier dans `project/Index.md` | **7** |
| Projets dans SQLite Desktop de `%LOCALAPPDATA%\TrackContent\Desktop\track-content.db` | **0** |
| Dossiers importés dans `%LOCALAPPDATA%\TrackContent\Desktop\project-dossiers` | **0** |
| Session Tools/D1 | Service local attendu confirmé; D1 prête |
| Projets Studio/D1 | **7** : 6 actifs, 1 archivé |
| Service/inventaire CapCut local | Service `speech-removal` prêt; inventaire de **25** brouillons |
| Draft IDs du registre trouvés dans CapCut | **6/7**; le projet archivé peut ne plus avoir son brouillon |
| Liaison `00000003` | `draft_meta_info.draft_name` vaut `Maison-dans-la-foret-1790276683027-1aabcea7`; `draft_content.json.name`, Studio et `Info.md` valent `Maison dans la forêt` |
| Audit web dossier ↔ Studio ↔ CapCut | Échec : écart de titre CapCut pour `00000003` et vues générées d’`Index.md` obsolètes |

La session, les capacités du service CapCut et les chemins de données ont été contrôlés; ces comptes sont une observation live du 4 octobre. La parité globale est **en écart côté Desktop**. Le conflit de nom `00000003` est réel dans les champs que le code actuel traite comme canoniques, mais l’interface CapCut n’a pas été observée; aucune des valeurs en conflit n’a été réécrite.

**Évolution du profil depuis cet audit :** à partir de la correction du 8 octobre 2026, le profil Desktop par défaut vient de `%USERPROFILE%\.track-content\TrackContent\Desktop`, conformément à `desktop_data.rs`. Les lignes et chemins du contrôle initial du 4 octobre restent une photographie historique. L’ancien emplacement `%LOCALAPPDATA%\TrackContent\NativePrototype` est conservé uniquement comme source de migration de la base historique.

Les deux parcours d’écriture restent indépendants. `/tools` et `project-dossier-manager` créent/reprennent CapCut, Studio/D1 et le dossier source avec journal de reprise. Le parcours natif peut créer le projet dans SQLite puis écrire un dossier dans le profil Desktop partagé, sans serveur web. L’import D1 et l’import des dossiers dans Desktop sont deux étapes distinctes; l’import des dossiers copie les fichiers et n’est pas un watcher. Le `DossierStore` natif découvre explicitement `%USERPROFILE%\.track-content\TrackContent\Desktop\project-dossiers` comme racine opérationnelle. Ainsi, une création native hors ligne peut exister dans Desktop sans dossier source ni projet D1, tandis qu’une création web peut ne pas exister dans SQLite avant un import natif.

La cause n’est donc pas un compteur erroné. Il existe deux commandes d’écriture et des imports manuels, sans révision commune, accusé de synchronisation ni point de commit partagé.

## Contrat cible

1. **Identité unique** : `folderId`, `projectId`, titre exact et `draftId` sont relus depuis le registre et doivent être uniques. Aucun appariement par titre proche, chemin, ordre, durée ou index seul.
2. **Même ensemble** : le nombre total des dossiers numériques, des projets Studio (archives comprises) et des projets Desktop doit être identique; leurs ensembles `projectId` et liaisons doivent aussi être identiques.
3. **CapCut lié seulement** : un projet actif a exactement un brouillon CapCut au titre exact; un projet archivé dont le brouillon a disparu reste compté si l’exception est documentée. Les autres brouillons locaux ne font pas partie du total.
4. **Un seul coordinateur** : les parcours natif et `/tools` soumettent des demandes versionnées au même gestionnaire d’identité. Aucun écran ne crée sa propre paire, son propre `projectId` ou son propre compteur.
5. **Commit contrôlé** : précontrôle de toutes les dépendances et empreintes, verrou partagé `project-registry-write`, saga idempotente et journalisée, puis relecture des trois registres. Les systèmes ne partagent pas de transaction ACID; les étapes sont suivies séparément et toute projection reste marquée non synchronisée jusqu’au reçu final. Une interruption garde une reprise explicite; elle ne crée jamais une seconde paire.
6. **Pas de fausse parité** : si l’un des participants est absent, l’interface indique l’instant du dernier contrôle et « non synchronisé ». Toute mutation d’identité est refusée jusqu’à ce que le coordinateur puisse vérifier et terminer la transaction logique.
7. **Rafraîchissement fréquent** : audit au démarrage, avant l’ouverture/sélection d’un projet, après toute mutation et lors du retour d’un mode à l’autre. Quand les deux vues restent ouvertes, comparer la révision au moins toutes les 30 secondes et quand le watcher détecte un changement de `project/`.
8. **Réparation prudente** : une vue `Index.md` calculée peut être régénérée. Un conflit de projet, une disparition de dossier, un doublon ou un titre/draft contradictoire n’est jamais corrigé par suppression, renommage, réattribution ou archivage automatique.

L’invariant strict implique que les mutations d’identité soient bloquées lorsque le service nécessaire est hors ligne. Une file hors ligne peut conserver une demande, mais le projet ne devient pas visible comme « synchronisé » ni inclus comme projet validé tant que les projections n’ont pas accusé réception. Il faut afficher cet état explicitement.

## Architecture de la solution

### Révision du registre

Calculer une empreinte déterministe sur les dossiers numériques triés et les champs d’identité canoniques de chaque `Info.md`. Stocker la révision/empreinte appliquée dans D1 et SQLite, ainsi qu’un reçu horodaté de chaque synchronisation. `Index.md` reste généré; il ne devient pas une seconde source de vérité.

### Coordinateur

Le gestionnaire de projet existant devient le seul coordinateur. Son contrat devra accepter des requêtes fermées et versionnées depuis les deux modes, valider l’identité complète, acquérir les verrous du scheduler, enregistrer un `operationId`, exécuter les changements idempotents par les API de domaine, mettre à jour le dossier source, importer/actualiser SQLite et vérifier les résultats avant de retourner `committed`. Le journal expose `pending`, `running`, `partially_applied`, `committed` ou `needs_resolution`; il reprend la même opération après panne. Le cache Desktop ne peut être annoncé synchronisé avant le reçu final. Les interfaces ne reçoivent ni shell libre ni JavaScript à exécuter.

La première mise en place doit réutiliser le journal de reprise déjà présent dans `project-dossier-manager`, le scheduler partagé et les importeurs D1/Dossiers Desktop; elle ne doit pas écrire directement dans les tables D1 ou CapCut. La création native indépendante `desktop.project-dossier-create` doit ensuite être routée dans ce coordinateur ou être suspendue pour les changements d’identité tant que la synchronisation centrale n’est pas prête.

### Interfaces

- `/tools` reste la surface web prioritaire. Son inventaire affiche le total actif/archivé et la révision du registre; les créations, archives et changements d’identité attendent le reçu du coordinateur.
- Desktop utilise la racine `project/` configurée comme source; `%LOCALAPPDATA%` garde SQLite, reçus, historiques et cache documentaire. Avant d’afficher un cache comme frais, Desktop vérifie son empreinte et synchronise les identités.
- Au changement de mode, la destination attend le contrôle/rattrapage. Les actions métier hors ligne peuvent rester disponibles si elles n’affectent pas l’identité, mais l’état du registre demeure visible comme ancien/non vérifié.

### Reprise et conflits

Les opérations sont sérialisées par registre et par brouillon. Les étapes déjà confirmées sont rejouées idempotemment; les écarts sont exposés avec `operationId`, `projectId`, `folderId`, empreintes attendue/observée et dernière étape validée. Une divergence concurrente bloque uniquement le projet concerné et demande une résolution explicite. On ne remplace pas silencieusement D1, SQLite, `Info.md` ou les notes utilisateur.

## Phases de réalisation

| Phase | Travail | Porte de sortie |
|---|---|---|
| 0 — Visibilité | Audit `project:registry-audit` en lecture seule, comptes exacts et indisponibilités exposés | Livré; l’audit reste volontairement divergent sur le titre CapCut `00000003` |
| 1 — Projection d’identité Desktop | Source canonique vérifiée et mémorisée, snapshot à empreinte, projection SQLite dédiée et reçu idempotent | Livré pour les 7 identités; les données métier restent dans leur stockage d’origine |
| 2 — Coordinateur des mutations | Raccorder création, liaison, renommage et archivage de `/tools` et Desktop à un seul gestionnaire contrôlé | À faire; aucune nouvelle paire ni mutation d’identité ne doit contourner le gestionnaire |
| 3 — Rafraîchissement des vues | Synchronisation au démarrage/60 s dans l’interface et avant les commandes agent; état et erreurs visibles | Code et CLI vérifiés; l’exécution en fenêtre et le parcours quotidien restent à qualifier |
| 4 — Résolution des écarts initiaux | Conserver les projets avec des liaisons manquantes/bloquées sans invention; résoudre les titres seulement par décision explicite | 7 identités visibles; la parité complète attend la résolution explicite de `00000003` et l’état de remplacement de `00000004` |

Les phases 0 et 1 sont livrées pour la liste d’identités, et la phase 3 est raccordée au code Desktop et au CLI. La coordination des mutations et l’acceptation du parcours GUI restent ouvertes. « Tous les projets visibles » est vérifié; « parité complète » ne l’est pas.

## Acceptation

- Audit vert et mêmes IDs dans `project/`, Studio/D1 et SQLite Desktop, archives incluses; compte des dossiers Desktop cohérent.
- Création depuis `/tools` puis retour natif, puis création depuis Desktop puis retour `/tools`; un seul dossier, un `projectId`, un `draftId`, même titre, même compte.
- Rejeu après interruption conserve l’ID; aucun doublon CapCut/Studio/Dossier.
- Archivage garde le dossier et le total, et met à jour les sous-comptes actif/archivé.
- Services hors ligne ou empreinte changée : mutation bloquée, cache étiqueté, diagnostic copiable, reprise possible.
- Index régénéré puis audité; aucune écriture SQL ad hoc ou association approximative.
