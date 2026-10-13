**Ce fichier contient des remarques très importantes pour vous aider à mieux réaliser le montage vidéo de ce projet, mais aussi d'autres projets à l'avenir.**

## Vidéo de référence

`C:\Users\kevin\Allproject\track_content\project\00000008\A calm product promo animation for Claude- a Fable 5.5 video.mp4` — une animation promo produit, au ton calme, réalisée par Claude (Fable 5.5).

## Objectif

Vérifier si Codex (GPT-6) est capable de produire une vidéo du même type.Soit extactement soit meilleur
## Retour de l’utilisateur — 2026-10-08

- La première réalisation a été évaluée à 5/20 **le 8 octobre 2026 à 15:18:44 (heure locale UTC+01:00, soit 14:18:44 UTC)** et doit être considérée comme un échec, car elle s’éloignait trop de la vidéo source. Revoir les deux rendus visuellement et corriger l’orientation. Preuve : message utilisateur de la session Codex `01a11b45-b428-7273-9e70-8624fde49a81`, ligne 3579 du journal `C:\Users\kevin\.codex\sessions\2026\10\08\rollout-2026-10-08T12-28-35-01a11b45-b428-7273-9e70-8624fde49a81.jsonl` (« … je dirai même que donnerai une note de 5 sur 20 ») ; l’assistant l’accuse réception à 15:24:38 et consignera cette section dans `users.md` à 17:03:59.
- Ne pas confondre la génération directe d’une image et l’animation codée dans HyperFrames utilisée pour ce projet.
- L’utilisateur a autorisé la réalisation autonome avec les outils du projet.
- Ton plus grand défaut que tu doit corrigé dans tous tes projets de création de contenu video , c'est que tu ne prend pas le temps de travaillé les petits détailles comme les icones, Les symboles,Rayons, poids de trait, espacements, tailles de texte, opacités,La lumière et la matière,La typographie fine,Le micro-mouvement, pixel, La transition, Le positionnement mesuré au lieu deviné, La finition de rendu et le son

## Grille de finition — ce que « petits détails » veut dire

Les icônes ne sont pas le défaut : c'est le premier endroit où il se voit. La règle générale est plus large :

> **Dès qu'un élément est un placeholder là où il pouvait être la vraie chose, il reste à faire.** « Le bon contenu au bon moment » ne conclut pas une réalisation ; « cela a l'air d'avoir été dessiné par un designer » oui.

Dix familles à contrôler. Cette grille reste ici parce qu'elle porte les constats mesurés dans `production/canvas-webcodecs/composition.ts` (rendu du 9 octobre 2026), et non devinés. La règle permanente, sans fait particulier à ce dossier, vit dans la section « Finition des petits détails » de `memory/agents/03-video-capcut-medias.md` : c'est elle qui s'applique à tous les projets, ce document n'en est que l'application.

