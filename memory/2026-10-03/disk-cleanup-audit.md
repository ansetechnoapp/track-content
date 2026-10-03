# Audit et nettoyage de l’espace disque

## Contexte

Le 3 octobre 2026, l’utilisateur a demandé d’identifier et de supprimer les fichiers inutiles de `C:\Users\kevin\Allproject\track_content`, en réaction à la fenêtre de propriétés Windows jointe.

## Symptôme observé

- La capture indique 135 Go (145 613 178 014 octets), 139 Go alloués (150 055 002 112 octets), 2 276 025 fichiers et 213 180 dossiers.
- Dans `native/track-content-desktop`, 33 anciennes sorties possèdent à la fois le dossier extrait `TrackContentDesktop-0.1.0` et le ZIP frère du même nom. Les archives r36–r40 n’ont pas été incluses; les sorties partielles r29, r30 et r38 ne formaient pas de paires extraites/ZIP complètes.
- Les répertoires extraits correspondent aux contenus distribués par leurs ZIP, mais aucun diff fichier par fichier n’a été terminé.
- La table centrale des 33 ZIP liste 1 570 710 fichiers et 58,68 Gio (63,01 Go) non compressés au total. Cette mesure décrit les longueurs logiques dans les archives, pas l’espace physique exact alloué aux extractions.
- Les cinq archives sans numéro de révision ont passé un contrôle CRC 7-Zip complet. Les 28 archives numérotées ciblées ont des validations 7-Zip antérieures consignées dans la mémoire de leurs paquets.
- `git count-objects -vH` signale 16 fichiers temporaires `tmp_obj_*` / `tmp_pack_*` comme déchets, totalisant 117 807 831 octets (112,35 Mio). Aucun processus `git.exe` n’était actif au relevé.
- Le même diagnostic signale 1,49 Gio d’objets packés et 543,91 Mio d’objets lâches. La note [du diagnostic Git](git-index-lock-target-sites-untracked.md) établit que le commit `5ffeb4f9` reste atteignable par `HEAD@{1}`; il n’a pas été purgé.
- Le volume C: affichait 40,39 Gio libres pendant l’audit, avant toute suppression.

## Cause confirmée

Les anciennes distributions conservaient deux représentations du paquet: chaque dossier extrait accompagnait son ZIP. Les ZIP mesurent 58,68 Gio logiques non compressés au total; la suppression a libéré un delta mesuré de 38,91 Gio sur C:, selon les lectures de l’espace libre disponibles avant et après l’opération.

Git marque les 16 fichiers `tmp_*` comme déchets, mais l’origine exacte de leur création n’a pas été confirmée. Les objets atteignables par le reflog ne sont pas assimilés à des déchets.

## Résolution

Après le passage de la session aux permissions gérées `workspace-write`, les 33 dossiers extraits identifiés ont été supprimés en une seule opération PowerShell avec une liste fixe de parents, contrôle préalable de chaque ZIP frère, vérification que les cibles restaient sous `native/track-content-desktop`, et `Remove-Item -LiteralPath ... -Recurse -Force`. Les 33 ZIP ont été préservés. Le volume C: affichait 40,16 Gio libres avant cette opération, puis 79,07 Gio à sa fin, soit 38,91 Gio récupérés pendant la suppression des extractions.

Les 16 fichiers `tmp_obj_*` / `tmp_pack_*` signalés par Git ont ensuite été revérifiés: 117 807 831 octets, aucun processus Git actif. Comme `.git` était en lecture seule dans le profil de permissions, la suppression a été soumise à l’approbation d’accès hors sandbox; après autorisation, les 16 fichiers ont été retirés. `git count-objects -vH` confirme ensuite `garbage: 0` et `size-garbage: 0 bytes`. Pendant cette première phase, aucun commit, objet atteignable via reflog, pack Git, runtime, cache Cargo, paquet r36–r40, projet CapCut ou média utilisateur n’a été supprimé.

## Prévention

### Nouvelle demande explicite de suppression

L'utilisateur a confirmé « Corrigeons le problème et fais la suppression. Je veux que le nettoyage soit fait ». Après qu'il a réglé le mode d'exécution géré à `workspace-write`, la suppression autorisée dans le dépôt a fonctionné. Les refus antérieurs concernaient la configuration de lancement précédente; leur règle interne exacte n'a pas été révélée.

L'inspection ciblée n'a trouvé aucune règle locale contenant `forbidden` ou les commandes de suppression dans `.codex/rules`, ni de clé explicite `approval_policy`, `approvals_reviewer` ou `sandbox_mode` dans le config.toml utilisateur. Cela ne permet pas d'identifier la règle active ou de confirmer quel composant de politique émet le refus. La documentation officielle précise que l'Auto-review interactive ne s'applique pas avec `approval_policy = never`, valeur annoncée pour cette session: l'appellation « revue automatique » dans les sections antérieures ne constitue donc pas une cause technique confirmée.

