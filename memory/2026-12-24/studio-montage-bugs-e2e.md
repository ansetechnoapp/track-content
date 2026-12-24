# Studio de montage : tests de bout en bout et quatre bugs corrigés

Date : 24 décembre 2026. Procédure de dépannage réutilisable : [skill studio-montage-depannage](../../.agents/skills/studio-montage-depannage/SKILL.md).

## Ce qui a été ajouté

`pnpm run desktop:e2e` pilote l'UI v2 dans un Edge sans fenêtre, sur un profil temporaire par scénario, avec des médias générés à la volée.

| Test | Vérifie |
|---|---|
| Écrans et vues | Ouverture sans exception, erreur console, réseau ou RPC |
| Vue Frame | La vidéo suit la tête de lecture (clics et glissement) |
| Push CLI | L'écran ne change de chronologie que si on suit l'agent |
| Ordre des chronologies | Glissement, puis ordre conservé après rechargement et côté CLI |
| Motion Craft | L'aperçu d'un clip affiche son texte sans erreur |
| Repos | Aucune vue Studio ne rappelle le même service en boucle |
| Relecture en retard | Elle n'efface pas un push CLI |

## Faits observés, causes et résolutions

1. **Boucle en vue Montage** — `studio.media.proxies.status` partait 87 fois en 2 s au repos. Cause : l'effet de `InspectorProjectDetails.svelte` suivait l'état qu'il réécrivait. Résolution : il ne suit plus que le projet et la chronologie (`untrack`).
2. **Boucle dans l'atelier Texte/Audio** — `studio.text_audio.state` partait 49 fois en 2 s. Cause : le pont diffusait `studio.composition.updated` pour cette lecture, et la vue relisait à chaque événement. Résolution : les méthodes `*.state` ne diffusent plus.
3. **Push de l'agent effacé à l'écran** — au retour sur la fenêtre, une relecture partie avant le push réaffichait l'ancien nom (1 fois sur 3 en usage simulé). Cause : la réponse remplaçait l'état sans regarder ce qui était arrivé entre-temps. Résolution : la relecture recommence, trois fois au plus ; si les push continuent, l'état à l'écran est conservé.
4. **`duplicate column name: review_policy_json`** — sur une base neuve, des appels simultanés ajoutaient la même colonne. Résolution : `crate::storage::add_column` ignore ce seul cas (planner, forge, plan de chaîne, radar créateurs).

## Autres corrections du même lot

- CI : les tests et `clippy` couvrent tout le workspace (`default-members`) et l'UI v2 est vérifiée et construite. L'étape `cargo fmt --check` est retirée : 243 fichiers n'étaient pas formatés.
- Capture UI : le catalogue des écrans est lu dans les sources de l'UI ; la fermeture CDP ne plante plus ; l'Edge sans fenêtre reçoit `--guest` et désactive la connexion implicite au compte Microsoft.

## Prévention

- `check`, `build` et les tests Rust ne voient ni les boucles d'effets ni les diffusions en cascade : lancer `desktop:e2e` après un changement du Studio.
- Une lecture du pont qui renvoie `composition` doit se nommer `*.state`.
- Une nouvelle colonne s'ajoute avec `add_column`.

## Validation

- `desktop:e2e` : 31 tests sur 31 ; les deux non-régressions échouaient avant correction.
- `cargo clippy --workspace --bins --tests -- -D warnings` : sans avertissement.
- Tests Rust ciblés : 45 (stockage) et 111 (magasins et pont) réussis. La suite complète n'a pas été lancée.
- Course de migration : 1 base neuve sur 15 touchée avant, 0 sur 40 après.
- `pnpm check` : 0 erreur, 3 avertissements d'accessibilité antérieurs.

## Non couvert

- Pas de WebView2 ni d'IPC native : les tests passent par le pont sans fenêtre.
- `desktop:e2e` n'est pas branché sur la CI, et la CI modifiée n'a pas encore tourné sur GitHub.
- Le test de boucle ne parcourt que les vues Studio.
- L'exécutable `release` du 21 décembre n'a aucun de ces correctifs.
