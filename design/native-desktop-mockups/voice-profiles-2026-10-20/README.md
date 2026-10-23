# Deux profils de voix enregistrée — 20 octobre 2026

## État

Maquette et fiche d’implémentation préparées avant la modification de l’écran. Le travail demandé est de produire les deux profils déjà validés à partir d’une seule prise, sans réglages techniques à manipuler.

## Comparaison visuelle

- [Écran actuel, état de diagnostic vide](baseline-projectless-1280x1000.png) — capture synthétique à 1 280 × 1 000 du build diagnostique existant; aucune donnée de projet n’y figure.
- [Proposition sans fichier sélectionné](proposal-empty.png) — garde le contexte Desktop et le centre de validation actuels, puis met l’action de création des deux profils en évidence.
- [Proposition après traitement](proposal-results-synthetic.png) — noms, chemins et résultats fictifs, signalés dans l’image comme exemple synthétique.
- [Source HTML de la maquette](mockup.html).
- [Spécification d’implémentation](implementation-spec.md).

La capture directe de la fenêtre ouverte contenait le contexte d’un projet et une narration en attente de décision. Cette narration n’a été ni validée ni écartée; la capture privée n’est pas archivée. La maquette a été construite à partir de l’écran vide du build diagnostique et comparée aux contrôles correspondants dans `voice_ui.rs`. Les libellés visibles du contexte, du centre de validation, de l’import audio et du début de la zone TTS correspondent au code actuel. Le panneau TTS complet et un résultat traité ne sont pas visibles dans l’état de référence.

## Revue visuelle

La carte de profils conserve le flux existant au lieu de remplacer les commandes de validation et de synthèse. Les deux choix validés sont présélectionnés. La source reste intacte, l’utilisateur choisit seulement le fichier et, facultativement, le dossier de sortie. Les chemins libres et le non-remplacement sont vérifiés avant la préparation du script. Le panneau de nettoyage seul reste accessible sous **outil avancé**; la synthèse Edge TTS reste plus bas dans l’écran.

La maquette est une référence de conception, pas une capture de l’implémentation. Le build diagnostique utilise un exécutable antérieur au code source actuel; son verrou Cargo est détenu par l’application déjà ouverte. Aucun contrôle visuel post-build ne peut donc être revendiqué avant la prochaine compilation et capture natives.