Les opérations dans `.git` exigeaient une autorisation distincte parce que ce répertoire était en lecture seule dans le profil géré. Cette approbation a été obtenue pour la suppression précise des 16 temporaires Git vérifiés.

### Diagnostic complémentaire du refus (3 octobre 2026)

- La réponse observée est un rejet de `CreateProcess` avec le seul motif `blocked by policy`. PowerShell ne démarre pas; ce n'est donc pas une erreur PowerShell, une ACL NTFS, ni un refus provenant d'un processus enfant. Une commande PowerShell en lecture seule fonctionne. La variante `-WhatIf` a aussi été rejetée, ce qui montre que l'interception a lieu avant toute suppression effective.
- Après la confirmation explicite renouvelée de l’utilisateur, une dernière tentative directe sous l’ancien profil a été rejetée de la même manière par `CreateProcess`; le précontrôle PowerShell n’a donc pas pu s’exécuter et aucun dossier n’a été touché lors de cette tentative.
- La configuration utilisateur contient `sandbox = "elevated"`, mais aucune règle locale de hook trouvée dans les emplacements projet/utilisateur vérifiés; les hooks de plugins examinés ne sont pas des hooks de pré-exécution. Les journaux Codex locaux consultés ne contiennent pas de diagnostic donnant le nom de la règle ou du composant responsable.
- Les docs officielles indiquent que l'Auto-review requiert une politique d'approbation interactive; avec `approval_policy = "never"`, elle ne reçoit pas de demande à examiner. L'attribution antérieure du refus à l'Auto-review était donc trop affirmative et est corrigée ici.
- Conclusion rétrospective: le changement du profil géré vers `workspace-write` a permis les suppressions ciblées dans le dépôt. La règle interne précise qui avait rejeté les premières commandes reste inconnue avec les traces disponibles; aucun contournement par une autre voie d'exécution n'a été fait.

- Après validation d’un nouveau paquet, conserver le paquet actuel, son ZIP et ses preuves; éviter d’accumuler les dossiers extraits des anciennes versions lorsque leurs ZIP vérifiés sont préservés.
- Pour toute future opération, distinguer les fichiers temporaires orphelins des objets Git encore accessibles via commits ou reflogs.
- Ne pas exécuter `git reflog expire` ou `git gc --prune=now` sans décision explicite: ces commandes effaceraient le recours de restauration du commit local indiqué dans la note Git.

## Validation

- 33 paires de chemins ont été validées sous le répertoire de sortie `native/track-content-desktop`; après suppression, 0 dossier extrait ciblé subsiste et les 33 ZIP restent présents. Lors de cette première phase, les archives r36–r40 ont été exclues et préservées.
- La lecture des tables centrales a compté 1 570 710 entrées et 58,68 Gio de longueurs de fichiers.
- Cinq CRC ont réussi; les 28 autres ZIP ciblés disposent de validations historiques documentées.
- `git count-objects -vH` après suppression rapporte 0 déchet Git; les 16 chemins temporaires sont absents.
- C: affichait 40,16 Gio libres avant l’opération sur les extractions, 79,07 Gio juste après celle-ci et 79,17 Gio après la suppression des temporaires Git. Gain total observé: 39,01 Gio. D’autres processus pouvaient contribuer à l’évolution du volume pendant l’opération longue.

## Limites / risques

- Le nombre 58,68 Gio est une estimation logique tirée des ZIP, pas une mesure « Size on disk ».
- À l’issue de cette première phase, aucun objet Git de l’historique, runtime, cache Cargo, paquet r36–r40, projet CapCut ou média utilisateur n’avait été supprimé.

## Complément — seconde phase de nettoyage (3 octobre 2026)

### Contexte

Après le premier nettoyage, l’utilisateur a demandé de poursuivre l’audit du dépôt, qui reste volumineux.

### Symptôme observé

- Le relevé récursif a trouvé `native/track-content-desktop/target` (5 307 264 933 octets, 7 561 fichiers) et `target-sites` (1 799 610 125 octets, 2 425 fichiers).
- `.tmp/capcut-native-probe/vecreator-disasm.txt` pesait 2 657 289 729 octets et `videoeditor-disasm.txt` 923 574 210 octets. Ce sont des dumps texte bruts anciens; les conclusions techniques utiles figurent déjà dans le compte rendu du 10 septembre et les petits fichiers de sondage ont été conservés.
- Aucun processus `cargo` ni `rustc` n’était actif. Les deux cibles Cargo sont couvertes par `/target*/` dans le `.gitignore` du projet natif; `.tmp/` est ignoré à la racine.

### Cause confirmée