| Famille | Ce qu'il faut contrôler | Constat sur ce rendu |
|---|---|---|
| Symboles et icônes | Tout signe qui porte un sens doit être un tracé, pas un caractère de police : icônes, chevrons, flèches, coches, `×`, hamburger, point d'enregistrement, logo de marque, guillemets typographiques, unités (`°`, `µ`, `×`) | 9 glyphes Unicode tiennent lieu d'icônes : `↑` `⌄` `■` `●` `›` `−` `✓` `☑` `✳`. Le logo Claude est un `✳` texte alors que le symbole vectoriel existe dans le même fichier |
| Système de valeurs | Rayons, poids de trait, espacements, corps de texte, opacités doivent venir d'une rampe de 5 à 8 valeurs, pas d'un nombre retapé à chaque appel | 20 rayons distincts (0 à 55), 20 corps de texte, 10 poids de trait, aucun pas d'espacement partagé |
| Lumière et matière | Ombre douce sous les surfaces qui flottent, ombre de contact, dégradé de dessus sur un bouton, reflet intérieur, vignette, grain ou dither sur tout aplat | 0 appel de dégradé, 0 ombre portée, 0 grain. La seule ombre du film est une ellipse plate sous la mascotte ; le fond ivoire reste plat sur 1 732 frames |
| Typographie fine | Formes de lettres réelles et non la police de repli ; centrage optique et non géométrique ; graisses complètes ; suivi (tracking) sur les petits corps ; chiffres tabulaires dans les colonnes de nombres | `Arial`/`Georgia` de repli, `textBaseline="middle"` (centrage mathématique), aucun réglage de suivi, deux graisses seulement, colonnes du tableur non alignées |
| Micro-mouvement | Asymétrie entrée/sortie, overshoot et stabilisation, anticipation, et surtout décalage (stagger) entre éléments d'un même groupe | Un seul easing pour tout le film, tous les fondus à `.18/.18`, aucune avancée décalée : les 3 cartes, les 4 lignes du sélecteur, les 20 cases de la grille et les coches vertes apparaissent sur un seul frame |
| Vie des surfaces et maintien de l'attention | Aucun instant mort : sur chaque plan, y compris pendant un maintien, au moins un élément continue de bouger et porte l'attention — échelle 1.00→1.012, dérive lente, pulsation, clignotement du curseur, ondulation d'un personnage, grain animé, texte qui se révèle. Un temps de pause voulu se traite en déplaçant le porteur d'attention sur une autre couche, jamais en figeant tout le cadre | Sur 18 fonctions de dessin, 4 seulement reçoivent le temps (`drawChart`, `drawTerminal`, `drawSpreadsheet`, `drawRayBurst`) et 14 tiennent leur plan au pixel près ; `drawSpreadsheet` reçoit le paramètre `t` et ne l'utilise jamais. Le paramètre `frame` est reçu par la scène 1 et jamais utilisé |
| Transitions | Un changement de plan peut être un raccord objet→objet (une forme devient la suivante), pas seulement un fondu d'alpha | Tous les raccords sont des fondus d'alpha vers l'ivoire, ce qui se lit « PowerPoint » ; les zones de chevauchement entre scènes ne sont pas chorégraphiées |
| Positionnement mesuré | Ce qui dépend du contenu (curseur, surlignage, bulle, soulignement, troncature avec `…`) se calcule à partir de la mesure du texte, pas d'une coordonnée tapée à la main | Le curseur du champ de recherche est posé en dur, détaché du dernier glyph ; le même fichier sait mesurer avec `txtWidth()` pour les tâches barrées — deux standards dans un seul fichier |
| Crédibilité des props | Tout ce qu'un spectateur qui connaît le produit peut vérifier : versions, noms, chimie de l'interface, arithmétique des chiffres affichés | Fait juste : `v2.1.289`, `~/acme/checkout`, `6:41`, « 45 passed », totaux du tableur corrects. Fait faux : « Fable 5.1 » à l'écran alors que le sujet du projet est Fable 5.5, et un sélecteur mélangeant 5.1 / 5.5 / 4.5 |
| Finition de rendu et son | Traits de 1 pixel et gestion du ratio de device avant mise à l'échelle ; espace coloré déclaré ; la bande-son dicte les cuts, les whoosh, les clics et les ticks de frappe | Filets redessinés sur une grille puis mis à l'échelle ; aucun espace coloré déclaré ; piste AAC réutilisée sans avoir été écoutée, donc aucun plan calé sur un temps |

## Passe de relecture obligatoire avant de valider un rendu

Cause racine du 5/20 : le budget d'attention est allé à l'analyse de la source (revue image par image dans `production/source-review.md`) et presque rien à celle de la sortie (`plan.md` ne consigne qu'une « inspection des aperçus et comparaison **du début** avec la source »).

- La relecture de **ma** sortie doit être au moins aussi dense que la relecture de la source, jamais moindre.
- Trois passes, dans cet ordre, avant d'annoncer un rendu terminé : **plein zoom** sur un seul élément pendant dix secondes (un élément qui passe de « correct » à « placeholder » au zoom est à refaire) ; **plan figé** sur chaque maintien, en désignant à chaque fois l'élément qui porte l'attention — si aucun élément mobile ne peut être nommé, le plan est en défaut ; **sans le son puis avec** (le montage doit rester lisible, et le son doit apporter ses appuis).
- Comparer la sortie frame à frame contre la source sur les passages revisités, et consigner l'écart restant au lieu de le déclarer implicite.
- Limite à garder visible : les constats sur le rendu sont vérifiés dans le code ; les affirmations sur ce que fait la référence viennent d'échantillons à une image par seconde et restent des inférences. Une passe sur les transitions demande de rééchantillonner la source à 10 i/s.