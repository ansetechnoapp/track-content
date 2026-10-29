# Montage vidéo — proposition de hiérarchie — 29 octobre 2026

**Statut : décisions d’interface appliquées au code et confirmées par des captures natives diagnostiques.** Les trois maquettes restent des rendus de conception; les captures post-build montrent le logiciel compilé dans l’état Montage vidéo avec une fixture synthétique.

## Maquettes

### Clip sélectionné

![Montage vidéo avec source, aperçu, inspecteur et deux segments sélectionnés](01-montage-clip-selection.png)

### Montage vide

![État vide avec invitation à importer un média et aperçu vide](02-montage-vide.png)

### Échec du rendu

![Échec du rendu présenté dans Messages du Studio sous Contexte actif](03-montage-erreur-rendu.png)

Les images font 1919 × 1031 pixels et utilisent la capture utilisateur comme coque de fenêtre. La mise en page interne est une proposition déterministe. Les noms, valeurs et le photogramme viennent des captures fournies; l’état vide est illustratif.

## Sources et comparaison code–capture

Les pièces jointes sont conservées dans [`baseline/`](baseline/) :

- `user-montage-video-1919x1031.png` : aperçu, inspecteur, timeline, média et état d’échec; identité du build et échelle DPI inconnues.
- `user-media-panel-583x371.png` et `user-sequence-panel-586x381.png` : deux états du panneau gauche.
- `user-capcut-reference-1919x1025.png` : capture CapCut fournie pour la comparaison visuelle.

Dans le code, `editing_studio_composition_ui.rs` possède les panneaux, l’aperçu, le dimensionnement et les clips; `editing_studio_rush_ui.rs` possède les commandes de timeline; `editing_studio_editor_ui.rs` possède la navigation et le choix de barre fusionnée. Le lecteur est WebView2. Les captures du bundle `b098c13def02ed11b7ffdb1c9fbc0e301b1437dd0d57c49a9757c90f1957fd10` dans `diagnostics-current-*` sont l’état avant correction compacte : à 980 × 680, l’aperçu se trouvait plus bas dans la pile défilante. Cette observation a conduit à la décision des trois onglets compacts décrite ci-dessous.

Un contrôle du Desktop pendant cette exploration a trouvé la vue **Texte & audio** à 1280 × 820 points, pas **Montage vidéo**. Le processus ouvert utilisait le bundle `726c77b6…`; son exécutable a l’empreinte SHA-256 `98F4DD2F1CC96E555A4843A641ED4AF83D150B8EF4A42CC8B0F5DB420031BC7C`. `editing_studio_composition_ui.rs` a été modifié à 06:29, après le démarrage du processus à 06:27 (heures locales de la machine). Aucune capture live appariée au code courant n’a donc été revendiquée. Ces images sont des propositions de composition, pas une validation de fidélité ni une remise prête à coder.

## Décisions de conception et état d’application

- Garder le modèle existant : sources à gauche, aperçu au centre, Inspecteur à droite, timeline en bas. Les quatre rôles et la palette sombre/turquoise existent déjà; aucune refonte de thème n’était nécessaire.
- Fusionner les commandes générales et celles de **Montage vidéo** dans une barre contextuelle sous la navigation. Le code réutilise la barre d’action et le garde-fou d’export existants; la capture post-build montre une seule rangée d’actions.
- Donner à la timeline environ 42 % de la hauteur disponible, plafonnée à 450 points, sans supprimer son séparateur réglable. Viser 32/38/30 entre Médias, Aperçu et Inspecteur, avec le centre conservé à au moins 320 points.
- Poser les noms de clips sur une bande sombre limitée à la zone du clip; garder le nom complet dans l’infobulle déjà présente. Les commandes fréquentes restent sous forme d’icônes avec infobulles; glisser-déposer et pistes cibles restent gérés par le code existant.
- Garder les messages de rendu dans le centre de messages sous Contexte actif, et les propriétés dans l’Inspecteur selon la sélection. Le statut de rendu n’est pas dupliqué au-dessus des panneaux.
- Sous 920 points de largeur disponible, garder la timeline en bas et basculer le panneau supérieur entre **Médias**, **Aperçu** et **Inspecteur**; sélectionner **Aperçu** à l’ouverture. Cela évite de faire défiler une pile pour trouver le lecteur et préserve l’accès au bac de médias pour le glisser-déposer.
- Les variantes vide, erreurs et aperçu portrait dessinées dans les trois PNG restent des maquettes; la capture post-build n’a qualifié que l’état sélectionné synthétique.

## Éléments proposés, à distinguer de l’existant

La recherche et les filtres **Tout / Vidéo / Image / Audio** du bac Médias, le libellé **Importer au montage**, le formatage plus lisible des temps et le texte d’aide de l’état vide sont des propositions. Les deux premiers ne sont pas présents dans le panneau actuel. Le libellé **Importer au montage** conserve l’action d’import existante et clarifie sa portée.

L’action d’export unique réutilise la même commande et le même garde-fou que la barre de composition; l’audit du code ne justifie pas de réécrire ses conditions. La capture montre l’état de la commande, mais ne simule ni clic d’export ni rendu.

L’état d’erreur reprend la maquette et le changement source de [`studio-message-center-2026-10-29`](../studio-message-center-2026-10-29/README.md) : pastille d’erreur sur **Contexte actif**, détail sous **Messages du Studio**, sans action de fermeture ou de relance ajoutée ici.

Les icônes de verrouillage, visibilité et son apparaissent atténuées dans la maquette. Cette exploration visuelle ne qualifie pas leurs comportements existants dans le code. Les formes d’onde, fondus, transitions, filtres et préréglages de format restent des pistes de conception; ils ne sont pas ajoutés comme contrôles disponibles.

## Reproduction

`render_mockups.py` régénère les trois PNG à partir des captures de `baseline/` avec Pillow. La police de maquette est Segoe UI; cela ne constitue pas une proposition d’ajout de police au binaire.

Le bundle diagnostique `ca98b9d3cff319b94486cfddb0bf3ad7d79f122e46f11d73b14939792e472bcc` possède des captures post-build à [1920 × 1080](diagnostics-compact-tabs-1920/editing-studio-montage-video.png), [1280 × 820](diagnostics-compact-tabs-1280/editing-studio-montage-video.png) et [980 × 680](diagnostics-compact-tabs-980/editing-studio-montage-video.png). Les deux tailles larges gardent les trois colonnes; à 980, les onglets apparaissent et l’aperçu est immédiatement visible au-dessus de la timeline. Les manifestes indiquent `fixtureRevisionUnchanged: true` et `visualInspectionComplete: true`; `actionParityTested` et `releasePackageTested` restent faux. Le code des boutons est compilé, mais leur clic et le glisser-déposer sur piste n’ont pas été exercés dans l’application. Restent à qualifier les états vides et d’erreur, le survol réel des infobulles, le focus clavier, le dock ouvert et le reflow à 920 et 690 points utiles. Les filtres de médias, la recherche dans le bac, le formatage des valeurs et les autres commandes illustrées dans les maquettes ne sont pas déclarés comme implémentés.
