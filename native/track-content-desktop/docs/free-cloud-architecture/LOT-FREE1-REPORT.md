# LOT-FREE1-REPORT — Cascade STT Cloud 0 €

**Date :** 2026-12-24
**Spec :** [LOT-FREE1-SPEC.md](LOT-FREE1-SPEC.md)
**Socle :** `main @ 4639846c`, avec le chantier `native-export-unified` non commité déjà présent dans l'arbre.
**Statut :** code complet et portes de l'étape 6.2 vertes. **Aucun appel réel à Gemini, Groq ou Cloudflare n'a été fait.** Rien n'est commité.

## 1. Ce qui n'est pas encore prouvé

- **Appels réels aux trois fournisseurs.** Les requêtes et les parsers suivent la documentation officielle lue le 24 décembre 2026, mais aucune transcription cloud n'a été obtenue.
- **Rendu visuel du panneau.** `check` et `build` passent ; le panneau n'a pas été observé à l'écran, ni en Clair ni en Sombre.
- **Enregistrement et suppression réels dans Windows Keyring.** Seuls la validation, le masquage et la lecture ont été exercés.

## 2. À savoir avant usage

1. **Le mode par défaut devient `Auto` + `Standard`, comme demandé par la spec.** Dès qu'une clé Gemini existe, `captions generate` envoie la voix à Google, qui peut réutiliser les données de son offre gratuite. `--engine local` garde tout sur la machine. L'interface l'indique sous les sélecteurs.
2. **Le mode « Privé ZDR » demande un réglage chez Groq.** Groq ne conserve pas les données par défaut, mais peut garder des journaux jusqu'à 30 jours pour la fiabilité et la lutte contre les abus. Il faut activer « Zero Data Retention » dans les Data Controls du compte. L'interface l'indique.
3. **Le verrou 0 € porte sur les modèles, pas sur le compte.** Si la facturation est activée sur un compte Google, Groq ou Cloudflare, le logiciel ne peut pas le détecter.

## 3. Écarts avec la spec

| Spec | Réalisé | Raison |
| :--- | :--- | :--- |
| `cargo test --bin track-content-desktop cloud_stt …` | Tests lancés sur `tc-studio`, `tc-agent-cli`, le binaire et `--test no_unprotected_commands` | Ces modules vivent dans les crates internes. La commande littérale exécute **0 test** et sort en code 0 (vérifié). |
| `--jobs 2` | Tous les cœurs | Règle permanente du dépôt. |
| Clé Gemini lue sous `"default"` | Compte actif d'abord, puis `"default"` | Voice Studio enregistre la clé sous le compte actif (`acc_default`). Elle serait restée invisible. |
| `language_code` | `generation_config.transcription_config.language_codes: ["fr-FR"]` | Format de la documentation Gemini. La diarisation s'écrit `mode.diarization_mode: "speaker"`. |
| `audio/mp4` pour l'AAC | `audio/m4a` | Type accepté par Gemini. |
| Découpe `-ss`, `-t`, `-c copy` | `-ss` placé **après** `-i` | Placé avant, il décale la tranche Ogg de 0,36 s (mesuré) ; après, de 0,02 s. |
| `resolve_cascade_order` rend une erreur pour Gemini + ZDR | `validate_engine_privacy` rend l'erreur, l'ordre est vide | La signature imposée retourne un `Vec`. |
| Repli sur le texte seul | Refusé si aucun horodatage ni durée | Les légendes seraient posées à des instants inventés. Le moteur suivant prend le relais. |
| Anciennes fonctions `generate_auto_captions*` | Conservées, avec `engine = Local` | Comportement identique ; un ancien appelant n'envoie rien au cloud. |
| `src/storage.rs` protégé | Fichier inexistant ; `src/storage/` intact | Le module est un dossier. |
| `ALLOWED_UNMAPPED_RPCS` | Aucune exception ajoutée | Cette constante n'existe pas dans le code actuel. |

**Choix d'interprétation :** un `BILLING_REQUIRED_BLOCKED` arrête tout quand le moteur est imposé. En mode `Auto`, il est noté dans `fallbackTrace` et le moteur gratuit suivant est essayé ; aucun paiement n'est possible dans les deux cas.

**Limites de la diarisation :** elle ne fonctionne qu'avec Gemini. Elle sépare les légendes à chaque changement de locuteur, sans afficher de nom. Avec un autre moteur, `fallbackTrace` signale qu'elle est ignorée.

**Limite antérieure conservée :** la transcription porte sur le fichier source entier. Le point d'entrée d'un clip rogné (`source_in_us`) n'est pas pris en compte, comme avant ce lot.

## 4. Portes de validation

