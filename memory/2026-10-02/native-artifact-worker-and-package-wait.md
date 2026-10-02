# Lectures des résultats en arrière-plan et attente du packager

## Faits et causes confirmées

- Les exports et vérifications SHA-256 des résultats vidéo tournaient sur le fil egui. La consultation d’un texte relisait et recalculait son empreinte à chaque frame du panneau ouvert. Le décodage des images de l’historique était également synchrone.
- Le packager utilisait `Start-Process -Wait` pour Cargo, sans délai ni suivi. Le blocage r14 après la fin de Cargo reste d’origine non confirmée : le nouveau test ne reproduit pas cet incident historique.
- Le verrou de packaging était acquis avant plusieurs précontrôles situés hors du `try/finally` qui le libère.

## Corrections

- Un worker de lecture commun, une opération à la fois, traite les exports, textes, vérifications vidéo et aperçus image. L’interface continue à se rafraîchir, propose une annulation et affiche le résultat ou l’erreur.
- Vérification/copie par blocs de 64 Kio; textes limités à 4 Mio; images limitées à 20 Mio/24 mégapixels. La copie annulée est retirée; un échec du retrait indique le chemin incomplet. Aucune collision ne remplace ni ne supprime un fichier existant.
- Une seule consultation de texte reste en mémoire; son actualisation est explicite, et la copie du texte revérifie toujours le fichier. Une nouvelle action efface le message précédent.
- Un changement de projet annule la lecture en cours et écarte son résultat tardif, même après retour au premier projet. Images/vidéos précédentes et texte consulté sont isolés par projet.
- Cargo et tar sont attendus par leur processus propre, avec délai de 30 minutes et signal de progression toutes les 30 secondes. Sur dépassement, seul l’arbre lancé par cette invocation est arrêté. Les journaux sont conservés dans le dossier de sortie, hors du paquet; les sorties partielles sont conservées pour diagnostic.
- Le verrou est acquis immédiatement avant le `try/finally` de construction, après les précontrôles.

## Validation

- Rust : 109 tests réussis, 0 échec, 1 ignoré, incluant annulation de copie, collision, livraison unique, admission séquentielle, changement de projet et déconnexion du worker.
- `test-package-process.ps1` sous Windows PowerShell : code de sortie 7 préservé, stdout/stderr capturés, sortie du parent détectée alors qu’un descendant détaché vit encore, dépassement de délai et arrêt vérifiés.
- `test-package-build-lock.ps1` : seconde construction du même dossier refusée.
- `Build-DesktopPackage.ps1` termine pour r15; SHA-256 de l’archive `F604E560255D7F0F27351FBAD68198EF96401ABEED9F495732521B488653318B`, 681 213 252 octets. `7z t` réussit : 47 601 fichiers, 4 296 dossiers, 1 904 395 635 octets décompressés.
- `test-runtime-package.ps1` termine avec code 0 depuis le paquet : lancement GUI/base SQLite, 18 modules, 2 pages, 81 scripts, scénarios CapCut synthétiques, désinstallation et préservation des données.
- `TRACK_DESKTOP_TEST_BINARY=<binaire de r15> node --test native/track-content-desktop/tests/artifact-cli.test.mjs` : 1 réussi; projet, empreinte, texte Unicode, export, collisions et source préservée.
- `git diff --check` sur les fichiers de cette correction termine avec code 0.

## Limites / prévention

La consultation image et texte est annulable avant/après la lecture bornée ou le décodage, sans interrompre le décodeur au milieu d’une image. Les copies et vérifications vidéo vérifient l’annulation entre les blocs. L’interface native n’a pas été inspectée visuellement; aucun brouillon CapCut réel n’est modifié par ces contrôles. La parité intégrale des 18 modules reste à terminer. Le staging r14 antérieur reste conservé.
