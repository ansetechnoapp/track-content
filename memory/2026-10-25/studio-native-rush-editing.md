# Montage des rushs dans le Studio natif

## Contexte

L’utilisateur demande de découper et modifier ses vidéos dans le Studio natif, avec zoom de timeline, suppression d’extraits et accès commun pour lui et les agents. La tâche concerne le logiciel Rust, pas la route web `/studio`. Le projet courant est `00000012`, « Expérience avec une bouteille Mirinda ».

## Symptômes observés et causes confirmées

- Le code possédait déjà une base de split/delete/trim, mais elle était présentée comme « Texte/Audio », l’inspecteur vidéo était en lecture seule et aucune commande métier de timeline n’était exposée aux agents. Le zoom était limité et la timeline de composition ne permettait pas de naviguer dans la fenêtre agrandie.
- Le premier contrôle à 1280 × 820 avec panneau droit ouvert a révélé des pistes coupées en bas. Les enfants egui pouvaient agrandir la zone d’aperçu malgré un `set_max_height`; le minimum d’aperçu et l’espace des actions dépassaient le budget vertical.
- L’aperçu noir provenait d’abord du CSP du lecteur : PixiJS 8.3.4 exige `unsafe-eval` dans son constructeur WebGL. WebGL2 était disponible, mais l’initialisation échouait avant l’insertion du canvas. Le message précis était perdu derrière un code 0.
- Après cette correction, un second défaut est apparu : `Texture.from(video)` démarrait la vidéo automatiquement; le premier `preview` rendait avant la fin du chargement/seek, sans nouveau rendu à l’arrêt. L’image pouvait donc rester noire et le média avancer malgré un curseur arrêté. Le chemin d’export enregistrait aussi son callback de frame après le seek, trop tard pour certains seeks arrêtés/répétés.

## Résolution

- `editing_studio/timeline_edit.rs` porte les opérations validées : split, trim/keep_range, bornes atomiques, déplacement, suppression simple et suppression d’intervalle sur toutes les pistes avec raccord. Les suffixes reprennent au bon offset source et les fondus audio sont ajustés. Les fichiers sources restent intacts.
- La CLI `editing-studio timeline list/show/create/edit` partage ces opérations et le service de sauvegarde avec contrôle de révision. Le protocole live `studio_timeline` pilote sélection, curseur, zoom et fenêtre visible. Une relecture asynchrone adopte les révisions externes uniquement sans modification locale, sauvegarde ou glisser en cours.
- Le Studio expose « Montage vidéo », import vidéo direct, bornes source éditables, pas d’une image, coupe, suppression avec raccord, zoom numérique, Ctrl+molette, défilement et Annuler/Rétablir. L’aperçu est borné par un rectangle alloué explicitement; les actions reviennent à la ligne et les graduations suivent la largeur disponible.
- Le CSP du lecteur local a été ajusté, les erreurs détaillées sont conservées, l’autoplay de la texture est désactivé. Les previews sont sérialisées/coalescées avec invalidation des requêtes périmées, puis rendu après décodage. Le callback de frame d’export est posé avant le seek; une image déjà décodée est réutilisée pour le même timecode.
- La règle propriétaire [Éditeur et ressources](../agents/03-video-capcut-medias.md#éditeur-et-ressources) tient compte du choix explicite du Studio natif. Le contrat CapCut demeure distinct.

## Validation

- Suite Rust : 494 réussis, 0 échec, 2 ignorés avant les derniers correctifs du lecteur; puis 5 tests ciblés du lecteur réussis, dont les deux nouveaux contrôles CSP/message. Les 9 tests de contexte du helper agent passent. Syntaxe JS et diff ciblé vérifiés.
- Revue indépendante du domaine : le premier ripple bloquait une musique continue; il a été remplacé par un vrai retrait global d’intervalle, avec tests musique, bords audio et texte traversant/contenu.
- Essais dans l’application normale : split CLI et offset source, refus de révision périmée, Ctrl+B, Ctrl+Z/Ctrl+Y, Suppr, saisie Durée=2.000 s puis application/annulation, boutons zoom/Ajuster, défilement et ripple CLI. Les états ont été relus par les services après sauvegarde. [Reçu des essais](../../work/studio-rush-editing/live-context.json).
- Sondes GPU dans un conteneur temporaire : scrubs rapides 10→19 s, image non noire et arrêtée; seeks de rendu à 19 s et 19,033333 s répétés; lecture qui avance puis pause. Le conteneur/factory ont été nettoyés sans modifier la composition enregistrée.
- Binaire final chargé : bundle de développement avec diagnostics `9496a012db7ac441f5713279ea4be23ff8b71a01ecf01dd578b24b337ba88bac`, raccourci activé, session `a4a71b3a-a747-4a47-8203-588c6e87c0c8`. Dans ce binaire, le lecteur normal présente 17,300 s, reste en pause après une seconde et rend 393 774 pixels non sombres sur le canvas 576 × 1024. [Reçu de l’aperçu](../../work/studio-rush-editing/preview-ready-released.json).
- Le montage « Montage des rushs » (`cf1e439b-6c9c-4f64-81d3-66bff70a1419`) est laissé ouvert au projet exact. Les essais sont terminés et la révision 21 contient le rush source entier, prêt à être monté. Les coupes CapCut antérieures ne sont pas migrées automatiquement dans cette composition.
- La revue visuelle a relevé un aperçu portrait trop petit. Le mode Agrandir/Réduire et Retour au montage donne une vue 211 × 375 pixels au rush, avec pas d’une image, timecode, coupe, Annuler et lecture. Ces contrôles ont été actionnés; le pas mène à 17,333333 s, la coupe puis son annulation rétablissent le rush entier, et le retour est confirmé par le lecteur revenu à 57 × 101 pixels. La révision finale est 21.
- La [fiche visuelle](../../design/native-desktop-mockups/studio-rush-editing-2026-10-25/README.md) distingue capture live initiale, maquette synthétique, première passe coupée et captures du binaire final. Les pixels egui et ceux du lecteur WebView2 sont capturés séparément.
- L’audit final du registre rapporte `État: synchronisé` : 12 dossiers, 12 identités Desktop/D1 et 11 brouillons CapCut liés.

## Prévention

Les contrats de commande restent dans [AGENT-SCRIPTS.md](../../native/track-content-desktop/AGENT-SCRIPTS.md) et [le protocole live](../../native/track-content-desktop/docs/agent-first/live-control.md). Pour une timeline éditable, vérifier ensemble offset source, révision, adoption externe, aperçu réellement arrêté et accès aux actions dans le viewport utilisé. Un rendu avant décodage ou une simple compilation ne prouve pas l’image affichée.

## Limites et incidents de validation

Les contrôles visuels couvrent le viewport 1280 × 820 points à facteur 1 avec panneau droit ouvert. Les entrées ont été injectées dans les contrôles natifs; DPI dynamique, plusieurs moniteurs et formats vidéo supplémentaires ne sont pas qualifiés. L’import existant reste limité au MP4 H.264 avec audio AAC. Aucun export MP4 complet de production n’a été relancé.

Le banc de diagnostic synthétique a produit son PNG, puis n’a pas finalisé son reçu; le processus Node identifié a été arrêté. Cette capture n’est pas déclarée comme un test terminé réussi. Une tentative de capture globale par `CopyFromScreen` mélangeait Codex et les surfaces enfants : elle est non qualifiée et n’est pas utilisée comme preuve visuelle du Studio. La validation finale repose sur le framebuffer de la vraie session, le lecteur CDP et les reçus métier.
