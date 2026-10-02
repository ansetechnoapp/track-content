# Comparaison des auditions vocales dans Track Content Desktop

## Contexte

Le 1er octobre 2026, poursuite de la migration native de `/tools`, module `voice` de Track Content Desktop.

## Symptôme observé

Le module Desktop affichait la dernière audition, mais ne permettait pas de comparer plusieurs sorties déjà enregistrées. En outre, tous les lecteurs MCI réutilisaient le même alias Windows, ce qui faisait pointer les commandes de lecture vers la même instance.

## Cause confirmée

`audio_preview.rs` utilisait l’alias fixe `trackcontentdesktopartifactaudio` pour l’ouverture, le positionnement, la lecture et l’arrêt. Le lecteur ne pouvait donc pas adresser séparément plusieurs auditions ouvertes.

## Résolution

- Chaque `AudioPlayer` reçoit maintenant un alias MCI distinct, généré à partir d’un compteur atomique et limité aux caractères alphanumériques.
- Le module voix expose jusqu’à 12 auditions terminées du `projectId` courant, avec sélection de 2 à 4 sorties, lecture groupée, arrêt, fermeture, ouverture individuelle et copie du chemin.
- La préparation relit les artefacts Desktop existants, vérifie leur SHA-256, limite chaque source à 32 Mio, prépare les WAV de façon séquentielle et limite leur taille combinée à 64 Mio. Elle ne lance pas Edge TTS ni aucune autre synthèse.
- En cas d’échec partiel, les lecteurs déjà ouverts sont fermés avant la suppression des WAV temporaires. Une lecture groupée repart du début et s’arrête partout si un lecteur refuse la commande.
- La matrice `native/track-content-desktop/docs/tool-parity.md` décrit le raccord et les contrôles restant à valider.

## Prévention

Chaque instance audio Windows doit employer son propre alias pour les commandes MCI. Les comparatifs réutilisent les reçus terminés du projet courant et contrôlent l’empreinte avant de créer des fichiers temporaires bornés; ils ne régénèrent pas l’audio.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml -- --skip imports_real_project_production_to_a_temporary_desktop_copy_when_configured` : 93 réussis, 0 échec, 1 ignoré; un test opt-in d’import réel a été filtré.
- Les tests couvrent l’unicité et la sûreté des alias, ainsi que le filtrage des reçus d’audition terminés.
- Un test d’import réel lancé antérieurement n’a laissé aucun journal ni code de sortie accessible. Sa base temporaire contient 7 projets, 136 artefacts, 20 opérations et 1 reçu d’import; ces compteurs ne suffisent pas à confirmer toutes ses assertions.

## Limites / risques

La lecture simultanée par MCI n’a pas encore été vérifiée avec un périphérique audio ni inspectée dans la fenêtre egui. Le paquet installable n’a pas été reconstruit après cette modification. La synthèse vocale complète, la modification/synchronisation CapCut, ainsi que les autres modules `/tools` restent à valider ou à raccorder.
