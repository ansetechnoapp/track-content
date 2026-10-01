# Module Dossiers natif — 30 septembre 2026

## Contexte

Migration de la surface Dossiers et prompts de /tools dans Track Content Desktop, en suivant les règles de project/AGENTS.md et le format existant du service local.

## Faits observés

- Le composant web exposait quatre documents principaux, une liste de prompts et de scènes, le tri par type ou identifiant, ainsi que la modification de users.md.
- Le service web autorisait la lecture des quatre documents, mais seule la sauvegarde de users.md était permise. Cette sauvegarde comparait une empreinte SHA-256 et renvoyait le contenu distant en cas de conflit.
- Le gestionnaire de dossiers reste responsable de la création, de l’audit et de la génération de l’index; il s’appuie sur les services locaux Studio et CapCut.
- La source project/ actuelle contient sept dossiers-projets. La version Desktop garde désormais sa copie séparée dans LOCALAPPDATA; aucun import des données réelles n’a été confirmé pendant cette session.

## Résolution appliquée

- Remplacement de la lecture directe du dépôt par un stockage distinct sous LOCALAPPDATA/TrackContent/Desktop/project-dossiers. La GUI affiche un aperçu puis demande confirmation avant de lire la source project/ et d’en copier les documents autorisés.
- L’aperçu empreinte les chemins et contenus, refuse une confirmation si la source a changé, conserve les imports dans import_receipts SQLite, ignore les liens symboliques et copie un dossier divergent sous une révision séparée.
- Copie aussi le registre project/ Index.md, ses consignes et memory/index.md quand ils sont présents; les images et autres artefacts binaires ne sont pas encore inclus dans cet import.
- Ajout dans egui de la recherche et du tri, de la consultation des documents, du compteur de cases du plan, de la copie et de l’enregistrement d’une nouvelle copie sans écrasement.
- Ajout de l’édition users.md limitée à 100 Ko, avec empreinte de départ, seconde vérification avant remplacement, sauvegarde temporaire avec retour arrière et présentation du contenu distant en cas de conflit.
- Ajout de commandes agent en lecture seule, dossiers list et dossiers show, avec enveloppes JSON schema_version 1 et schéma JSON documenté. Le CLI lit exclusivement la copie Desktop, jamais la source project/.
- Mise à jour de la matrice et du statut natif : le portage reste partiel puisque la création, l’audit, l’index et la validation installée dépendent encore d’étapes à terminer.

## Prévention

- Garder Info.md, plan.md, Prompts.md et les fichiers Prompts en lecture seule dans l’éditeur natif; seul users.md est modifiable depuis ce parcours.
- Ne jamais écraser un export choisi par l’utilisateur; demander un nouveau chemin lorsque le fichier existe déjà.
- En cas de conflit users.md, conserver les deux textes visibles et ne recharger qu’après une action explicite.
- Continuer d’appeler le project-dossier-manager allowlisté pour créer, auditer ou actualiser l’index; ne pas recréer la paire Studio/CapCut à la main.

## Validation

- Suite Rust Desktop : 15/15 tests réussis, dont quatre tests Dossiers pour les fichiers autorisés, l’import avec source immuable, le refus d’un aperçu périmé, l’idempotence, la révision divergente, les avis et l’export sans écrasement.
- Smoke CLI dossiers list : sortie JSON schema_version 1 et lecture de la bibliothèque Desktop actuellement vide; aucun import réel n’a été appliqué.
- Schéma dossier-response.v1.schema.json analysé comme JSON valide.

## Limites

- L’interface graphique a été compilée et ses fonctions sont couvertes par le code, mais aucun contrôle visuel manuel n’a été effectué dans cette session.
- Les scripts de création, d’audit et d’index ne sont pas encore autonomes dans un installateur; ils passent encore par le registre de scripts existant.
- L’import ne copie que les documents Markdown listés et les prompts/scènes conformes; les médias et autres artefacts requièrent encore le parcours d’import d’artefacts.
- L’export natif demande un chemin complet dans un champ au lieu d’ouvrir un sélecteur de fichiers Windows.
- Ce portage ne livre pas la parité des 18 modules et ne rend pas le logiciel prêt à installer; /tools reste actif.
