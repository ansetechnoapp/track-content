# Visuels du script — vignettes locales et lecture synchronisée — 17 novembre 2026

## Portée

Revoir la galerie **Visuels du script** et ses contrôles de timeline pour montrer l’état local d’un média, récupérer les vignettes externes en arrière-plan et piloter la Composition commune depuis **Visuels**. La galerie conserve sa grille, son inspecteur et ses filtres; la timeline reste dans le même écran.

## Capture de référence et comparaison au code

La [capture live de Visuels, 1280 × 820](baseline/live-visuals-1280x820.png) vient de la fenêtre Desktop ouverte, projet « L’énigme de Chevaline », révision Visuels 6. Le statut natif indiquait **19 propositions, 0 placement**, une composition de **15:42.969** et un playhead de Composition à **03:54.883**. La capture de Visuels montrait deux cartes Référence sans image et une timeline affichant **0.00 s**.

Le code courant correspond aux pixels observés : `gallery.rs::render_card` dessine un fond `Référence` quand le candidat n’a pas de chemin local; le worker ne décode que les fichiers locaux. `timeline.rs` lit `ScriptVisualsUiState.timeline_playhead_us`, distinct de `workspace.composition.playhead_us`. Enfin, la vue Visuels est exclue de la source `PlayerMedia::Composition` dans `app.rs`, et le raccourci Espace ne bascule pas le transport de Composition dans cet écran.

Cette différence explique les deux défauts visibles : des cartes vides et une timeline qui ne suit pas le transport courant.

## Proposition

![Maquette déterministe Visuels, 1280 × 820](proposal/script-visuals-media-playback-1280x820.png)

Les paysages et les états de carte de la proposition sont des exemples **synthétiques de maquette**, pas des médias trouvés ou téléchargés pour le projet. Le nombre de propositions, l’absence de placements, la durée, le playhead, le texte de l’inspecteur, les onglets et les contrôles repris viennent de la capture live ou du code. Les marqueurs bleus indiquent les changements demandés :

1. Vignette visible et badge de cache local au lieu d’un pavé vide.
2. Statut du média et action **Télécharger localement** au niveau de la carte.
3. Contrôle **Lire / Pause** et tête de lecture calés sur le playhead partagé de Composition.

## Spécification d’implémentation

| Élément | Libellé / état | Action et résultat |
|---|---|---|
| Carte avec aperçu seulement | `Aperçu en cache local · média distant` ou `Aperçu uniquement · média distant` | Le premier état confirme que l’image réduite est dans le cache disque; le second couvre une vignette affichée temporairement ou une page qui ne fournit aucun média complet vérifiable. |
| Carte sans aperçu | `En attente d’aperçu` puis `Vignette indisponible` en cas d’échec | La requête part en arrière-plan pour une carte visible; un spinner discret occupe la carte pendant l’attente, puis la carte signale l’échec et propose une nouvelle tentative. |
| Carte avec fichier validé | `Média local` | Affiche la vignette issue du fichier local; l’action de téléchargement disparaît. |
| Carte distante téléchargeable | `Télécharger localement` | N’est activé que si les métadonnées donnent une URL de média complète distincte de la page et un MIME cohérent. Le worker revalide hôte, redirections, MIME réel, taille, signature, dimensions/durée et empreinte avant d’écrire dans `medias/<folderId>/` et de modifier le candidat. Une `og:image` ne suffit jamais. |
| Carte en cours | `Téléchargement…` | Désactive l’action en cours; le statut d’erreur et l’action de reprise restent sur la carte si le worker échoue. |
| Transport de la timeline | `Lire` ou `Pause`; raccourci `Espace` | Bascule le transport du Studio; la Composition et son lecteur font avancer le playhead partagé. Si un champ de saisie ou le terminal a le focus, Espace garde son usage de saisie. |
| Scrub / sélection d’un passage ou d’un plan | heure de Composition | Écrit dans `CompositionEditorState.playhead_us` et demande le seek au lecteur partagé; le passage ou placement actif suit cette heure. |

Les vignettes et le média source sont deux objets distincts : le cache d’aperçu contient une image réduite, une empreinte SHA-256 et la clé de provenance; un téléchargement de média ajoute le fichier complet au hub canonique. L’interface ne marque pas un média comme local tant que le worker n’a pas confirmé le fichier et sa validation. Les URLs admises restent limitées aux fournisseurs pris en charge, avec HTTPS, hôtes et redirections contrôlés, types MIME, tailles, dimensions et délais bornés.

Le playhead de la maquette est à **03:54.883** dans la durée **15:42.969**, comme le statut live; la rangée Visuels est volontairement vide parce que le document observé n’a aucun placement. Aucune carte, piste ou image de production n’est fabriquée dans la proposition.

## Revue des pixels de la maquette

- Les onglets, filtres, entête de galerie, zone de dépôt, inspecteur et échelle de la timeline concordent avec la capture live et `gallery.rs` / `timeline.rs`.
- Les changements visibles restent ceux de la demande : aperçu, état du média, téléchargement, lecture et playhead partagé.
- Les contenus synthétiques sont marqués dans chaque vignette et décrits ici; la ligne Visuels ne contient aucun placement inventé.
- Le titre `Timeline synchronisée` remplace `Timeline indépendante` conformément à l’autorité temporelle déjà établie dans `interface-ui-ux-reference.md`.

La maquette a été inspectée à sa taille native. Le rendu post-implémentation devra être comparé à cette image et à la capture de référence, à 1280 × 820. L’état compact, les interactions réelles, les téléchargements réseau et la sortie audio restent à qualifier après le code.

## État d’implémentation — 17 novembre 2026

La galerie charge les aperçus des seuls domaines Wikimedia Commons, Pexels et Pixabay dans des workers bornés. Les images réduites validées sont persistées hors du projet, sous le cache Desktop `cache/script-visuals-thumbnails`; ce cache ne signifie pas que le média source est local. Les fiches **Idée**/**Référence** sans URL ont un placeholder illustré géométrique, sans image inventée. Les pages Pexels/Pixabay qui exposent uniquement `og:image` restent en aperçu seulement; seules les URLs de fichier complet identifiées séparément et validées peuvent activer le téléchargement. Les références Commons sont résolues par l’API officielle; la vignette `thumburl` et le fichier complet `imageinfo.url` restent distincts.

Le téléchargement vérifie HTTPS, hôte et redirections, épingle la résolution DNS publique, borne les délais et octets, contrôle MIME/signature et inspecte les dimensions ou la durée hors UI. Il écrit un fichier complet dans le hub canonique avant de remplir `media_path`, SHA-256 et le type du candidat; les transferts obsolètes sont annulés ou nettoyés quand leur fichier n’est référencé par aucun candidat.

**Lire/Pause**, Espace et le scrub utilisent le playhead de `CompositionEditorState`; la vue n’entretient pas d’horloge parallèle. La capture de la maquette reste une proposition déterministe : aucune capture post-build ou interaction native n’a été produite pour cette implémentation. Voir la section correspondante dans [`interface-ui-ux-reference.md`](../../../native/track-content-desktop/docs/interface-ui-ux-reference.md).