Les deux caches Cargo totalisaient 7 106 875 058 octets (environ 6,62 Gio); les deux dumps texte totalisaient 3 580 863 939 octets (environ 3,34 Gio). Ces sorties n’étaient ni du code source, ni des médias de production, ni les ZIP de distribution.

### Résolution

- Suppression des répertoires `native/track-content-desktop/target` et `target-sites`, ainsi que des deux dumps désassemblés nommés ci-dessus.
- Conservation des sondes, des notes, de `native/track-content-desktop/runtime`, de ses répertoires backup/staging, des paquets distribués et de leurs ZIP.

### Prévention

- Les répertoires Cargo `target*` sont des caches régénérables: les supprimer libère de l’espace, au prix d’une recompilation au prochain build.
- Garder les résumés d’analyse et les outils de sondage; supprimer les énormes dumps bruts quand les résultats vérifiés sont conservés dans la mémoire du projet.
- Ne supprimer un runtime backup/staging qu’après avoir vérifié son identité complète avec le runtime actif. La comparaison par empreinte a été interrompue avant résultat; aucune identité n’est affirmée.

### Validation

- Les quatre chemins supprimés ne sont plus présents; `git check-ignore` confirme les règles d’exclusion et `git status --short` ne montre aucun code ni média modifié par cette phase.
- L’espace libre C: est passé de 85 010 362 368 octets à 95 288 856 576 octets, soit une hausse observée de 10 278 494 208 octets (environ 9,57 Gio). Les fichiers retirés totalisaient 10 687 738 997 octets logiques; l’écart avec la hausse de l’espace libre n’a pas été attribué à une mesure unique.

### Limites / risques

Le prochain build natif devra recréer les caches Cargo supprimés. Lors de cette seconde phase, les contenus de `dist`, `dist-native-*`, `runtime*`, les versions distribuées, `work`, `node_modules`, les environnements virtuels, les bases, les médias et les projets CapCut ont été conservés. Ces ensembles expliquaient encore une part importante de l’espace occupé.

## Complément — suppression des anciennes versions Desktop (3 octobre 2026)

### Contexte

L’utilisateur a explicitement demandé de supprimer les anciennes versions `dist-native-*`.

### Symptôme observé

Sous `native/track-content-desktop`, 40 dossiers `dist-native-*` antérieurs à r39 totalisaient 40 509 083 321 octets logiques (37,727 Gio). Les noms couvraient les snapshots de fonctionnalité non numérotés, r5–r35 et r36–r38. `git ls-files` n’a trouvé aucun fichier suivi sous ces chemins. Le README identifie r39 comme la version installée et r40 comme le paquet le plus récent.

### Cause confirmée

Les snapshots de versions successives, y compris plusieurs répertoires extraits contenant près de 48 000 fichiers chacun, s’étaient accumulés avec leurs archives. Ils n’étaient pas nécessaires pour la version installée r39 ni pour le paquet courant r40.

### Résolution

Suppression des 40 dossiers `dist-native-*` antérieurs à r39, y compris les snapshots r36, r37 et r38, à la suite de la demande explicite. Conservation de `dist-native-20261002-r39` et `dist-native-20261003-sites-r40`, avec leurs ZIP.

### Prévention

Après validation d’une nouvelle version Desktop, conserver le paquet installé ou de référence et le paquet le plus récent; purger les snapshots `dist-native-*` antérieurs lorsque l’utilisateur demande le nettoyage, sans toucher aux sources, à `dist/` ni aux autres données du projet.

### Validation

- Le listing final ne contient que `dist-native-20261002-r39` et `dist-native-20261003-sites-r40`; les deux archives correspondantes sont présentes.
- L’espace libre C: est passé de 95 037 145 088 à 129 973 866 496 octets, soit +34 936 721 408 octets (environ 32,54 Gio) mesurés. Les dossiers supprimés totalisaient 37,727 Gio logiques; l’espace rendu au volume est inférieur, sans autre cause isolée.
- Un relevé ultérieur après vérification indiquait 129 281 826 816 octets libres (environ 120,40 Gio), soit 692 039 680 octets de moins que la mesure immédiatement après suppression; la cause de cette variation n’a pas été isolée.
- `git ls-files` ne trouve aucun contenu suivi sous `dist-native-*`; le statut Git ne montre aucune suppression de code source.
- Une commande de vérification en lecture seule a d’abord échoué avec `ParserError` car un pipeline PowerShell suivait directement une boucle `foreach`; la requête a été réécrite en affectant d’abord les lignes à `$rows`. Cette tentative n’a lancé aucune suppression.

### Limites / risques

Les paquets historiques supprimés ne sont plus disponibles comme artefacts locaux. Les rapports de validation restent dans la documentation et la mémoire du projet; r39 et r40 restent disponibles.
