# Choix des outils pour les scripts — 30 septembre 2026

## Faits observés

- L’application web utilise React/Node; `package.json` fixe `pnpm@10.25.0` et le dépôt contient `pnpm-lock.yaml`.
- Le catalogue et le gestionnaire de tâches agent sont `tools/agent-script-registry.mjs` et `tools/agent-script-manager.mjs`. Les commandes déclarées peuvent lancer des outils Node, Python ou PowerShell.
- Le dépôt contient 10 scripts Python métier dans `tools/` et 2 tests Python dans `tests/`, plusieurs environnements dédiés (`.venv-ina-speech`, `.venv-kokoro`, `.venv-otio`, `.venv-tts`, `.venv-video-tools`) et aucun manifeste Python `pyproject.toml` / `uv.lock`.
- `uv 0.9.11` est disponible sur la machine, mais n’est pas déclaré comme outil du dépôt.
- `AGENTS.md` définit séparément la cible du futur logiciel de bureau : ordonnanceur Rust avec eframe/egui et catalogue de recettes natif.

## Cause de la clarification

La discussion mélangeait le gestionnaire de dépendances de l’application (`pnpm`) et le système qui décrit, prévisualise et pilote les workflows agent. Ce sont deux responsabilités différentes; les runtimes spécialisés des programmes constituent une troisième couche.

## Résolution

- `AGENTS.md` précise que `pnpm@10.25.0` est le gestionnaire canonique de l’application web et que le registre/gestionnaire agent pilote ses tâches.
- `scripts/README.md` documente les couches séparées : commandes de l’application, orchestration agent et runtimes spécialisés.
- Le futur ordonnanceur Rust reste un périmètre séparé; ses commandes ne seront pas ajoutées artificiellement à `package.json`.
- Aucun environnement Python n’a été migré vers `uv`: le dépôt n’a pas encore de manifests/verrous Python unifiés et la règle de gestion actuelle n’autorise pas ce changement sans mise à jour coordonnée des règles, dépendances et scripts d’installation.

## Prévention

- Ne pas remplacer le gestionnaire agent par un outil de langage simplement parce qu’une implémentation est écrite dans ce langage.
- Si `uv` est adopté plus tard, migrer et verrouiller ensemble chaque environnement Python spécialisé; ne pas remplacer les environnements existants par un environnement unique sans vérifier leurs contraintes et leurs consommateurs.
- Pour le produit natif, suivre l’ordonnanceur Rust et le catalogue définis au §11 d’`AGENTS.md`.

## Validation

- Vérifiés : `packageManager`, `pnpm-lock.yaml`, les scripts Python, les environnements existants, la version de `uv` et le lien vers la proposition native.
- `git diff --check` sur les fichiers modifiés ne signale pas d’erreur d’espacement; Git signale uniquement sa conversion de fins de ligne sur `AGENTS.md`.
- Aucun paquet, environnement virtuel, média ni projet CapCut n’a été modifié; aucun test logiciel n’a été lancé.
