# Fusion de l’en-tête du Studio avec la barre de vue

**Statut : proposition implémentée et revue dans l’application native.** La rangée d’actions commune du Studio est fusionnée à la barre contextuelle des vues **Montage vidéo**, **Timeline** et **Texte & audio** sous Windows. La navigation entre les vues reste distincte.

## Demande et proposition

Dans les captures fournies, le cadre rouge repère le titre du projet et les actions communes du Studio; le cadre jaune repère la barre de la vue active. Ces couleurs sont des annotations, pas des consignes produit.

La proposition garde les onglets **Montage vidéo / Timeline / Texte & audio** sur leur rangée. Dans la barre fusionnée, le projet et le contexte de la vue restent à gauche, les commandes propres à la vue au centre, et le contrôle d’affichage, **Importer des médias**, **Bibliothèque** et **Exporter la timeline** à droite. La maquette large conserve une rangée; la disposition compacte ajoute une rangée d’actions sans retirer les libellés.

### Maquettes

![Proposition large pour Timeline et Texte & audio](wide-proposal.png)

![Variante compacte pour Timeline](compact-timeline-proposal.png)

![Variante compacte pour Texte & audio](compact-text-audio-proposal.png)

## Résultat dans le build

La navigation reste séparée de la barre contextuelle fusionnée. À **1920 × 1032**, les commandes tiennent sur une ligne dans Timeline et Texte & audio. À **1280 × 820**, la barre s’adapte sur deux rangées : titre et commandes locales en haut, actions communes en dessous. Avec le dock ouvert à 1280, les actions communes restent ensemble sur une ligne; les états locaux peuvent prendre une ligne supplémentaire sans être tronqués.

Le bouton **Exporter la timeline** utilise la même action dans les vues concernées. Il est disponible lorsqu’une composition vidéo, image ou texte peut être rendue et qu’aucune modification, sauvegarde, opération de chargement ou import n’est en attente. Pendant un rendu, il devient **Annuler le rendu**. Le statut de rendu reste visible dans la barre locale.

### Captures natives post-build

**1280 × 820, dock ouvert — Timeline**

![Timeline compact avec dock ouvert](postbuild-timeline-1280-dock.png)

**1280 × 820, dock ouvert — Texte & audio**

![Texte & audio compact avec dock ouvert](postbuild-text-audio-1280-dock.png)

Les autres captures : [Timeline, 1280 sans dock](postbuild-timeline-1280.png), [Texte & audio, 1280 sans dock](postbuild-text-audio-1280.png), [Timeline, 1920](postbuild-timeline-1920.png), [Texte & audio, 1920](postbuild-text-audio-1920.png).

La revue visuelle indépendante confirme que les libellés et contrôles restent lisibles dans les états capturés, sans chevauchement visible. Les captures egui ne comprennent pas les pixels de la page embarquée CEF : l’aperçu vidéo n’y apparaît pas et le message affiché dans le dock Navigateur n’évalue pas le rendu de cette barre.

## Implémentation et preuve

Les vues réutilisent une seule barre d’actions contextuelle et masquent la rangée d’actions générale du Studio dans les vues concernées. La hauteur de la rangée d’actions s’ajuste automatiquement en disposition compacte; les libellés ne se replient pas individuellement. Le mode large est utilisé au-dessus de 1800 points egui.

- [Barre commune](../../../native/track-content-desktop/src/app/editing_studio_ui.rs)
- [Sélection des vues et visibilité de l’en-tête](../../../native/track-content-desktop/src/app/editing_studio_editor_ui.rs)
- [Barre Timeline](../../../native/track-content-desktop/src/app/editing_studio_composition_ui.rs)
- [Barre Texte & audio](../../../native/track-content-desktop/src/app/editing_studio_text_audio_ui.rs)
- [Référence UI/UX](../../../native/track-content-desktop/docs/interface-ui-ux-reference.md)

Build natif Windows réussi pour le bundle `2d350354d68c64fc05d608bf202e53b468db1cc77cf7610bbd2824a74428eb2b`. SHA-256 de l’exécutable : `3b14dd60bf388502882a2b579d093487b6b02cb5fbb88f2c6146a83c5161d8b7`. Le build a émis 63 avertissements Rust. Aucun test automatisé n’a été lancé.

## Limites de qualification

Les captures valident visuellement les largeurs 1280 et 1920, avec dock ouvert à 1280 pour les deux vues examinées. Les états en cours d’export, erreur, focus clavier, import actif et les largeurs utiles de 920 et 690 points n’ont pas été exercés. Le seuil exact de 1800 points n’a pas fait l’objet d’une capture; les libellés très longs ou dynamiques peuvent demander un ajustement ultérieur.

## Sources éditables

- [Maquette large SVG](wide-proposal.svg) · [PNG](wide-proposal.png)
- [Maquette compacte Timeline SVG](compact-timeline-proposal.svg) · [PNG](compact-timeline-proposal.png)
- [Maquette compacte Texte & audio SVG](compact-text-audio-proposal.svg) · [PNG](compact-text-audio-proposal.png)

## Navigation dans la rangée principale — suite du 29 octobre 2026

La demande illustrée par la capture utilisateur réunit le titre du projet, les onglets de vue, le sélecteur de montage, l’état de sauvegarde et les actions communes sur la même ligne en largeur suffisante. Cette suite reprend le sélecteur de composition existant comme menu fonctionnel dans le bandeau et le retire du panneau Montage afin qu’il n’apparaisse qu’une fois. En compact, le projet et les onglets restent en haut; le sélecteur et les actions passent juste dessous.

Cette réalisation remplace la phrase ci-dessus selon laquelle la navigation restait séparée. La [fiche détaillée, les maquettes corrigées et les captures natives post-build](navigation-inline/README.md) montrent les rangées large et compacte. Le seuil d’une ligne est de 1440 points utiles pour Montage vidéo; les autres vues composées gardent leurs seuils existants.
