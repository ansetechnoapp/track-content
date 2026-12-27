# LOT-FREE5-REPORT — Moteurs IA Image Éphémères 0 € (Cloudinary + ImageKit)

Date : 2026-12-25 · Base : `HEAD ef44dc4a` · Spec : `LOT-FREE5-EPHEMERAL-MEDIA-SPEC.md`
Statut : **VALIDÉ après audit**, avec les 3 correctifs de la section 7. Les sections 2, 3, 5 et 6 décrivent l'état final.

**Non vérifié : aucun appel réel à Cloudinary ou ImageKit.** Les échanges réseau sont testés avec un transport simulé. Les essais de la section 6 restent nécessaires avant de compter sur ces moteurs en production.

---

## 1. Ce qui est livré

- **Détourage Cloud 0 € (Auto)** : Cloudinary → ImageKit → Poof → Flow/Rust. `strategyUsed` donne le moteur réellement utilisé, `fallbackReason` dit pourquoi les précédents ont été écartés. Un échec ne consomme aucun crédit dans nos compteurs.
- **`frame-studio enhance`** (13e commande, CLI ↔ RPC ↔ registre) : `auto_upscale`, `imagekit_upscale`, `imagekit_retouch`, `cloudinary_enhance`, `cloudinary_bg_replace`. `--dry-run` donne le moteur prévu, le coût et le solde restant, sans réseau.
- **Suppression distante** : une garde supprime le fichier `tc_tmp_<uuid>` en cas de succès comme d'erreur (2 essais). `cleanedRemote` donne le résultat réel ; l'interface avertit si la suppression n'est pas confirmée.
- **Quotas** : Cloudinary sur 30 jours glissants (arrêt à 22 000 sur 25 000), ImageKit par mois UTC (arrêt à 620 sur 650). `e-removedotbg` est refusé avec `BILLING_REQUIRED_BLOCKED`.
- **Connexions & Clés API** : 14 services, saisie Cloudinary (3 champs) et ImageKit (2 champs), guides `?`, secrets dans Windows Keyring.
- **Frame & Design** : deux boutons, soldes des deux services et lien qui ouvre la bonne carte dans Paramètres.

---

## 2. Tailles exactes (octets)

| Fichier | Taille | Plafond |
| :--- | ---: | ---: |
| `frame_studio/ephemeral_media.rs` *(nouveau)* | 22 372 | < 24 000 |
| `frame_studio/ephemeral_media_tests.rs` *(nouveau)* | 19 946 | < 20 000 |
| `frame_studio/cloud_http.rs` *(nouveau, hors spec)* | 7 679 | < 204 800 |
| `frame_studio/ephemeral_enhance.rs` *(nouveau, hors spec)* | 8 475 | < 204 800 |
| `frame_studio/ephemeral_test_support.rs` *(nouveau, hors spec)* | 5 428 | < 204 800 |
| `frame_studio/creative_quota.rs` | 9 930 | < 14 000 |
| `frame_studio/creative_cloud.rs` | 22 710 | < 24 000 |
| `frame_studio/decompose.rs` | 31 581 | < 34 000 |
| `frame_studio/mod.rs` | 8 645 | < 204 800 |
| `frame_studio/creative_cloud_tests.rs` | 16 265 | < 204 800 |
| `frame_studio/tests.rs` | 9 782 | < 204 800 |
| `frame_studio/ops.rs` *(correctif 1)* | 22 018 | < 204 800 |
| `connections_hub/guides.rs` | 21 331 | < 204 800 |
| `connections_hub/mod.rs` | 17 668 | < 204 800 |
| `connections_hub/tests.rs` | 17 916 | < 204 800 |
| `agent_cli/schemas.rs` | 49 439 | < 204 800 |
| `agent_cli/editing_studio/frame_studio.rs` | 7 087 | < 204 800 |
| `ui_bridge/studio_frame_studio.rs` | 10 349 | < 204 800 |
| `ui_bridge/parity_contract_tests.rs` | 35 956 | < 204 800 |
| `agent_registry/catalog_cli_frame_studio.rs` | 10 664 | < 204 800 |
| `agent_registry/catalog_cli_workspace.rs` | 15 028 | < 204 800 |
| `schemas/frame-studio-enhance.v1.schema.json` *(nouveau)* | 1 096 | — |
| `schemas/frame-studio-cloud-config.v1.schema.json` | 982 | — |
| `schemas/frame-studio-decompose.v1.schema.json` | 1 536 | — |
| `schemas/connections-hub-request.v1.schema.json` | 1 712 | — |
| `ConnectionKeyFields.svelte` *(nouveau)* | 3 702 | < 46 080 |
| `ConnectionServiceCard.svelte` | 14 079 | < 19 000 |
| `connectionsHub.svelte.ts` | 14 009 | < 46 080 |
| `frameDesignStore.svelte.ts` | 13 547 | < 16 000 |
| `FrameDesignInspectorPanel.svelte` | 13 187 | < 18 000 |
| `styles/frame-design.css` *(correctif 2)* | 5 443 | < 46 080 |

