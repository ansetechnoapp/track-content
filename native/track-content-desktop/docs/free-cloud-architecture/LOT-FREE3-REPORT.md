# LOT-FREE3-REPORT — Index Edge D1 et connecteurs créatifs 0 €

**Date :** 2026-12-25
**Spec :** [LOT-FREE3-SPEC.md](LOT-FREE3-SPEC.md)
**Socle :** `main @ 6e4814fe`.
**Statut :** **VALIDÉ** après audit. Portes de l'étape 4.2 vertes.

## 1. Ce qui n'est pas encore prouvé

Aucune vraie clé n'a été utilisée et aucun appel n'a abouti chez un fournisseur. Restent à tester en ligne :

- **Worker :** déploiement sur Cloudflare, publication et synchronisation réelles. Le Worker a été exécuté dans Node contre un vrai SQLite, pas dans l'environnement Cloudflare.
- **Flux :** génération réelle d'une image et coût en Neurons affiché par Cloudflare.
- **Poof :** détourage réel et qualité du fond reconstruit derrière le sujet.
- **Windows Keyring :** écriture et effacement des clés Poof et Edge. Seuls la validation, le masquage et la lecture ont été exercés.

## 2. À savoir avant usage

1. **Images de l'atelier Frame & Design :** elles ne s'affichaient pas, un défaut antérieur au lot. Corrigé à la clôture (§ 7).
2. **Les quotas sont des compteurs locaux.** Ils ne voient ni les autres ordinateurs ni les autres logiciels qui utilisent les mêmes comptes.
3. **Le verrou 0 € ne connaît pas votre abonnement.** Un compte Poof payant avec recharge automatique, ou un compte Workers payant, peut être facturé. Utilisez des comptes gratuits sans carte.
4. **Le détourage envoie l'image à Poof**, et la description du fond part chez Cloudflare.
5. **Droits commerciaux :** aucune restriction explicite trouvée dans les conditions de Poof, mais ce n'est pas une garantie. L'interface rappelle de vérifier.
6. **Workers gratuit limite le calcul à 10 ms par requête.** Un très gros manifeste peut échouer à la publication ; l'ancien reste alors en place.
7. **La lecture du manifeste est publique** tant que le secret facultatif `EDGE_READ_TOKEN` n'est pas défini.

## 3. Écarts avec la spec

| Spec | Réalisé | Raison |
| :--- | :--- | :--- |
| Largeur et hauteur envoyées à Flux | Seuls `prompt` et `steps` sont envoyés ; l'image est recadrée localement | Le schéma officiel refuse tout autre champ. |
| Coût selon la taille demandée | Coût calculé sur 1024×1024 : 57,6 Neurons à 4 étapes, quelle que soit la taille | Flux rend toujours cette taille ; demander moins ne coûte pas moins. |
| Image à la taille demandée | Recadrée au format du document quand `docId` est fourni | Un carré serait déformé ou coupé dans une scène 16:9. |
| Tout dans `creative_cloud.rs` | Verrou de modèle et quotas dans `creative_quota.rs` | Plafond de 22 000 o par module. |
| Noms de fichiers fixes pour le détourage | Noms versionnés (`subject_cutout_v2.png`) | Un plan déjà matérialisé garde ses images. S'applique aussi au découpage pur Rust. |
| Jeton Edge envoyé à l'URL demandée | Envoyé seulement si l'adresse est celle enregistrée | `workers.dev` héberge les Workers de tout le monde. |
| Un jeton Edge | Second secret facultatif, `EDGE_READ_TOKEN` | Permet de rendre la lecture privée. |
| 12 tests créatifs imposés | Les 12, plus 2 : ajout du calque Flux et installation du détourage | Couvre les deux chemins de réussite. |
| `asset_vault/tests.rs` | Un test Backblaze déplacé dans `b2_backup.rs` | Plafond de 28 000 o. |

**Choix d'interprétation**

- **Calque d'origine :** masqué après un détourage Poof réussi, car opaque il cacherait le fond reconstruit. Les autres stratégies le laissent visible, comme avant.
- **Crédit Poof :** compté seulement si une image PNG est reçue. Arrêt préventif à 95 sur 100.
- **ETag :** lié à son adresse, et oublié dès que le manifeste local vient d'ailleurs.
- **`--dry-run` de `prune`, `backup` et `push-manifest` :** désormais déclaré dans le registre.

