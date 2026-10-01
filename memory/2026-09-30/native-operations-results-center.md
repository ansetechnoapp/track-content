# Centre natif des opérations et résultats — 30 septembre 2026

## Contexte

Poursuite de la migration de `/tools` vers Track Content Desktop, selon le brief de parité native, le 30 septembre 2026. L’écran concerné est l’historique egui des plans et exécutions.

## Symptôme observé

- La GUI permettait de rouvrir les plans SQLite, tandis que les exécutions du registre Scripts et leurs journaux n’apparaissaient que dans le module Scripts.
- La requête des plans natifs plafonnait l’historique à 50 entrées.
- Les tables `operations` et `artifacts` existaient déjà dans SQLite, mais n’étaient pas utilisées comme registre unifié.

## Cause confirmée

- `history_screen` affichait uniquement `Database::recent_runs()`; la requête SQL avait `LIMIT 50`.
- Le pont Scripts possède un historique persistant séparé et `runs` transmet `limit: 0`, ce qui demande toutes les exécutions du projet au runner.
- Les exécutions Scripts n’exposent pas systématiquement une liste de sorties/artefacts; leur payload persistant garantit plutôt identifiant, statut, étapes, erreurs et journaux.

## Résolution

- Renommé l’entrée de navigation « Opérations et résultats » et rassemblé dans cette page les plans natifs et les exécutions Scripts du `projectId` actif.
- Ajouté la recherche texte, un filtre de statut alimenté par les statuts réellement présents, l’ouverture d’un plan et la consultation des étapes, erreurs et journaux de script; les journaux peuvent être copiés.
- Étendu `RunSummary` avec l’horodatage natif et retiré le plafond SQL de 50 plans.
- Raccordé la lecture projet-par-projet des tables SQLite `operations` et `artifacts`; la GUI copie les sorties JSON, références et prompts, et la CLI fermée expose des réponses JSON versionnées `operations <project-id>` et `artifacts <project-id>`.
- Documenté l’écran et ses limites dans `native/track-content-desktop/README.md` et `docs/tool-parity.md`.

## Prévention

- Garder les historiques dans leurs stockages actuels jusqu’à ce que le registre durable universel ait des contrats d’import/écriture vérifiés; ne pas créer une seconde copie d’autorité dans l’écran.
- N’afficher des médias comme consultables/téléchargeables que lorsqu’un artefact comporte une référence, une empreinte et une action native réellement implémentées.
- Continuer d’indiquer séparément les surfaces encore incomplètes; cet écran ne valide pas la parité des 18 outils.

## Validation

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 10/10 tests réussis après l’écran et la requête sans plafond.
- Après le raccordement des opérations/artefacts, la suite Rust passe à 11/11; le test Node du pont Scripts et du catalogue d’artefacts passe à 7/7.
- `git diff --check` : réussi; seuls les avis habituels de conversion LF/CRLF ont été émis.

## Limites / risques

La recherche de Scripts couvre les exécutions de l’historique du projet actif; la page n’agrège pas tous les projets. Les tables SQLite sont consultables mais les moteurs ne les alimentent pas encore comme registre universel; l’ouverture et le téléchargement des médias, la reprise générique, les adaptateurs des 17 autres modules et l’installateur restent à réaliser. `/tools` reste la surface active.

## Mise à jour — ouverture sécurisée des résultats

La GUI propose désormais « Ouvrir » et « Afficher le dossier » pour les artefacts dont le chemin existe dans `%LOCALAPPDATA%\TrackContent\Desktop`. Le chemin est canonicalisé, les références hors de cette racine sont refusées. Les fichiers JSON, TXT, MD, SRT, VTT et CSV jusqu’à 4 Mio peuvent aussi être copiés depuis l’écran. Cela n’ajoute pas de lecteur média intégré ni de registre universel.

Validation : `cargo test --manifest-path native/track-content-desktop/Cargo.toml --quiet` passe 37/37, avec un test des chemins à l’intérieur/extérieur de la racine Desktop. La parité `/tools`, la reprise universelle, les moteurs manquants et l’installateur restent inachevés.
