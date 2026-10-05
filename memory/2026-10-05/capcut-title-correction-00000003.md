# Correction du titre CapCut de 00000003 — 5 octobre 2026

**Résolution ultérieure :** les services sont redevenus disponibles; un outil contrôlé de correction explicite a été ajouté, enregistré et exécuté. Le titre CapCut est désormais `Maison dans la forêt`, les deux JSON de métadonnées sont sauvegardés et l’audit commun réussit. Voir [le compte rendu de résolution](desktop-project-coordinator-resolution.md). Les limites ci-dessous décrivent la première tentative.

## Contexte

L’utilisateur a demandé de corriger le titre divergent du projet `00000003` et de confirmer si l’écran Desktop afficherait tous les projets à l’ouverture.

## Symptôme observé

Le titre canonique indiqué dans `project/00000003/Info.md`, `project/Index.md` et dans l’observation Studio antérieure est `Maison dans la forêt`. La dernière observation CapCut documentée donne `Maison-dans-la-foret-1790276683027-1aabcea7` dans `draft_meta_info.json` et le service, tandis que `draft_content.json.name` est déjà `Maison dans la forêt`. L’interface CapCut n’a pas été observée pour établir quel champ elle affiche.

L’audit du 5 octobre a compté 7 dossiers canoniques et 7 lignes du cache `project_registry` Desktop (6 actives, 1 archivée). Studio/D1 et le service CapCut local répondaient tous deux par `fetch failed`; le rapport reste divergent et non vérifié.

## Cause confirmée

Les valeurs divergentes dans les métadonnées CapCut ont déjà été observées, mais leur sens dans l’interface n’est pas établi. Les scripts et commandes trouvés exposent la lecture/l’audit du titre, pas un renommage allowlisté. La mutation est bloquée tant que Studio/D1 et CapCut sont indisponibles; écrire directement dans les JSON du brouillon contournerait le contrat du projet.

## Résolution

- Le titre canonique cible reste explicitement `Maison dans la forêt`; aucun titre Studio, CapCut ou `Info.md` n’a été modifié pendant cette tentative.
- Après la fermeture de l’instance qui verrouillait le fichier, le binaire `target/debug/track-content-desktop.exe` a été reconstruit avec succès. Le correctif de l’écran relit le cache Desktop et doit donc afficher les 7 identités présentes, même si la synchronisation en direct échoue; leur état reste alors signalé non vérifié.
- La correction des métadonnées CapCut est laissée en attente du retour des services et d’un chemin contrôlé qui vérifie le brouillon exact et relit le résultat.

## Prévention

Ne pas faire passer `draft_content.json.name` pour preuve que l’interface CapCut affiche le même titre que `draft_meta_info.json`. Quand les services sont disponibles, recontrôler le `draftId`, observer le titre via le service de confiance, puis appliquer une correction contrôlée du champ utilisateur prévu et vérifier les miroirs/empreintes avant de déclarer la liaison réparée.

## Validation

- `cargo build --locked --jobs 2` a réussi sous le scheduler (4 096 Mio estimés, 2 threads, verrou `cargo-native`); l’exécutable Desktop habituel a été remplacé.
- `pnpm run project:registry-audit` a confirmé 7 lignes SQLite (6 actives, 1 archivée), mais a terminé en code 1 : Studio/D1 et CapCut sont hors ligne, et la divergence de titre est conservée.
- Aucun renommage ni essai visuel de l’interface CapCut/Desktop n’a été exécuté.

## Limites

À l’ouverture du binaire reconstruit, les 6 projets actifs et le projet archivé devraient être visibles depuis le cache SQLite. Le statut de synchronisation live restera non vérifié et le titre `00000003` restera bloqué jusqu’au retour des services et à une correction via un chemin contrôlé.