**Corrections hors spec, dans les fichiers du lot**

- **Clé Gemini :** elle figurait dans l'URL de Gemini Vision, donc possiblement dans les messages d'erreur. Elle passe maintenant par un en-tête.
- **Messages de l'atelier :** les erreurs s'affichaient tout en bas du panneau, hors de l'écran. Elles sont épinglées en haut, et un message indique qu'un découpage est en cours.

## 4. Vérifications

Résultats obtenus sur le code final. Tests lancés avec des bases isolées et un proxy mort.

| Porte | Résultat |
| :--- | :--- |
| Fichiers protégés (section 0) | 25 empreintes SHA-256 sur 25 identiques à celles relevées avant le lot |
| `node --check worker.js` | Code 0 |
| Worker contre SQLite (script hors dépôt) | Réussi : 401, 400, 404, 405, 503, publication, `304`, ETag stable, lecture privée |
| `pnpm check` | 0 erreur, 3 avertissements dans 3 fichiers |
| `pnpm build` | Réussi, `dist/` régénéré |
| `cargo clippy --bins --tests -- -D warnings` | Code 0, après correction d'un import inutile et de 3 erreurs de compilation dans les tests |
| `tc-studio` : `asset_vault` | 18 réussis |
| `tc-studio` : `frame_studio` | 21 réussis |
| `tc-studio` : `cloud_stt` | 16 réussis |
| `tc-studio` : `catalog` | 44 réussis |
| `tc-studio` : appelants du Coffre | 24 réussis |
| `tc-agent-cli` : `vault` | 2 réussis |
| `tc-agent-cli` : `agent_registry` | 36 réussis |
| `tc-agent-cli` : `schemas` | 15 réussis |
| Binaire : `parity_contract_tests` | 4 réussis |
| `--test no_unprotected_commands` | 7 réussis |
| `#[allow(dead_code)]`, `Command::new`, couleurs codées en dur | 0 ajout |

Les tests ont été compilés une fois, puis lancés en parallèle avec les filtres de l'étape 4.2.

**Smoke tests CLI**

| Commande | Résultat |
| :--- | :--- |
| `frame-studio probe` | `poofCutoutReady: false`, `cfFluxReady: false`, `cfNeuronsRemainingForImages: 7000.0`, `cfSttReservedNeurons: 3000.0` |
| `frame-studio cloud-config` | Statuts masqués de Poof, Cloudflare et Gemini |
| `frame-studio generate-bg … --dry-run` | `estimatedNeurons: 57.6`, `sttReservedNeurons: 3000.0`, `remainingForImagesAfter: 6942.4` |
| `vault push-manifest … --dry-run` | Adresse `/v1/manifest`, taille et SHA-256 |
| `agent search` | `generate-bg`, `push-manifest` et `cloud-config` trouvés |
| Modèle payant, hôte `r2.dev` | Refusés avec `BILLING_REQUIRED_BLOCKED` |
| Poof sans clé, puis sans réseau | Repli vers Google Flow et pur Rust, 0 crédit compté |
| Secrets factices | Aucun en clair dans les sorties |

**Interface réelle :** panneaux du Coffre et de Frame & Design ouverts en thèmes sombre et clair, sans débordement ni erreur JavaScript. Échecs réseau de `Pousser`, de Flux et de Poof affichés correctement.

## 5. Fichiers (taille en octets)

**Créés**

| Fichier | Taille |
| :--- | ---: |
| `resources/cloud-edge/catalog-worker/schema.sql` | 399 |
| `resources/cloud-edge/catalog-worker/worker.js` | 6 470 |
| `resources/cloud-edge/catalog-worker/wrangler.toml.example` | 340 |
| `resources/cloud-edge/catalog-worker/README.md` | 2 439 |
| `src/editing_studio/asset_vault/edge_sync.rs` | 6 551 |
| `src/editing_studio/frame_studio/creative_cloud.rs` | 21 392 |
| `src/editing_studio/frame_studio/creative_quota.rs` | 5 537 |
| `src/editing_studio/frame_studio/creative_cloud_tests.rs` | 15 319 |
| `schemas/frame-studio-generate-bg.v1.schema.json` | 817 |
| `schemas/frame-studio-cloud-config.v1.schema.json` | 454 |

