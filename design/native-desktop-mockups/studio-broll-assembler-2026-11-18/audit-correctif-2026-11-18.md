# Audit correctif — Habillage B-Roll Express

**Date :** 18 novembre 2026  
**Résultat :** les défauts relevés pendant l’audit ont été corrigés. Les validations ci-dessous passent sur l’arbre courant.

## Périmètre audité

Relecture du retrait de l’ancien outil web, du modal natif, du planificateur, de la transaction de `Composition`, des workers et de la commande Agent-First. Le rendu de la modale a été comparé au code après le build `gui-diagnostics`, à 1280 × 820.

## Constats et corrections

| Constat | Cause | Correction |
|---|---|---|
| Des copies préparées par Agent pouvaient rester dans le hub après un changement de projet ou de composition. | Le chemin d’annulation de contexte sortait avant le commit et ne supprimait pas les copies temporaires. | Nettoyage des copies non validées sur annulation de contexte et échec d’envoi au worker, partagé avec le chemin UI. |
| La liste des sources pouvait être périmée à la réouverture du modal. | La découverte ne repartait qu’au changement de composition. | Nouvelle analyse à chaque réouverture, sauf si un scan de la même fenêtre est déjà en cours. |
| Le mode voix analysait tout le clip chevauchant la plage choisie; un silence qui continue jusqu’à la fin pouvait aussi devenir un repère de coupe. | Le worker FFmpeg n’était pas limité à l’intersection demandée et acceptait un silence non terminé. | Scan borné à la tranche temporelle demandée; seuls les silences refermés par une reprise vocale donnent un repère. Les résultats en attente sont rejetés après changement de révision, de plage ou de composition. |
| Un média modifié depuis son ajout pouvait rester proposé comme source valide; une destination symbolique ou de contenu différent pouvait être acceptée. | Le hash de l’asset existant et le type réel du fichier de destination n’étaient pas revalidés pendant la découverte/préparation. | Vérification SHA-256 pendant la découverte et le worker de préparation des assets existants; validation par `symlink_metadata` de la destination B-roll. |
| Les sources inutilisables étaient exclues, mais leur état n’était pas clairement identifiable dans l’interface. | Les avertissements d’exclusion étaient affichés en jaune avec les avertissements d’analyse. | Badge rouge **[Non exploitable]** pour les sources rejetées; les avertissements de scène restent jaunes. La fixture diagnostique contient maintenant un cas synthétique de rejet. |
| La première vérification de la nouvelle fonction de parsing des pauses a révélé par inspection un nom local masquant le vecteur global. | La boucle tentait d’ajouter le repère au vecteur local des fins de silence. | Renommage en `detected_silence_ends`; les tests et le build complet passent ensuite. |
| Une capture intermédiaire répétait le rejet source dans l’aperçu et comprimait visuellement le pied du modal. | Le même avertissement figurait dans la section Sources et dans les avertissements du plan. | L’aperçu masque le doublon; le reçu du plan conserve l’avertissement. La capture finale montre aussi le pied de modal complet. |

## Preuves de validation

- `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check` — réussi.
- `git diff --check` — réussi.
- Tests Rust ciblés — 13 tests B-roll réussis, plus les tests de découpage de plage et de silence terminé (**15 tests distincts**, zéro échec). Le test transactionnel a aussi été relancé séparément.
- `node --test tests/studio-broll-assemble.test.mjs tests/tool-artifact-catalog.test.mjs` — **10/10** réussis.
- `cargo build --locked --offline --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` — réussi. SHA-256 du binaire capturé : `0a2603948c65c22551a0a7979a701fe48d967e5561a69f0458354868082912e1`.
- `pnpm run typecheck` et `pnpm run build` — réussis.
- Le scan du code ne trouve plus l’ancienne route ou les anciens runners de compilation CapCut; les seuls identifiants historiques restants sont dans le test qui vérifie explicitement leur retrait.
- Capture diagnostique finale de la fixture synthétique à **1280 × 820** : [PNG post-audit](studio-broll-assembly-post-audit.png), SHA-256 `94fc52c3ef0dd96877ad3cc6f98d46a57ea802ac7a4c342513d99510d0b0a14b`. Le manifeste confirme `fixtureRevisionUnchanged: true` et n’indique aucune décision Agent/utilisateur créée : [manifeste](studio-broll-assembly-post-audit-manifest.json).

À l’écran, le badge rouge est visible sous la source valide, les trois stratégies et la destination restent accessibles, l’aperçu occupe son panneau et les actions de pied de modal restent visibles. Les libellés visibles correspondent au code du modal. Cette capture est un framebuffer de diagnostic; elle n’est pas issue d’une Composition utilisateur.

## Limites et points à clarifier

- La demande mentionne des temps forts BPM dans le schéma de flux, mais la spécification détaillée décrit une cadence cible modulée par alternance et accélération. Le code livré implémente cette cadence; **il ne détecte pas les battements musicaux et ne synchronise pas les coupes au BPM**. Cette ambiguïté reste à trancher.
- L’export optionnel vers CapCut montré dans le schéma n’est pas inclus dans l’assemblage natif.
- Les clics réels, le choix de fichiers utilisateur, l’insertion dans un projet réel, l’exécution Agent IPC de bout en bout et le package Release n’ont pas été vérifiés. `actionParityTested` et `releasePackageTested` restent à `false` dans le manifeste.
- Le test de rejet d’un lien symbolique est compilé uniquement sur Unix (`cfg(unix)`) et n’a donc pas été exécuté sur ce poste Windows; le test de destination régulière et d’empreinte a réussi.

