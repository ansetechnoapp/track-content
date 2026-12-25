# LOT-FREE2-REPORT — Coffre d'Actifs Cloud 0 €

**Date :** 2026-12-25
**Spec :** [LOT-FREE2-SPEC.md](LOT-FREE2-SPEC.md)
**Socle :** `main @ a8faf76a` (ce commit ne contient que la spec et le plan ; le code est livré avec ce rapport).
**Statut :** code complet et portes de l'étape 6.2 vertes.

## 1. Ce qui n'est pas encore prouvé

- **Accès privés avec de vraies clés.** Aucun téléchargement depuis un bucket Hugging Face privé ou un dépôt GitHub privé.
- **Envoi réel vers Backblaze B2.** Les requêtes et les réponses suivent la documentation officielle lue le 25 décembre 2026, mais aucune sauvegarde n'a été envoyée ni restaurée depuis B2.
- **Écriture et effacement dans Windows Keyring.** Seuls la validation, le masquage et la lecture ont été exercés.
- **Synchronisation d'un manifeste distant.** Seul un manifeste local a été synchronisé ; le téléchargement d'actifs publics, lui, a été vérifié (§ 4).

## 2. À savoir avant usage

1. **La sauvegarde SQLite n'est pas chiffrée.** Elle contient toute la base locale. Il faut un bucket B2 **privé**. L'interface le rappelle.
2. **Les sauvegardes s'accumulent.** Chaque envoi crée un nouveau fichier, sans suppression automatique. À 10 Go, B2 répond `cap_exceeded` et l'interface affiche « Plafond gratuit ».
3. **Le verrou 0 € porte sur les hôtes, pas sur le compte.** Si un moyen de paiement est enregistré chez B2 ou Hugging Face, le logiciel ne peut pas le détecter.
4. **Un bucket Hugging Face n'est pas versionné.** Remplacer un fichier sans mettre à jour son SHA-256 dans le manifeste le rend non téléchargeable : l'empreinte est refusée. C'est voulu.

## 3. Écarts avec la spec

| Spec | Réalisé | Raison |
| :--- | :--- | :--- |
| Envoi B2 limité à `*.backblazeb2.com` | `*.backblaze.com` accepté aussi, **uniquement** pour l'adresse d'envoi donnée par B2 | B2 renvoie des hôtes `pod-000-….backblaze.com`. La liste de la spec aurait bloqué toute sauvegarde réelle. |
| Panneau toujours déplié (jauge et boutons) | Replié en une ligne avec jauge ; un clic ouvre les boutons et les réglages | Observé à l'écran : déplié, il ne laissait qu'environ 40 px à la grille du catalogue. Elle en a maintenant 126. |
| `materialize_asset_by_slug` et `vault_materialize_asset` | Une seule fonction, `vault_materialize_asset` | Les deux noms désignaient la même opération. |
| 14 tests dans `asset_vault/tests.rs` | 13 dans `tests.rs`, le test SHA-1 dans `b2_backup.rs`, plus un test d'épinglage dans `cache.rs` | Plafond de 24 000 o par module. Les 14 noms imposés existent tous. |
| Domaine du registre non précisé | `Media` | Il n'existe pas de domaine « Bibliothèque ». |
| `cargo test --bin …` | Tests lancés sur chaque crate concerné | Même constat que FREE-1 : les modules vivent dans les crates internes. |

**Choix d'interprétation**

- **Images et vidéos :** ajoutées à la médiathèque du montage, sans clip. Les sons sont posés à la tête de lecture. Les LUT, JSON et `.mov` sont téléchargés, et leur chemin local est renvoyé (`insertedInComposition: false`).
- **`vault sync --manifest-url` :** ne sert qu'une fois. L'adresse s'enregistre avec `vault config --manifest-url`.
- **Épinglage :** tout actif cité par une composition ou un sous-projet, archivé ou non, est protégé. Si cette lecture échoue, la purge ne supprime rien.
- **Purge automatique** après chaque téléchargement, au-delà de la limite.
- **Durcissements ajoutés :** port explicite refusé, `r2.dev`, Wasabi et DigitalOcean Spaces bloqués, reprise refusée si `Content-Range` ne correspond pas, un seul téléchargement à la fois par actif, couleurs du manifeste filtrées avant affichage.

## 4. Vérifications

Résultats obtenus sur le code final. Tests lancés avec une base isolée et un proxy mort.

| Porte | Résultat |
| :--- | :--- |
| `pnpm check` | 0 erreur, 3 avertissements dans des fichiers hors lot |
| `pnpm build` | Réussi, `dist/` régénéré |
| `cargo clippy --bins --tests -- -D warnings` | Code 0. Le premier passage avait relevé 2 remarques, corrigées. |
| `tc-studio` : `asset_vault` | 15 réussis |
| `tc-studio` : `catalog` | 44 réussis |
| `tc-studio` : `cloud_stt` | 16 réussis |
| `tc-studio` : appelants (`retention_audit`, `subject_fx`, `text_art_presets`, `intelli_search`, `subprojects`) | 24 réussis |
| `tc-agent-cli` : `vault` | 2 réussis |
| `tc-agent-cli` : `agent_registry` | 36 réussis |
| `tc-agent-cli` : `schemas` | 15 réussis |
| Binaire : `parity_contract_tests` | 4 réussis |
| `--test no_unprotected_commands` | 7 réussis |
| 5 smoke tests CLI hors-ligne | Réussis ; 6 routes `vault` trouvées |