| Porte | Résultat |
| :--- | :--- |
| Fichiers protégés (SHA-256 avant/après) | Identiques. `composition_render.rs` et `limits.rs` apparaissent modifiés dans Git, mais l'étaient déjà avant ce lot. |
| `pnpm check` | 0 erreur ; 3 avertissements dans des fichiers non touchés |
| `pnpm build` | Code 0 |
| `cargo clippy --bins --tests -- -D warnings` | Code 0, 0 avertissement |
| `tc-studio` : `cloud_stt`, `auto_captions`, `schemas` | 30 réussis, dont 16 `cloud_stt` et 4 `auto_captions` |
| `tc-studio` : `retention_audit`, `transcript_edit`, `voice_studio` | 61 réussis |
| `tc-agent-cli` : `agent_registry`, `parity`, `schemas`, `audio_captions` | 47 réussis |
| Binaire : `parity_contract_tests` et filtres `studio_x4`, `schemas` | 4 réussis |
| `--test no_unprotected_commands` | 7 réussis |
| `#[allow(dead_code)]`, `Command::new` brut, couleurs codées en dur | 0 dans les fichiers du lot |

La suite complète du dépôt n'a pas été lancée. Les tests ont tourné avec une base Desktop isolée et un proxy inaccessible.

### Smoke tests CLI (profil isolé, réseau bloqué)

- `captions probe` : `cloudReady`, `cloudProviders` et `recommendedEngine` présents.
- `captions cloud-config` : trois statuts masqués et quotas UTC, sans secret brut.
- `agent search "captions cloud"` : retourne `cli.editing_studio.captions.cloud_config`.
- Moteur inconnu, Gemini + `private_zdr`, compte Cloudflare invalide : refusés.

### Parcours réel hors-ligne

- **`Auto` + `private_zdr`, clip court :** Groq échoue (réseau bloqué), Cloudflare n'est pas configuré, Whisper local produit 3 légendes. `fallbackTrace` décrit les trois étapes.
- **`--engine groq`, 1 600 s d'audio :** pré-encodage et découpe exécutés, échec réseau, puis erreur explicite sans bascule (60,9 s).
- Aucun dossier temporaire restant et aucun quota décompté sans réponse HTTP.

## 5. Codec disponible

Le `runtime/ffmpeg.exe` présent sur ce poste propose `libopus`, `aac` et `libmp3lame`. **Opus est donc utilisé.** L'ordre de repli est Opus, AAC, puis MP3, détecté une fois par processus.

## 6. Quotas vérifiés

- **Groq :** 100 requêtes par jour, 1 800 s par heure, 7 200 s par jour. Conforme à la documentation ; minimum facturé de 10 s par requête, pris en compte.
- **Cloudflare :** 46,63 Neurons par minute selon la page tarifaire (46,62 dans la spec).
- **Gemini :** les 300 requêtes par jour viennent de la spec et n'ont pas été revérifiées.

## 7. Tailles (octets)

| Fichier | Taille | Plafond |
| :--- | ---: | ---: |
| `src/editing_studio/cloud_stt/mod.rs` | 18 204 | 24 000 |
| `src/editing_studio/cloud_stt/keyring.rs` | 10 392 | 24 000 |
| `src/editing_studio/cloud_stt/quota.rs` | 13 622 | 24 000 |
| `src/editing_studio/cloud_stt/chunker.rs` | 12 354 | 24 000 |
| `src/editing_studio/cloud_stt/providers.rs` | 22 230 | 24 000 |
| `src/editing_studio/cloud_stt/tests.rs` | 19 465 | 24 000 |
| `src/editing_studio/auto_captions.rs` | 34 483 | 38 000 |
| `src/editing_studio/mod.rs` | 15 549 | 204 800 |
| `src/agent_cli/editing_studio/audio_captions.rs` | 8 617 | 204 800 |
| `src/ui_bridge/studio_x4_ops.rs` | 9 556 | 204 800 |
| `src/agent_registry/catalog_cli_studio_ext.rs` | 53 973 | 204 800 |
| `src/ui_bridge/parity_contract_tests.rs` | 33 309 | 204 800 |
| `schemas/studio-captions-request.v1.schema.json` | 1 218 | — |
| `resources/ui-v2/src/lib/studio/studioX4.svelte.ts` | 7 188 | 18 000 |
| `resources/ui-v2/src/components/studio/StudioCaptionsPanel.svelte` | 19 520 | 22 000 |

`resources/ui-v2/dist/` et `resources/motion-runtimes/tc-scene-engine.js` ont été régénérés par `pnpm build`. Ils contiennent aussi les changements d'interface du chantier parallèle.

## 8. Sources

- [Gemini — transcription audio](https://ai.google.dev/gemini-api/docs/transcription) et [modèle `gemini-transcribe-1`](https://ai.google.dev/gemini-api/docs/models/gemini-transcribe-1)
- [Groq — transcription](https://console.groq.com/docs/speech-to-text), [quotas](https://console.groq.com/docs/rate-limits) et [données](https://console.groq.com/docs/your-data)
- [Cloudflare — modèle Whisper Turbo](https://developers.cloudflare.com/workers-ai/models/whisper-large-v3-turbo/) et [tarifs](https://developers.cloudflare.com/workers-ai/platform/pricing/)