`resources/ui-v2/dist/` est régénéré par `pnpm build` : les anciens fichiers apparaissent supprimés et les nouveaux non suivis. Le commit inclut les deux.

---

## 3. Résultats de la validation

| Porte | Résultat |
| :--- | :--- |
| Fichiers protégés (`git status --short -- …`) | **sortie vide** |
| `pnpm check` | **0 erreur**, 3 avertissements dans des fichiers non modifiés par ce lot |
| `pnpm build` | **code 0**, 131 fichiers dans `dist/assets/` |
| `cargo clippy --bins --tests -- -D warnings` | **0 avertissement** (les 4 crates, via `default-members`) |
| `#[allow(dead_code)]` / `Command::new` ajoutés | **0 / 0** |
| Variables CSS, 3 composants Svelte et `frame-design.css` | **0 manquante** en Sombre et en Clair, **0** hex/rgba |
| `tc-studio frame_studio` | **41 réussis, 0 échec** |
| `tc-studio connections_hub` | **24 réussis, 0 échec** |
| `tc-agent-cli agent_registry` | **36 réussis, 0 échec** |
| `tc-agent-cli schemas` | **15 réussis, 0 échec** |
| `track-content-desktop parity_contract_tests` | **4 réussis, 0 échec** |
| `no_unprotected_commands` | **7 réussis, 0 échec** |

22 tests ajoutés, dont les 14 nommés par la spec et 2 pour les correctifs. Résultats de la passe finale, relancée après les correctifs. Les tests ont été compilés en une fois par `cargo test --no-run`, puis chaque binaire a été lancé avec le filtre demandé, sur une base isolée et avec un proxy invalide pour bloquer le réseau.

### Essais CLI (profil isolé, proxy invalide)

| Commande | Résultat |
| :--- | :--- |
| `connections status` | `totalCount: 14`, `cloudinary` et `imagekit` présents |
| `connections guide --service cloudinary` / `imagekit` | étapes, lien et conseil de sécurité présents |
| `frame-studio probe` | les 4 nouveaux champs présents (22 000 et 620) |
| `enhance --dry-run`, `auto_upscale` | ImageKit, 5 unités, reste 615 |
| `enhance --dry-run`, `cloudinary_bg_replace` | Cloudinary, 230 transformations, reste 21 770 |
| `enhance`, mode `e-removedotbg` | refus `BILLING_REQUIRED_BLOCKED` |
| `enhance` réel sans clé | refus clair, moteur par moteur |
| `decompose auto_cloud_cutout` sans clé | repli `google_flow_cef`, 3 raisons affichées |
| `cloud-config`, endpoint `https://evil.com/x` | refusé |
| `agent search "enhance"` / `agent schema` | commande et schéma trouvés |

### Interface réelle (Edge sans fenêtre, base jetable, Sombre et Clair)

- 14 cartes. **Enregistrer** reste désactivé tant que les 3 champs Cloudinary ou les 2 champs ImageKit ne sont pas remplis. Les champs de B2, Cloudflare et Groq s'affichent et s'activent comme avant.
- Soldes affichés : `22 000 / 22 000 tx sur 30 j` et `620 / 620 unités ce mois`.
- Les deux boutons appellent la bonne action et affichent son message. Le lien ouvre et surligne la carte Cloudinary.
- Aucune erreur console, hors refus attendu de `enhance` sans clé.
- L'enregistrement et l'effacement d'une clé n'ont **pas** été essayés, pour ne pas écrire dans le vrai Keyring.

---

## 4. Écarts par rapport à la spec

