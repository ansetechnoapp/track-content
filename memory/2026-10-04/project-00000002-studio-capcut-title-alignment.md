# Alignement du titre Studio/CapCut du projet 00000002 — 4 octobre 2026

## Contexte

L’utilisateur a confirmé le nouveau titre `La discipline bat la motivation` pour le projet `00000002` et a demandé les trois premières actions de production. L’intention sportive est consignée dans `project/00000002/plan.md`.

## Symptôme observé

L’inventaire local CapCut a confirmé que le brouillon `DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84` portait déjà `La discipline bat la motivation` et se trouvait dans un dossier portant ce nom. L’API Studio retournait encore le titre `2` et un lien étiqueté `2` vers le même `draftId`. L’origine et l’auteur du renommage déjà visible dans CapCut ne sont pas établis.

## Cause confirmée

La liaison active exige une égalité exacte entre les titres et le code de sauvegarde bloque un changement de titre Studio tant qu’un brouillon est lié. Un projet actif ne peut pas être enregistré sans exactement un lien CapCut. La correction devait donc préserver le brouillon, son identifiant et sa date de liaison tout en respectant ces contrôles.

## Résolution

- Vérification avant écriture : session web en `local-development` avec D1 prête; inventaire CapCut prêt, 25 brouillons, un seul titre cible; CapCut fermé; aucun autre projet Studio ne porte le titre cible; aucun autre projet ne détient le `draftId`; aucune tentative de workflow dans le projet.
- Via l’API Studio, le projet a été archivé brièvement et détaché, renommé sans lien, puis réactivé avec le même `draftId` et le même `linkedAt`. Le `projectId` est resté `projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952`; révision finale 5; le projet est actif.
- `Info.md` et `plan.md` ont été mis à jour. Aucun média ni aucune piste de la timeline CapCut n’a été écrit.
- La commande `project:dossiers -- index` n’a pas régénéré `project/Index.md` : la garde du gestionnaire bloque le recalcul tant que l’inventaire détecte aussi une divergence de titre dans `00000003`. Cette divergence reste hors périmètre et n’a pas été contournée.
- Une première commande PowerShell de synchronisation a échoué à l’analyse avant toute exécution, car un caractère accentué transmis dans le texte de commande a été mal décodé. La commande a été reprise avec des messages ASCII; l’état préalable a été relu avant l’écriture.

## Prévention

- Pour un renommage lié, contrôler le couple `projectId`/`draftId`, la disponibilité du titre dans Studio et CapCut, la fermeture de CapCut et les opérations en cours; conserver l’horodatage de liaison si le brouillon ne change pas.
- Ne pas écrire directement dans D1 ou dans le brouillon CapCut pour contourner les invariants; utiliser les services locaux et relire les deux côtés après l’opération.
- Ne pas forcer le recalcul d’Index quand le gestionnaire le bloque à cause d’une autre liaison incohérente. Diagnostiquer cette divergence séparément.
- Pour un script PowerShell transmis par outil, préférer ASCII ou enregistrer le script explicitement en UTF-8 afin qu’un caractère de ponctuation ne casse pas l’analyse.

## Validation

- API Studio finale : titre `La discipline bat la motivation`, projet actif, une liaison au `draftId` exact avec le même libellé et le même `linkedAt` qu’avant.
- Inventaire CapCut final : même titre, même `draftId`, durée 99,3 s et mêmes pistes observées (vidéo 41 segments, effet 1 segment, vidéo 41 segments).
- L’audit global de dossiers reste bloqué par `00000003` et par la vue `Index.md` périmée; il ne doit pas être présenté comme entièrement vert.

## Limites

La timeline liée contient encore le montage antérieur de construction de cabane. Le profil sportif est planifié mais aucun média sportif n’est documenté; l’étape créative suivante doit confirmer une ressource sportive déjà présente ou choisir une composition graphique native CapCut. Le champ `Type de contenu` de Studio correspond encore à l’ancienne classification, la nouvelle famille restant à confirmer/enregistrer par un chemin pris en charge.
