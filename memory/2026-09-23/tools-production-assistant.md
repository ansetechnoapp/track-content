# Assistant de production et plan d’exécution dans /tools

## Contexte

Le 23 septembre 2026, le parcours de création du gestionnaire de projets de /tools a été remplacé par un assistant de production. Le contrat projet a évolué vers schemaVersion 5.

## Symptôme observé

- La création demandait seulement une destination CapCut et ne sauvegardait pas l’objectif, les sources prévues ni l’ordre des opérations.
- Le résumé d’origine hybrid était déclenché par le nombre de segments, même quand ils décrivaient tous du contenu réutilisé.
- Le catalogue actuel contient un préflight de diagnostic et un template de préparation verticale, mais aucun script qui réalise les opérations éditoriales de ce parcours.

## Cause confirmée

- Le formulaire de création liait ou créait CapCut dans une seule étape et appelait le script de création du brouillon dès sa soumission.
- mediaOriginSummary traitait segments.length > 1 comme une preuve suffisante d’hybridité.
- Le registre ne déclare aucune capacité d’exécution pour les traitements éditoriaux sélectionnés.

## Résolution

- Création guidée en cinq étapes : objectif, catégories de sources, opérations ordonnées, sortie et plan, destination CapCut. Aucun brouillon n’est créé avant la confirmation finale; le contrôle du titre exact reste appliqué.
- Ajout de productionIntent, séparée du catalogue média. Les projets v1–v4 sont relus en v5 sans intention et sans mutation des médias; les intentions invalides sont neutralisées.
- Ajout d’un plan calculé version 1, des entrées manquantes, du format/canal éditoriaux existants, de la durée cible et du lien de référence éditorial existant.
- Le plan ne présente le préflight que comme diagnostic et le template vertical que comme préparation de plan. Chaque traitement sans capacité enregistrée reste explicitement manuel; le montage final est indiqué dans CapCut.
- Le résumé hybrid signifie maintenant « contenu réutilisé + contenu créé pour ce projet ». Plusieurs sources existantes et une IA trouvée ailleurs restent reused; les segments sont conservés.
- Le plan et le catalogue d’agents sont affichés dans le contexte du projet actif. La persistance passe par les thunks existants; aucune nouvelle donnée non sérialisable n’est ajoutée à Redux.

## Prévention

- Maintenir la liste de capacités du plan alignée sur les identifiants réellement présents dans tools/agent-script-registry.mjs; les tests la vérifient.
- Toute nouvelle opération sans capacité explicite doit rester manuelle, sans bouton de lancement trompeur.
- Conserver la comparaison exacte des titres et n’appeler la mutation de création CapCut qu’après validation de l’intention et confirmation finale.
- Garder l’intention prévue distincte de la classification effective de chaque média.

## Validation

- pnpm typecheck : réussi.
- pnpm lint : réussi.
- pnpm test : build réussi, 401 tests réussis, aucun échec.
- Les tests couvrent les migrations v1–v4, les intentions invalides, les objectifs et opérations, les sources inconnues, les capacités de scripts présentes/absentes, l’ordre des étapes, la classification, la projection D1, l’isolation par projet, l’invalidation RTK Query, le titre exact et l’annulation avant confirmation.

## Limites / risques

- Aucun script du registre ne traite automatiquement les opérations de production; celles-ci et le montage final restent des étapes manuelles.
- La validation n’a pas créé ni modifié de projet CapCut réel. Elle vérifie les contrats et la compilation; l’inventaire CapCut doit être disponible pour lier un projet depuis l’interface.

## Complément — audit senior du 24 septembre 2026

### Symptômes et causes confirmés

- Une réponse CapCut pouvait réussir alors que la sauvegarde distante Studio échouait ensuite; sans clé réutilisée, une nouvelle confirmation risquait de créer un second brouillon. La clé d’idempotence existait dans la mutation, mais son identifiant était généré à chaque clic et perdu après la fermeture du gestionnaire.
- Échap et le clic sur le fond pouvaient démonter le gestionnaire au milieu de la mutation, perdant l’état nécessaire à la reprise. Deux soumissions rapides pouvaient également faire avancer l’assistant de plusieurs étapes via un incrément d’état différé.
- Après la mise en file locale d’un nouveau projet, l’échec de synchronisation était présenté comme une création non terminée et ne sélectionnait pas le projet local déjà créé.
- Le plan signalait format/canal absents dans `missingInputs`, mais l’étape de sortie restait marquée prête. Un objectif personnalisé exigeait aussi une opération facultative, contrairement au contrat.
- La fusion trois-voies existante sait fusionner les champs disjoints, signaler les modifications concurrentes d’un même champ et préserver les objets par identifiant; aucun changement à cet algorithme commun n’était nécessaire.

### Résolution et prévention

- La tentative courante conserve `projectId`, `requestId` CapCut et titre demandé; après envoi, destination et titre sont verrouillés. Le résultat CapCut reçu est conservé en mémoire du dialogue pour terminer la liaison. Les fermetures explicites avertissent lorsqu’un résultat CapCut peut rester non lié; les fermetures involontaires pendant la mutation sont ignorées.
- Une sauvegarde locale réussie suivie d’un échec distant reste une création réussie en file d’attente : l’interface affiche l’état différé et sélectionne le projet, sans redéclencher CapCut.
- L’étape « sortie » passe à `needs-input` si format ou canal manquent. Un objectif personnalisé peut avoir zéro opération; les opérations « Autre » gardent leur validation.
- Tests ajoutés pour les tentatives rejouées, l’échec de synchronisation, la fermeture pendant mutation, la sortie incomplète, l’objectif personnalisé sans opération et les merges hors ligne/conflits d’intention.

### Validation du complément

- `pnpm typecheck` : réussi.
- `pnpm lint` : réussi sans avertissement après correction de dépendance React.
- `pnpm test` : build réussi et 408 tests réussis, aucun échec.
- Après le dernier ajustement de navigation sur sauvegarde différée : suite ciblée assistant/intention à relancer; aucun brouillon CapCut réel n’a été créé.
- Contrôle final des sorties du dialogue : le bouton × contourne aussi maintenant l’avertissement de fermeture et est désactivé pendant la mutation; 26 tests ciblés, ESLint ciblé et typecheck relancés après ce dernier correctif.

### Limites restantes

- La clé de tentative et le résultat CapCut sont conservés dans l’état du gestionnaire, pas comme opération durable distribuée. Après fermeture forcée du navigateur/service pendant une réponse ambiguë, l’inventaire CapCut reste la voie manuelle de récupération; ne pas prétendre à une idempotence au-delà de la durée de vie de cette session.
