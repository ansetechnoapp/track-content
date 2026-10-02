# Verrou `index.lock` et 1,7 Gio d’artefacts Cargo dans l’index

## Faits observés (2026-10-03, 00 h 24)

- Erreur remontée par l’interface : `fatal: Unable to create '.../.git/index.lock': File exists.` sur `git commit --allow-empty-message --file -`.
- Aucun verrou résiduel à la diagnostique : `Test-Path .git/index.lock` → `False`. Le message n’était pas un verrou orphelin.
- Deux processus git concurrents, relevés par `Get-CimInstance Win32_Process` :
  - PID 26568 : `git add -A -- native/track-content-desktop/target-sites/...` avec une liste de chemins de ~64 Kio.
  - PID 15128 / 2124 : le `git commit` qui a échoué.
- La tentative suivante a réussi et a produit `5ffeb4f9` : 2 464 fichiers touchés, dont **2 435 en ajout**, dont **2 425 artefacts** sous `native/track-content-desktop/target-sites/` (`.o`, `.rlib`, `dep-graph.bin`, `query-cache.bin`, `.lock`).
- Volume en cause : 2 425 fichiers, **1 716,2 MiB** sur disque. Index complet : 3 926 fichiers, donc **62 % de l’index était du cache de compilation**. `.git` est passé à 2 187,1 MiB.
- Branche `codex/native-app-foundation` : `git branch -r --contains 5ffeb4f9` ne renvoie rien, `github/codex/native-app-foundation...HEAD` = `0 1`. Le commit pollué était donc **local uniquement**, non partagé.

## Cause racine confirmée

`native/track-content-desktop/.gitignore` ne contenait qu’une ligne : `/target/`.

Ce motif est **ancré sur le nom exact `target`**. Il ne correspond pas au dossier frère `target-sites/`, créé comme second répertoire cible Cargo par `--target-dir` / `CARGO_TARGET_DIR` — capacité explicitement prévue par le packager (`Build-DesktopPackage.ps1:254` lit `$env:CARGO_TARGET_DIR` ; `packaging/README.md:11` documente ce partage de cache pour un travail concurrent).

Vérification : `git check-ignore` sur un chemin `target-sites/...` ne renvoyait rien avant la correction.

Conséquence en chaîne : non ignorés et non suivis → `git add -A` les admet. Cargo réécrit des centaines de ces fichiers à chaque rebuild et détient des `.lock` ouverts ; le hachage de 1,7 Gio pendant l`add` allonge la fenêtre pendant laquelle `.git/index.lock` est retenu. Toute commande `commit` (la sienne ou celle du.polling git de l’IDE) qui tombe dans cette fenêtre échoue sur « File exists ». **Le verrou était le symptôme ; l’absence de règle d’ignorance était la maladie.**

## Résolution appliquée

1. `native/track-content-desktop/.gitignore` : `/target/` → `/target*/`, avec commentaire explicatif. Contrôle préalable : sous `native/track-content-desktop`, seuls `target` et `target-sites` portent ce nom; `git ls-files 'native/track-content-desktop/target*/'` hors `target-sites` était vide.
2. `git rm -r --cached -- native/track-content-desktop/target-sites` → 2 425 suppressions d’index, **fichiers conservés sur disque** (recomptés : 2 425 présents).
3. `git add -- native/track-content-desktop/.gitignore`, puis `git commit --amend --no-edit`.
4. Résultat : HEAD = `6956f866`, message et horodatage `2026-10-03 00:24:25 +0100` d’origine conservés, **38 fichiers** au lieu de 2 464, **0 artefact** dans l’arbre du commit. Index global : 1 501 fichiers suivis au lieu de 3 926.
5. `git status --porcelain` après coup : uniquement les deux modifications préexistantes `packaging/Build-DesktopPackage.ps1` et `packaging/test-runtime-package.ps1`, laissées hors de l’amendement.

Aucun `Remove-Item .git/index.lock`, aucun `Stop-Process` : ni l’un ni l’autre n’aurait traité la cause, et le second aurait interrompu un `add` légitime.

## Mesures plutôt que promesses

- `skip-worktree` / `sparse-checkout` **ne servent à rien ici** : ces mécanismes portent sur des entrées présentes dans l’index. Après le désindexage, les artefacts sont ignorés et n’ont plus d’entrée à marquer. La demande a donc été refusée plutôt qu’exécutée pour faire plaisir.
- Substitut testé : `core.untrackedCache=true` pour accélérer les balayages répétés de l’arborescence ignorée. Mesure : `.git/untracked-cache` **non créé** → la cache n’est pas active sur ce Git `2.56.0.windows.1`. Configuration retirée aussitôt (`git config --unset`) pour ne pas laisser une protection annoncée mais inexistante.
- Coût réel du balayage des 1 716 MiB désormais ignorés : `git ls-files --others --exclude-standard` en 0,44 s puis 0,56 s. Une passe de `stat`, pas de hachage : l’objectif poursuivi par `skip-worktree` est déjà atteint par l’ignorance.

## Reste ouvert

- Les 1,7 Gio d’objets vivent encore dans `.git` (2 186,6 MiB mesurés après l’amendement) parce que `5ffeb4f9` reste atteignable par le reflog `HEAD@{1}`. Les recouvrer demande `git reflog expire --expire=now --all` puis `git gc --prune=now`, qui supprime le filet de récupération. Décision laissée à Kevin, aucune de ces commandes n’a été lancée.
- Le dépôt n’ayant pas été poussé, la pollution n’est pas encore publique. Pousser `6956f866` tel quel évite `5ffeb4f9` sans réécriture d’histoire partagée.

## Prévention à conserver

1. Un répertoire de compilation alternatif (`--target-dir`, `CARGO_TARGET_DIR`) doit recevoir sa règle d’ignorance **au moment où on le crée**, pas après le premier commit. Écrire `/target*/` et non `/target/` pour que les noms dérivés soient couverts d’office.
2. Avant tout `git add -A` dans un dépôt mêlant sources et caches de build : contrôler le volume attendu (`git status --porcelain | mesure`, `git ls-files | compte`). Un commit qui touche des milliers de fichiers binaires n’est jamais un commit documentaire.
3. Devant « index.lock : File exists », **ne pas supprimer le verrou en premier**. Lister les processus git et leurs lignes de commande (`Get-CimInstance Win32_Process -Filter "Name='git.exe'"`) pour identifier l’opération longue qui détient le verrou, puis corriger ce qui la rend longue.
4. Un verrou qui a disparu au moment du diagnostic n’est pas une erreur fantôme : c’est la signature d’une contention concurrente, à distinguer d’un processus zombie bloqué sur une invite.
