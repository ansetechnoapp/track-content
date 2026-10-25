# Montage des rushs dans le Studio natif

- [Capture live avant modification](baseline.png) : projet Mirinda, aucun montage, version `3754313c…`, 1280 × 820 points, facteur 1.
- [Maquette avant code UI](proposal.png) : données synthétiques de rush, nouveaux contrôles autorisés par la demande utilisateur.
- [Spécification et comparaison code/capture/maquette](implementation-spec.md).
- `render-proposal.mjs` et `proposal.svg` permettent de reproduire la maquette déterministe.

## Résultat et preuves

- [Timeline du rush source — framebuffer egui](post-build/timeline-source-egui-1280x820.png).
- [Timeline après coupe — première version fonctionnelle, framebuffer egui](review-pass-2/timeline-split-egui-1280x820.png).
- [Mode agrandi — framebuffer egui](post-build/large-preview-egui-1280x820.png), [pixels du lecteur](post-build/large-preview-cdp.png) et [mesures](post-build/large-preview.json).
- [Image du lecteur réel — capture CDP WebView2](post-build/player-source-cdp.png) et [mesure source/arrêt](post-build/preview-source.json).
- [Première passe avec débordement](review-pass-1/timeline-clipped-1280x820.png), conservée comme diagnostic corrigé.

Le binaire `9496a012…` est activé et chargé dans la session normale. Les captures egui excluent les pixels des enfants WebView2/CEF; la capture CDP confirme séparément l’image au curseur. La [mémoire opérationnelle](../../../memory/2026-10-25/studio-native-rush-editing.md) détaille tests, opérations injectées, sauvegardes et limites. La composition de ces surfaces dans une capture globale Windows n’est pas qualifiée. Les données de production et les projets CapCut ne sont pas des fixtures de test.

L’aperçu agrandi passe à 211 × 375 pixels dans ce viewport. Les contrôles ont été testés, puis le montage a été laissé dans la vue timeline normale, à la révision 21 avec le rush entier. La capture agrandie est à la révision 19, avant l’essai de coupe/annulation; le reçu final de la source est à la révision 21.