La suite complète des crates n'a pas été lancée, seulement les groupes ci-dessus.

**Parcours complet hors-ligne** (exécutable debug, profil isolé, proxy mort, jeton factice) : manifeste local → catalogue → pose d'un son sur un montage → épinglage → détection du fichier supprimé. Sept refus attendus obtenus, dont R2 et S3 avec `BILLING_REQUIRED_BLOCKED`. Le jeton factice n'apparaît dans aucune sortie.

**Téléchargements publics réels et anonymes**, hors `cargo test`, avec l'exécutable :

| Source | Résultat |
| :--- | :--- |
| Dataset Hugging Face (530 871 o) | Téléchargé à partir d'un `.part` de 300 000 o, SHA-256 conforme |
| Bucket Hugging Face (499 o) | Téléchargé, SHA-256 conforme |
| GitHub Release (114 o) | Téléchargé, SHA-256 conforme |
| Même actif demandé deux fois | Second appel servi par le cache |
| Empreinte volontairement fausse | Refusé, fichier supprimé |

**Interface observée dans l'application** (thèmes Sombre et Clair, profil isolé) : badges « Cloud 0 € », jauge, `Purger`, clés masquées, champs en mot de passe, aucune erreur JavaScript, aucun débordement horizontal. `Backup B2` sans clé contrôle la copie locale et annonce qu'elle n'est pas envoyée. `Sync` n'a pas été cliqué, faute d'adresse de manifeste enregistrée.

## 5. Garde-fous

- **Fichiers protégés :** `sha256sum -c` identique sur les 17 fichiers relevés avant le lot.
- **`#[allow(dead_code)]` et `Command::new` :** aucun ajout.
- **Couleurs codées en dur :** aucune dans les nouveaux styles Svelte.
- **Dépendances :** aucune ajoutée.

| Fichier | Octets | Plafond |
| :--- | ---: | ---: |
| `src/editing_studio/asset_vault/mod.rs` | 19 761 | 24 000 |
| `src/editing_studio/asset_vault/keyring.rs` | 10 971 | 24 000 |
| `src/editing_studio/asset_vault/manifest.rs` | 12 819 | 24 000 |
| `src/editing_studio/asset_vault/cache.rs` | 13 392 | 24 000 |
| `src/editing_studio/asset_vault/downloader.rs` | 15 972 | 24 000 |
| `src/editing_studio/asset_vault/b2_backup.rs` | 13 529 | 24 000 |
| `src/editing_studio/asset_vault/tests.rs` | 23 714 | 24 000 |
| `src/editing_studio/catalog.rs` | 26 054 | 32 000 |
| `src/editing_studio/catalog_sources.rs` | 25 259 | 28 000 |
| `src/agent_cli/editing_studio/vault.rs` | 3 787 | 204 800 |
| `src/ui_bridge/studio_vault.rs` | 3 456 | 204 800 |
| `resources/ui-v2/src/lib/studio/studioVault.svelte.ts` | 3 924 | 12 000 |
| `resources/ui-v2/src/components/studio/StudioVaultPanel.svelte` | 11 223 | 20 000 |
| `resources/ui-v2/src/components/studio/StudioCatalogBrowser.svelte` | 15 002 | 32 000 |

## 6. Premier essai réel conseillé

1. Créer un bucket Hugging Face privé et un jeton en lecture seule, puis y déposer un son et `catalog-index.v1.json`.
2. Enregistrer le jeton et l'adresse du manifeste dans **Son → Coffre Cloud 0 € → Clés & Paramètres**, puis cliquer sur `Sync` et poser le son.
3. Créer un bucket B2 **privé**, enregistrer les trois valeurs, cliquer sur `Backup B2`, puis télécharger le fichier depuis B2 et vérifier qu'il s'ouvre.

## 7. Sources officielles

- [Hugging Face — Storage Buckets](https://huggingface.co/docs/hub/storage-buckets) · [limites de stockage](https://huggingface.co/docs/hub/storage-limits)
- [Backblaze — b2_authorize_account](https://www.backblaze.com/apidocs/b2-authorize-account) · [b2_get_upload_url](https://www.backblaze.com/apidocs/b2-get-upload-url) · [b2_upload_file](https://www.backblaze.com/apidocs/b2-upload-file) · [tarifs des transactions](https://www.backblaze.com/cloud-storage/transaction-pricing)
- [GitHub — Release assets](https://docs.github.com/en/rest/releases/assets)
