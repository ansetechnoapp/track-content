# Audit corrigé — Visuels du script — 15 novembre 2026

## Corrections confirmées

- Le libellé **Zoom** était coupé au bord droit sur les captures r5. Le premier ajustement r6 ne suffisait pas; la capture r6 a confirmé le défaut. r7 retire le sous-layout aligné à droite et place le curseur et ses commandes dans un groupe `horizontal_wrapped`. Les trois nouvelles captures montrent tous les contrôles en entier.
- À l’ouverture d’un document Visuels, aucun placement n’est sélectionné implicitement comme cible de remplacement. Une sélection explicite reste conservée si son placement existe; une sélection devenue obsolète est effacée.
- L’import Agent inspecte les médias locaux avec le même contrôle FFprobe que l’import composition : type, codec, durée, dimensions et cadence rationnelle sont dérivés du fichier; le hash et le chemin sont vérifiés à nouveau avant l’enregistrement.
- La suite complète a révélé trois assertions de tests devenues obsolètes : le test de snap désactivait une option activée par défaut, un test UI attendait 7 compétences alors que le catalogue défini en embarque 6, et un test de refus de proposition supposait à tort que le script préalable n’avait créé aucun clip. Les fixtures/assertions ont été corrigées sans changer le comportement produit.

## Captures après la correction finale

Fixture `script-visuals` synthétique, profil Desktop temporaire et isolé, un candidat image généré. Aucun script, média, montage ou projet utilisateur n’est lu ou modifié.

- 1920 × 1080 : [capture](1920x1080/editing-studio-script-visuals.png) · [manifeste](1920x1080/snapshots.json)
- 1280 × 820 : [capture](1280x820/editing-studio-script-visuals.png) · [manifeste](1280x820/snapshots.json)
- 980 × 780 : [capture compacte](980x780/editing-studio-script-visuals-compact.png) · [manifeste](980x780/snapshots.json)

SHA-256 du binaire diagnostique commun aux trois manifestes : `e40e0190169c51ae84d0ad5ee8e2f508d51dfd88e7bbd95c09227679a7fde03c`.

Inspection manuelle : le groupe Zoom complet reste dans le cadre aux trois largeurs, sans clipping ni chevauchement. La capture 1280 × 820 ne montre que le début du grand aperçu de l’inspecteur; à 980 × 780, cet aperçu se trouve sous la ligne de flottaison et est accessible en faisant défiler l’inspecteur. Une seule carte est présente dans la fixture, donc la grille n’atteste pas visuellement les états de trois colonnes à 1280 px ou de deux colonnes à 980 px.

Les manifestes confirment `visualInspectionComplete: true`, `fixtureRevisionUnchanged: true` et `agentPlansOrHumanDecisionsCreated: false`. Ils conservent `actionParityTested: false`, `humanApprovalTested: false` et `releasePackageTested: false`.

## Vérifications reproductibles

- Build diagnostique réussi : `cargo build --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --features gui-diagnostics`.
- Suite unitaire complète : `cargo test --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --features gui-diagnostics --bin track-content-desktop -- --test-threads=1 --quiet` — 1 039 réussis, 0 échec, 4 ignorés.
- Tests Visuels ciblés : 46 réussis. Tests du contrat d’inspection composition : 3 réussis (PNG et dimensions, vidéo portrait à 30000/1001, rejet du codec non compatible).
- `rustfmt --edition 2024 --check --config skip_children=true` sur les modules Rust concernés, validation de la syntaxe JSON du schéma d’import et `git diff --check` réussis.

Le build et les captures r7 sont postérieurs au dernier ajustement d’interface. La suite complète a été exécutée juste avant ce changement de disposition, qui a ensuite été recompilé et inspecté visuellement; aucun comportement métier n’a été modifié par cet ajustement.

## Limites restantes

- La capture est un framebuffer de diagnostic, pas une fenêtre utilisateur pilotée; elle ne qualifie pas le DPI Windows ni les interactions de clic, validation, remplacement ou transfert.
- La recette réelle 8.4 reste en attente d’un projet explicitement réservé aux essais. L’audit du registre demeure en lecture seule; aucun projet de production n’a été modifié.
- r6 est conservé dans le dossier voisin comme preuve de l’itération qui n’avait pas encore éliminé le clipping.