**Modifiés**

| Fichier | Taille |
| :--- | ---: |
| `src/editing_studio/asset_vault/mod.rs` | 25 853 |
| `src/editing_studio/asset_vault/tests.rs` | 27 905 |
| `src/editing_studio/asset_vault/downloader.rs` | 15 849 |
| `src/editing_studio/asset_vault/b2_backup.rs` | 15 051 |
| `src/editing_studio/asset_vault/manifest.rs` | 12 820 |
| `src/editing_studio/asset_vault/keyring.rs` | 12 216 |
| `src/editing_studio/frame_studio/decompose.rs` | 30 211 |
| `src/editing_studio/frame_studio/mod.rs` | 8 492 |
| `src/editing_studio/frame_studio/cloud.rs` | 5 176 |
| `src/agent_cli/editing_studio/frame_studio.rs` | 6 385 |
| `src/agent_cli/editing_studio/vault.rs` | 4 116 |
| `src/agent_cli/schemas.rs` | 49 332 |
| `src/agent_registry/catalog_cli_frame_studio.rs` | 9 462 |
| `src/agent_registry/catalog_cli_studio_ext.rs` | 59 155 |
| `src/ui_bridge/studio_frame_studio.rs` | 9 330 |
| `src/ui_bridge/studio_vault.rs` | 3 793 |
| `src/ui_bridge/mod.rs` | 55 961 |
| `src/ui_bridge/parity_contract_tests.rs` | 34 652 |
| `schemas/frame-studio-decompose.v1.schema.json` | 1 465 |
| `schemas/studio-vault-request.v1.schema.json` | 1 118 |
| `resources/ui-v2/src/components/studio/StudioVaultPanel.svelte` | 12 867 |
| `resources/ui-v2/src/components/studio/frame-design/FrameDesignInspectorPanel.svelte` | 11 339 |
| `resources/ui-v2/src/lib/frameDesignStore.svelte.ts` | 11 874 |
| `resources/ui-v2/src/lib/studio/studioVault.svelte.ts` | 4 428 |

`resources/ui-v2/dist/` est régénéré par `pnpm build`.

## 6. Sources officielles (lues le 25 décembre 2026)

- Flux : [schéma](https://developers.cloudflare.com/workers-ai/models/flux-1-schnell/), [tarifs](https://developers.cloudflare.com/workers-ai/platform/pricing/), [erreurs](https://developers.cloudflare.com/workers-ai/platform/errors/)
- D1 et Workers : [tarifs D1](https://developers.cloudflare.com/d1/platform/pricing/), [limites D1](https://developers.cloudflare.com/d1/platform/limits/), [limites Workers](https://developers.cloudflare.com/workers/platform/limits/)
- Poof : [API](https://docs.poof.bg/api-reference/remove-background), [tarifs](https://poof.bg/pricing), [conditions](https://poof.bg/legal/terms)

## 7. Clôture (2026-12-25)

Lot audité et validé. Un correctif a été ajouté à cette occasion dans `src/ui_bridge/mod.rs` : `/api/media` sert désormais les images de l'atelier.

- **Règle :** sous `<données>/projects/`, seul un fichier dont le chemin réel est `<projet>/media/frame_studio/<...>` est autorisé. Le contrôle a lieu après `canonicalize()`, donc `..` et les liens ne permettent pas d'en sortir.
- **Portée :** `work_panel.open_media_file` utilise la même autorisation et peut donc ouvrir ces images.
- **Test :** `only_frame_studio_images_are_served_from_the_projects_folder` couvre l'image autorisée et 11 refus, dont `secret.txt`, `media/autre.png` et deux traversées par `..`.
- **Passe courte :** Clippy code 0, `ui_bridge` 112 réussis, `parity_contract_tests` 4 réussis.
- **Application réelle :** l'image de base s'affiche en 1280×720 (HTTP 200) ; `secret.txt` et `media/autre.png` renvoient 404.

Les essais en ligne avec de vraies clés (§ 1) restent à faire.
