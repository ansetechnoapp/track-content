# Module Comparaison natif — 1 octobre 2026

## Contexte

- Migration de `/tools?tool=comparison` vers Track Content Desktop, étape native du cahier des charges global.
- Le domaine web `app/domain/video-comparison.ts` contient quatre modèles, le profil CapCut historique, une fiche comparative complète et la timeline `full-sources-aligned-v1`.
- Le contexte opérationnel A/B des 7–9 septembre impose des curseurs source indépendants et conserve le premier passage A[0–3], B[0–3], puis A[3–6] et B[3–6].

## Symptôme observé

- Le catalogue natif listait Comparaison, mais l’écran restait auparavant un inventaire sans éditeur ni commande agent.
- La timeline source variable doit conserver chaque portion visible, terminer avec un bloc partiel quand nécessaire et rester contiguë à l’écran.

## Cause confirmée

- Il n’existait pas de modèle Rust pour les champs `comparison`, de calcul natif des timelines, de sauvegarde versionnée ou de résultat par projet.

## Résolution

- Ajout de `native/track-content-desktop/src/comparison.rs` avec le modèle sérialisé compatible avec les champs web, y compris la conservation des extensions inconnues.
- Les sources neuves sont vides par défaut; aucun chemin d’exemple machine n’est injecté.
- L’egui édite les sources et leurs métadonnées, les données comparatives, textes, audio, intro motion, dimensions, paramètres CapCut et segments manuels. Les médias sélectionnés restent référencés à leur emplacement.
- La vue permet de choisir explicitement le plan manuel, modifier départ/fin, disposition parmi les cinq valeurs, offsets A/B, texte et note CapCut par segment, puis ajouter ou retirer un segment. L’ajout couvre jusqu’à trois secondes encore disponibles et décale le bloc final; le précontrôle bloque trous, sauts, omission de matière et dépassement de source.
- Des sélecteurs de fichiers Windows choisissent les deux vidéos, l’audio et l’intro motion. Un changement de fichier efface les métadonnées de l’ancien média; les fichiers sélectionnés peuvent être ouverts dans leur application Windows associée.
- L’inspection FFprobe commune au worker est réutilisée en arrière-plan pour A, B, l’audio et l’intro. Elle limite l’attente à 30 secondes et la sortie à 1 Mio, extrait durée/dimensions/cadence/conteneur/codecs, refuse une entrée sans type de piste attendu et ignore tout résultat arrivé après un changement de projet ou de chemin.
- Chaque inspection lancée depuis la GUI crée une opération par projet, y compris en cas d’échec; les détails FFprobe sont conservés dans la fiche Comparaison et affichés sous les sélecteurs. La CLI `comparison inspect` utilise un contrat v1 fermé en lecture seule.
- Après FFprobe, la GUI et la CLI calculent le SHA-256 du fichier en blocs, sans charger le média en mémoire. La GUI affiche l’avancement, laisse annuler l’empreinte et conserve la taille, l’empreinte et les mesures dans la fiche ou la sortie JSON; l’opération GUI contient aussi ces résultats.
- Les sélecteurs proposent une importation gérée dans `Desktop/comparison-media/<empreinte-projet>/`. La copie calcule SHA-256 en flux, vérifie l’espace disque, ne touche pas à la source, se dédoublonne par empreinte, peut être annulée et supprime le fichier temporaire incomplet. FFprobe confirme le type de piste avant d’attacher le fichier à la fiche; l’opération d’import est inscrite dans SQLite.
- Le smoke CLI initial a reproduit un débordement de pile Windows : le tampon fixe de 1 Mio vivait sur la pile du thread principal. Le tampon a été déplacé sur le tas; le même appel inspecte maintenant le MP4 de démonstration et renvoie ses métadonnées, son empreinte et sa taille.
- Les quatre modèles ont un calcul déterministe; les sources A/B avancent seulement lorsqu’elles sont visibles. Les restes partiels sont gardés.
- La sauvegarde compare la révision chargée et écrit la fiche dans une nouvelle révision de projet avec une opération SQLite. L’export produit `manifest.json` et `plan.md`, calcule leurs SHA-256, puis inscrit les artefacts et l’opération par projet. Un export sur révision périmée échoue avant la création du résultat.
- Ajout des commandes fermées `comparison inspect`, `comparison validate` et `comparison export`, de leurs schémas v1, du catalogue des commandes et de leur documentation native.
- Le précontrôle vérifie fichiers locaux présents/lisibles, durées, dimensions/cadences, textes actifs, paramètres audio et intro activés, prix, contiguïté et offsets/couverture A/B. Il bloque les dispositions de rôles incompatibles avec A en haut/B en bas.
- Aucune écriture dans CapCut n’a été ajoutée à cette tranche.

## Prévention

- Garder `comparisonTemplateId` séparé de `capcutTimelineProfile` et préserver la timeline d’un modèle `custom`.
- Ne jamais faire avancer une source pendant un plan qui ne l’affiche pas.
- Avant export, exiger la révision courante et refuser les offsets avec saut ou dépassement de durée.
- Garder les fiches et artefacts sous le `projectId` actif; ne pas effacer les artefacts précédents lors d’une édition.
- Consulter les sources locales sans les recopier ni réécrire un brouillon CapCut lors du précontrôle.
- Ne pas réutiliser durée, dimensions ou empreinte d’un média précédent après un changement de chemin.

## Validation

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 60 réussis, 0 échec.
- Les tests couvrent l’import géré (source intacte, copie et SHA-256 concordants, dédoublonnage, annulation/nettoyage), la CLI d’inspection fermée, le calcul de cadences FFprobe usuelles, SHA-256 en flux (valeur connue, progression et annulation), la conservation des champs de mesure dans la fiche web, les quatre modèles, la couverture à durées variables, l’extrémité partielle, les trous, sauts, omissions et dépassements de timeline, la continuité de curseur, le refus d’une révision périmée, les empreintes des deux artefacts et la conservation des champs web inconnus. La suite Rust complète a passé à 102 réussis, 0 échec et 1 ignoré.
- Les schémas `comparison-request.v1.schema.json` et `comparison-inspect-request.v1.schema.json` ont été parsés avec Node.
- Les sélecteurs utilisent `rfd` 0.17.2, épinglé dans Cargo; la compilation et la suite Rust complètes réussissent sur Windows.
- `cargo run --manifest-path native/track-content-desktop/Cargo.toml -- comparison inspect <requête-temporaire>` sur `public/demos/stickman-mocap-5s.mp4` : succès après correction, 5,87 Mio lus, durée 5 s, 1080×1920, 30 i/s, H.264 et résultat SHA-256 v1; la progression sort sur stderr et le JSON reste sur stdout.
- `git diff --check` réussit; Git n’affiche que ses avertissements habituels de conversion LF/CRLF.

## Limites / risques

- Aucun aperçu image ou lecture média intégrés n’est encore raccordé; FFprobe fournit les seules mesures techniques automatiques.
- L’import géré copie les fichiers sélectionnés dans Desktop; les sources restent aussi sélectionnables par référence à leur chemin d’origine.
- Le module ne recherche pas encore le registre média/les assets du brouillon CapCut actif.
- Création, sauvegarde-miroir et insertion append-only dans une copie CapCut attendent leur adaptateur avec contrôles de titre, fermeture de CapCut, sauvegardes et vérification des miroirs.
- Pas de validation manuelle de l’écran Windows ni d’essai d’installation isolée.
- `rustfmt` est absent du toolchain installé; aucune dépendance de toolchain n’a été ajoutée.