1. **3 fichiers Rust en plus** (`cloud_http.rs`, `ephemeral_enhance.rs`, `ephemeral_test_support.rs`) : sans eux, `ephemeral_media.rs`, `creative_cloud.rs` et le fichier de tests dépassaient leurs plafonds.
2. **3 fichiers modifiés hors liste** : `catalog_cli_workspace.rs` (texte « 12 services »), `creative_cloud_tests.rs` et `tests.rs`.
3. **Attente bornée ajoutée pour ImageKit** : pendant le traitement, sa documentation annonce une page HTML en HTTP 200 avec l'en-tête `is-intermediate-response: true`. Sans attente, cette page aurait été prise pour l'image. 7 essais au plus ; la documentation ne décrit pas cette relance comme une méthode officielle.
4. **`enhance` traite l'image du calque qu'il remplace** : le fond nettoyé s'il existe, sinon l'image de base. Le sujet n'apparaît donc pas deux fois. `decompose` repart toujours de l'image d'origine : **détourer d'abord, restaurer ensuite**.
5. **`prompt` refusé** hors `cloudinary_bg_replace`, au lieu d'être ignoré.
6. **Travail fait en séquence, sans sous-agents**, l'environnement de cette session ne les autorisant pas sans demande explicite.

---

## 5. Limites et défauts existants

**Limites de ce lot**
- Pendant le traitement, l'image est accessible à une URL publique difficile à deviner.
- Si la réponse d'envoi d'ImageKit se perd, son `fileId` reste inconnu et le fichier ne peut pas être supprimé automatiquement.
- La suppression porte sur le fichier du compte. La purge du cache CDN d'ImageKit n'est pas vérifiée.
- Nos compteurs ne voient que les appels de Track Content, pas les autres usages du même compte.

- **Poids des images** : une archive JPEG devient un PNG, plus lourd. Mesuré sur 3 photos JPEG de 3840 × 2400 (1,0 à 1,6 Mo) : 4,3 à 6,6 Mio, donc acceptées. Une image nettement plus grande ou très granuleuse peut dépasser la limite d'envoi (10 Mio pour Cloudinary, 20 Mio pour ImageKit) ; elle est alors refusée avec un message clair, sans envoi.
- **Orientation EXIF** : elle n'est pas appliquée à l'ouverture. Une photo de téléphone prise en portrait peut apparaître couchée.

---

## 6. Vérifications restantes avec de vraies clés

1. Enregistrer puis effacer les clés Cloudinary et ImageKit dans Paramètres ; vérifier le masquage `4…4`.
2. **ImageKit** : lancer un upscale. Les adresses d'envoi et de suppression n'ont pas pu être confirmées dans la documentation (pages non lisibles automatiquement).
3. **Cloudinary** : lancer un détourage. Confirmer que l'envoi et `destroy` signés sont acceptés et que le plan gratuit inclut la suppression de fond. L'horloge de Windows doit être juste : une signature n'est valable qu'une heure.
4. Après chaque essai : vérifier `cleanedRemote: true` et l'absence de fichier `tc_tmp_*` dans la médiathèque des deux comptes.
5. Comparer le coût réel de chaque console avec nos compteurs (75 / 100 / 230 et 5 / 5 / 10). La documentation Cloudinary indique que les 75 s'ajoutent au décompte normal des transformations.
6. Juger la qualité visuelle sur une vraie archive et un vrai portrait.

---

## 7. Note de clôture (2026-12-25)

Audit favorable : les 3 fichiers Rust extraits, l'attente bornée ImageKit et l'ordre détourage → restauration sont approuvés. Trois correctifs ont été appliqués avant le commit.

1. **Archives JPEG / WebP** (`ops.rs`) : l'image est décodée selon son contenu réel, puis écrite en vrai PNG avec ses dimensions exactes. Un fichier illisible est refusé, au lieu de créer un document 1920 × 1080. Test : JPEG 320 × 180 et WebP nommé `.png`, puis `decompose` en `native_rust` réussi.
2. **Thème clair de Frame & Design** (`frame-design.css`) : les 6 variables inexistantes sont remplacées par les jetons de `tokens.css`, et le texte de `.fd-btn.primary` utilise `--accent-fg`. Contraste mesuré dans l'interface : 4,89 en Clair, 7,33 en Sombre. 0 variable manquante.
3. **Signature Cloudinary** (`cloud_http.rs`, `ephemeral_media.rs`) : `image/upload` et `image/destroy` portent `api_key`, `timestamp` et une signature SHA-1 calculée avec `b2_backup::sha1_hex`, sans dépendance ajoutée. **Basic Auth est retiré pour Cloudinary** : l'API Secret n'est plus transmis. ImageKit garde Basic Auth. Test : exemple de signature de la documentation Cloudinary, plus les formulaires exacts d'envoi et de suppression.

Fichiers protégés : aucun modifié. Restent les essais avec de vraies clés de la section 6.
