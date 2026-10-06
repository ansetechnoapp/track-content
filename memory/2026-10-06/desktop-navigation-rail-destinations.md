# Destinations du bureau dans le rail gauche

## Faits observés

La navigation principale était répartie entre le rail de 76 px (Accueil, Projet, Paramètres) et la colonne voisine (sept destinations de l’espace de travail). La seconde colonne affichait ensuite aussi le catalogue des modules `/tools`.

## Cause

La séparation des destinations principales et des modules prenait une partie importante de la colonne gauche et répétait Accueil et Projets dans plusieurs zones de navigation. À l’audit, les pictogrammes Unicode de ces liens rendaient des carrés de remplacement avec la police embarquée d’egui, le défaut déjà décrit dans [`native-egui-font-fallback-visual-check.md`](../2026-10-02/native-egui-font-fallback-visual-check.md).

## Résolution appliquée

Les sept destinations encadrées sont maintenant des boutons verticaux du rail gauche : Accueil agents, Projets, Importer les projets, Nouvelle production, Opérations et résultats, Outils web `/tools`, Sites et médias. Leurs pictogrammes sont remplacés par des initiales ASCII lisibles. Paramètres reste dans le rail. La colonne suivante commence désormais par Modules · `/tools`, avec sa recherche et ses ressources.

L’entrée Outils web appelle maintenant `switch_to_tools_mode()` comme la barre supérieure; cette méthode conserve l’écran natif de retour et efface un éventuel état de transition en attente.

## Prévention

Ajouter les destinations de premier niveau au rail; garder dans la colonne voisine le catalogue des modules et ses ressources. Le rail possède un défilement vertical pour conserver l’accès aux entrées sur les fenêtres plus basses. Vérifier les pictogrammes dans une capture framebuffer egui et préférer les libellés ASCII lorsque la police les remplace. Les boutons d’un mode distinct doivent passer par son helper de bascule.

Pour une capture diagnostique, construire le binaire sous bail Cargo, libérer ce bail, puis lancer le binaire directement. `cargo run` garde le verrou `cargo-target` pendant toute la fenêtre; une synchronisation enfant réclame aussi `project-registry-write` et son bail hérité est alors refusé.

## Validation

`pnpm run project:registry-audit` : 7 projets, 7 dossiers, parité locale synchronisée (6 actifs, 1 archivé). Suite Rust avec `gui-diagnostics` : 190 réussis, 0 échec, 1 ignoré; build diagnostique réussi sous scheduler. La capture framebuffer native [navigation-rail-final.png](../../native/track-content-desktop/work/navigation-rail-audit-2026-10-06/navigation-rail-final.png), en 1280 × 820, montre les sept destinations et Paramètres sans chevauchement ni découpe; le catalogue Modules commence sous l’en-tête.

`git diff --check` passe. `rustfmt --check app.rs` échoue sur d’autres écarts du grand fichier; le filtre des lignes de navigation ne montre aucun écart. Cinq avertissements `dead_code` sans lien restent à la compilation. Aucun clic de navigation n’a été exercé dans cette capture.

Une première capture lancée avec `cargo run` a affiché un échec de `project.registry-sync` : son enfant demandait le verrou `project-registry-write`, absent du bail Cargo hérité, lequel ne détenait que `cargo-target:native-track-content-desktop`. Après reconstruction puis lancement direct du binaire dans un profil isolé, la capture finale ne montre plus cet échec. Le registre projet a été audité avant cette reprise; aucune identité canonique n’a été modifiée.
