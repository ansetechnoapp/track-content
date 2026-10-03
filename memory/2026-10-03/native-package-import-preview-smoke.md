# Smoke d’aperçu d’import dans le paquet natif — 3 octobre 2026

## Contexte

Le smoke Windows de Track Content Desktop vérifie le binaire installé depuis l’archive extraite, la CLI, les services sur fixtures et l’isolation du profil. L’audit de livraison a demandé une preuve d’import accessible au binaire installé sans toucher aux données réelles.

## Symptôme observé

Le smoke contrôlait les projets et les services, mais n’appelait ni `import-d1-preview` ni `browser-export-preview` avec le binaire extrait du paquet. Les contrats de preview existaient dans la CLI; leur validation source/Rust ne prouvait pas leur fonctionnement installé.

## Cause confirmée

Le harnais n’avait pas créé de sources synthétiques dédiées à ces deux commandes, ni contrôlé que le preview reste non destructif dans un profil Desktop jetable.

## Résolution

- `test-runtime-package.ps1` crée une base D1 SQLite minimale et un export navigateur JSON v1 sous son répertoire temporaire, avec des identifiants/titres/médias synthétiques.
- Il lance `import-d1-preview` et `browser-export-preview` depuis le lanceur installé, avec un nouveau `LOCALAPPDATA` et sans `TRACK_CONTENT_DESKTOP_DATA_DIR`.
- Il vérifie les compteurs, projet, `draftId`, liaisons sûres, empreintes annoncées, enregistrement binaire intégré et absence de projet appliqué dans le profil.
- Il compare les SHA-256 des sources avant/après et restaure les variables d’environnement dans `finally`.
- Aucun `apply` CLI n’est ajouté : l’application et la confirmation restent dans la GUI.
- Le README distingue explicitement ce contrôle d’aperçu de la validation de l’application GUI.

## Prévention

Garder les fixtures dans le profil temporaire du smoke; ne pas lire le profil Edge/Chrome ou la vraie base D1 locale. Une commande de preview doit prouver le résultat et l’absence d’écriture, sans contourner l’approbation humaine.

## Validation

L’analyse syntaxique Windows PowerShell 5.1 et `git diff --check` ciblés passent. Le build et le smoke final du nouveau ZIP ne sont pas encore lancés; ils doivent attendre le gel de l’agent CLI et les handoffs web/QA.

Pendant la correction documentaire de ce lot, une première commande PowerShell de remplacement a échoué au parsing avant toute écriture : une apostrophe ASCII dans une chaîne littérale entre apostrophes fermait le littéral trop tôt. Le remplacement a été relancé avec un littéral double-quoté et un contrôle exigeant exactement une occurrence. Prévention : choisir le quoting PowerShell selon les apostrophes présentes et vérifier le nombre de correspondances avant d’écrire.

## Limites

Ce smoke ne clique pas dans Paramètres/Import GUI, ne confirme ni n’applique l’import, et ne valide pas l’import d’un export réel du profil navigateur. Le parcours GUI installé et le vrai export utilisateur restent des portes séparées.
