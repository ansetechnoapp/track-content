# Contrat CapCut du module Speech — 2 octobre 2026

## Faits observés

- Le composant web `app/components/capcut-speech-studio.tsx` propose deux écritures CapCut : retrait des plages et séparation en trois pistes.
- Le service `tools/speech-removal-server.mjs` applique le mode `remove` avec `remove-ripple`; le mode `separate` ajoute des pistes vidéo classées. Le parcours web protège l’original en créant une copie de travail.
- L’écran Desktop Paroles prend en charge l’inventaire, le préflight, l’analyse et la revue. Il n’expose pas encore les écritures CapCut.

## Cause confirmée

- Le ripple-delete modifie une piste vidéo existante et décale la timeline.
- La règle permanente du projet pour CapCut impose d’ajouter les résultats sur de nouvelles pistes et de préserver les pistes existantes. Le mode `remove` est donc incompatible avec le portage Desktop demandé, même si le brouillon source est copié.

## Décision

- Ne pas exposer l’application du mode `remove` dans Desktop.
- Le mode `separate` est un candidat de portage s’il ajoute des pistes sans modifier les pistes d’origine, utilise une copie de travail et remplace la liaison Desktop uniquement après confirmation explicite, titre exact et contrôles d’unicité.
- Cette exception de parité est documentée dans `native/track-content-desktop/docs/tool-parity.md`; elle ne désactive pas `/tools` et ne signifie pas que Speech ou la migration sont terminés.

## Prévention

- Garder l’écriture `remove-ripple` absente des commandes Desktop.
- Avant de déclarer la séparation portée, valider sur des copies que les pistes initiales restent identiques, que CapCut est fermé, que les sauvegardes et miroirs sont vérifiés et que la liaison projectId/draftId conserve l’unicité et le titre exact.

## Validation

- Inspection des composants web, du service Paroles, du runner natif, du catalogue Desktop et de la règle CapCut du projet.
- Aucune opération CapCut sur un brouillon utilisateur n’a été lancée.
- Le modèle Rust conserve maintenant `visualContext` pour chaque segment importé. La GUI affiche cette classification et peut copier un plan JSON des seules plages marquées « retirer » lorsque leur contexte est connu; la CLI fermée expose le même calcul via `speech separation-plan <request.json>`. Les segments conservés ne bloquent pas le plan.
- `cargo test` : 121 réussis, 0 échec, 1 ignoré. Les tests couvrent la conversion des deux contextes en catégories, le refus d’un segment à classer sans contexte et l’exclusion des segments conservés.
- `git diff --check` passe. `cargo fmt -- --check` n’est pas vert sur la base actuelle : il signale des écarts de formatage préexistants dans de nombreux fichiers Rust non modifiés; aucune réécriture globale n’a été appliquée.

## Limites

- À la date du rapport initial, le plan copiable était en lecture seule et la copie/écriture n’étaient pas portées. La mise à jour ci-dessous les raccorde à la GUI et au runner, et le code est inclus dans r37.
- L’exécution de la séparation sur une fixture CapCut n’est pas validée; aucun des 18 modules n’est déclaré complet.

## Mise à jour — 2 octobre 2026, raccordement du runner sur copie

- Le bouton GUI dédié écrit maintenant une demande de séparation versionnée et hashée dans Desktop. Le runner fermé vérifie le lien, le titre, la révision, la source et les contextes visuels; il précontrôle CapCut, crée une copie au titre exact, applique les pistes sur cette copie, compare les timelines source avant/après, puis demande à SQLite de remplacer la liaison et d’inscrire opération/rapport dans une transaction.
- Les échecs enregistrent l’opération sans affirmer que la copie ou le brouillon source est intact si l’application s’est interrompue au milieu.
- Rust passe 121/0/1; les tests Speech runner passent 7/7; cette action apparaît dans l’application installée r37. Le smoke empaqueté a atteint son contrôle, puis s’est arrêté au chargement Whisper/VAD quand la mémoire libre était inférieure au seuil scheduler. Le parcours de séparation lui-même n’a pas été exécuté sur fixture; aucun brouillon utilisateur n’a été touché.
- Prévention conservée : ne jamais exposer `remove-ripple`; n’échanger la liaison qu’après validation du rapport, du titre exact, du `draftId` distinct et de l’atomicité SQLite. Maintenir `/tools` actif jusqu’à validation de l’ensemble de la matrice.
