# Assembler Vidéo A + Vidéo B — audit et proposition v5.11

## Preuves

- Captures natives `gui-diagnostics`, viewport 1600 × 1000, binaire SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd` : [fixture active, haut de page](../observations/build-current/module-comparison-current-v511-active.png) et [projet inactif](../observations/build-current/module-comparison-current-v511-empty.png). Les captures source complètes et les images de proposition sont consignées dans le [manifeste](../observations/build-current/module-comparison-current-v511-manifest.json).
- Écran : `native/track-content-desktop/src/app/comparison_ui.rs::comparison_module_screen`.
- Modèle, défauts, timeline et préflight : `native/track-content-desktop/src/comparison.rs`.
- Catalogue et limites : `native/track-content-desktop/src/tool_catalog.rs`.
- Commandes CapCut : `tools/agent-script-registry.mjs`, entrées `capcut.comparison-append-preflight` et `capcut.comparison-append`.
- Ancienne proposition : [v5 générique projectless](../v5-focus-workspace/native/module-comparison.png).

Le profil de diagnostic actif contient uniquement `gui-fixture` / `GUI-FIXTURE-DRAFT`, le titre synthétique « Diagnostic natif — fixture synthétique », la révision 1, source `native` et `media: []`. Aucun fichier, métadonnée de média, run, tâche, modification de révision ou décision n’a été ajouté. Le cliché visible du build actuel s’arrête en haut de la page défilante; les sections inférieures ont été relevées dans le code, pas présentées comme visibles sur cette capture.

## État de départ comparé au code

| Contrôle | Valeur/state relevé |
|---|---|
| Projet | `projectId gui-fixture`, titre synthétique, révision 1; `draftId GUI-FIXTURE-DRAFT` lié exactement au titre. La fiche est chargée et propre. |
| Template | `Plein écran puis comparaison`, séquence A plein écran → B plein écran → vue partagée; profil CapCut historique `alternating-3s-v1`. Les trois autres templates et `Plan manuel personnalisé` restent disponibles dans le menu. |
| Timeline initiale | `full-sources-aligned-v1`, 18 segments, 61 s : accroche sans vidéo 0–5 s, 16 plans de 3 s, révélation/CTA 53–61 s. C’est la timeline réelle créée par `Draft::default()` même en l’absence de fichiers sources. |
| Format et options CapCut | Fiche 1080 × 1920, 30 i/s; comparateur actif; layout natif `a-top-b-bottom`; audio des sources coupé et textes activés; ouverture après ajout désactivée. Le format de la fiche est indicatif : l’ajout conserve le canevas et la cadence du brouillon lié. |
| Sources A/B | Libellés `Vidéo A` / `Vidéo B`, plateforme `Autre`, placement respectif haut/bas, statut `à étudier`. Chemin, nom, URL, ID vidéo, créateur, titre, mesures, SHA-256 et notes sont vides. Le registre média ne contient aucune vidéo. |
| Données et récit | Min/max absents; devise `EUR`, région `À préciser`, confiance `inconnue`; hypothèses, inclus et exclus vides. Accroche, révélation, CTA, notes voix off et musique vides. |
| Audio et intro | Audio désactivé, libellé `Musique ou voix off`, début 0, volume 0,75, fondu entrée 0,2 s, sortie 0,5 s; aucune durée ni fichier. Intro motion désactivée et sans fichier/mesure. |
| Préflight local | Cinq blocages calculés par `Draft::preflight()` : durée positive et chemin absolu manquants pour A et B, puis accroche/révélation/CTA requis tant que les incrustations sont actives. La timeline par défaut reste présente et cohérente. |
| Résultats | Aucun manifeste/plan exporté, aucune opération de projet, aucun résultat ou artefact de preview. |
| Commandes CapCut | `Précontrôler l’ajout d’une comparaison dans CapCut` (lecture seule); `Ajouter la comparaison sur de nouvelles pistes CapCut` (écriture avec confirmation Desktop). Les formulaires réclament le manifeste exporté et un titre de piste, par défaut `COMPARAISON`. |

## Comparaison visuelle

La capture actuelle place contexte et actions en haut, puis empile modèle, registre, deux éditeurs sources, import, aperçu, données, texte/audio, timeline, résultats, historique et raccourcis dans une seule longue page. Le dock droit répète description et statut. La capture active n’en montre que le début. L’ancienne v5 ne représentait que la garde sans projet avec une carte générique; elle ne concevait ni l’édition active ni une timeline.

La [proposition Sources](native/comparison-sources-active.png) donne les deux sources la même place, rend visibles provenance, métadonnées, mesures et commandes, puis remplace la longue page par des espaces de travail. La [vue Séquence](native/comparison-sequence-active.png) montre la durée et les 18 segments générés, expose les champs d’édition comme une liste défilante et sépare les paramètres CapCut. La [vue Données & récit](native/comparison-story-active.png) conserve les prix, leurs cases `défini`, la narration, les réglages audio et l’intro. La [vue CapCut & résultats](native/comparison-control-active.png) distingue le préflight local, les exports et les deux actions CapCut raccordées. La [garde projectless](native/comparison-needs-project.png) reprend la phrase et le contrôle de sélection issus du code.

Trois corrections d’ergonomie sont proposées, donc ne sont pas des états actuels :

1. Le bouton de prévisualisation vidéo est actuellement activé dès qu’un projet actif existe, même avec chemin/SHA absents; le clic mène ensuite à une erreur de validation. La maquette le garde désactivé jusqu’à l’import géré et à la vérification de l’empreinte. L’audio intégré suit déjà une garde plus stricte.
2. Sans durée source, le calcul de « prochain plan » est désactivé, mais le texte courant dit que les deux sources sont déjà entièrement couvertes. La maquette indique plutôt que les mesures A/B manquent.
3. Les valeurs width/height absentes sont affichées comme `—` dans la proposition, au lieu de faire passer le zéro de l’éditeur actuel pour une mesure réelle.

Les états d’import/annulation/progression SHA-256, mesures FFprobe, sélection de source du registre, aperçu vidéo/audio, édition détaillée d’un segment, fiche modifiée/non sauvegardée, résultats récupérables, erreurs et rapport du préflight CapCut restent à capturer avant implémentation. Les onglets v5.11 sont une proposition de navigation qui regroupe les sections existantes; leur état actif n’a pas été testé. `actionParityTested` et `releasePackageTested` restent faux. Le `/goal` reste actif; React métier `/tools` est explicitement exclu, la coquille native Outils web et ses docks restent concernés.
