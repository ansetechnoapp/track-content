# Voix Google Gemini dans l’atelier Audio — spécification de maquette

## Implémentation courante — 11 novembre 2026

Le parcours a depuis été intégré dans le code de **Studio de montage → Audio → Sources**. Le bouton **Générer avec Google Gemini** ouvre une modale dédiée et conserve Microsoft Edge TTS comme parcours distinct. La version intégrée demande une clé dans aucun champ : elle utilise `GEMINI_API_KEY` (processus, puis variable utilisateur Windows). Gemini détecte la langue à partir du texte, contrairement au menu de locale Cloud montré dans les captures utilisateur.

La modale propose un essai limité aux 1 500 premiers caractères, Kore par défaut, deux modèles Gemini 3.8 TTS et une consigne de style anglaise. L’essai et la narration complète exigent chacun une écoute et une validation distinctes. L’insertion vérifie le projet, la composition, la signature de texte/options, le but du WAV et son empreinte; elle ne se fait que sur une piste **Voix/Voice** unique et déverrouillée.

Le parcours utilise Gemini Developer / AI Studio; il n’envoie pas la requête au service Cloud Text-to-Speech de la démo. Le texte d’avertissement et le clic de génération indiquent l’envoi à Google et les conditions d’utilisation du free tier. Une synthèse API réelle par runner a été écoutée et validée par l’utilisateur. L’appel API depuis cette modale et son import dans le Studio restent à vérifier avec interaction native.

Le build diagnostique courant est SHA-256 `6eb928098e0e4f75c714ebd2d1a1fb8d33fbf223ec703e8a2333f0a8fbef02a9`. Les captures de la modale utilisent une fixture synthétique isolée : [large, 1280 × 820](postbuild-verified-wide/editing-studio-audio.png) (SHA-256 `99a1a3664c4a8e800c7aaa6372519d8c8b5a12ef31247467cfe7cb8a514756de`) et [compacte, 980 × 780](postbuild-verified-compact/editing-studio-audio-compact.png) (SHA-256 `0bb05c4eac2f6b84445b018efb97c65ef09ea10fa2ba786dd97677a313bc64b`). Les deux images ont été inspectées visuellement; les manifestes marquent cette inspection et la révision fixture inchangée, sans plan agent. Aucune interaction, approbation humaine, parité d’action ou build Release n’est testée.

Les propriétaires et validations sont consignés dans la [référence UI/UX](../../../native/track-content-desktop/docs/interface-ui-ux-reference.md#studio-audio--génération-google-gemini), le [relevé d’accès](../../../memory/2026-11-11/google-tts-access-audit.md) et le [skill Google Gemini TTS](../../../.agents/skills/google-gemini-tts/SKILL.md).

## Statut de la maquette d'origine

Cette proposition de design a précédé l’implémentation. Les images ci-dessous sont des compositions déterministes faites avec [`render.ps1`](render.ps1), à partir de captures synthétiques du Studio. Elles ne montrent pas l’exécution de la modale actuelle et ne prouvent pas une action native.

Les cinq états larges partent de [`baseline/editing-studio-audio.png`](baseline/editing-studio-audio.png), capture diagnostique 1280 × 820, fixture vide synthétique, SHA-256 `ffa66ab4a4b1f19cd621f13c1874ec4415b2032a07739928eb9b5070b6ffcfdf`; le manifeste est [`baseline/snapshots.json`](baseline/snapshots.json). Le binaire de diagnostic provient du bundle `083db50df037d59259eaf886a54ee1cf80b2075d0f6b70d65a12da7db23fea78`, SHA-256 de l’exécutable `994ac3aff14af3d164d4206276cf785154ce2e45257f0d8eba1847622095e30c`. La fixture est synthétique et ne représente pas la fenêtre utilisateur. Le fond compact provient d’une fixture 980 × 780 du bundle `1d61cbd7be704627db069904c811d3199cde7cb779c35ef6e5b7d0e56fdc1f26`, antérieure à la suppression du bandeau global dans le Studio le 11 novembre. Il sert uniquement à vérifier l’encombrement; le shell compact actuel reste à recapturer.

## Tâche et proposition

Depuis **Studio de montage → Audio → Sources**, lancer explicitement Google, saisir le texte, générer un essai, l’écouter, puis valider séparément l’essai et la narration complète avant l’insertion. Le bouton **Générer une voix TTS** conserve Edge. Le bouton proposé **Générer avec Google Gemini** ouvre un parcours distinct, sans bascule automatique depuis Edge.

Le parcours vise l’API Gemini Developer / AI Studio en free tier. Il ne vise pas l’API Cloud Text-to-Speech, qui demande une facturation, ni la page de démonstration pilotée en CEF. Le statut ne doit jamais confondre « clé trouvée » avec « accès éprouvé » : seul un essai connecté reçu comme WAV valide démontre l’accès à ce moment-là. Le modèle, la voix disponible, le quota et les conditions du service restent à vérifier au moment de l’usage; les noms visibles dans les images sont des exemples de fixture.

L’interface prévient, avant l’envoi, que le texte est transmis à Google et que les données du free tier peuvent être utilisées pour améliorer les produits, avec relecture humaine possible. Une confirmation explicite est requise pour l’envoi de chaque nouveau texte. Si le texte est un script client non publié, recueillir l’accord après cet avertissement. Ne jamais afficher, enregistrer dans les réglages, ni journaliser la clé. En l’absence de contrat de stockage secret natif vérifié, ne pas ajouter un champ de clé dans cette modale.

## États déterministes

| Image | État représenté | Contrat d’action |
|---|---|---|
| [`states/01-attente-essai.png`](states/01-attente-essai.png) | Demande d’essai en cours | Les champs sont figés; l’essai seul est envoyé. Cette opération ne crée ni clip ni insertion. L’état est associé à une requête précise. |
| [`states/02-erreur-essai.png`](states/02-erreur-essai.png) | Service indisponible, erreur d’accès ou WAV invalide | Garder texte et réglages; n’afficher aucun résultat prêt. **Réessayer le test** relance une action explicite et peut consommer du quota. Si un paiement est demandé, arrêter; aucun repli Cloud ou Edge automatique. |
| [`states/03-essai-pret.png`](states/03-essai-pret.png) | WAV de test reçu et fin d’écoute atteinte | L’utilisateur peut valider l’essai; le test n’est jamais insérable. Après validation, il déverrouille la génération complète avec la même signature texte/voix/style/modèle. |
| [`states/04-narration-prete.png`](states/04-narration-prete.png) | WAV complet reçu, pas encore écouté/validé | L’écoute complète et l’approbation explicite sont requises. **Insérer dans la timeline** reste désactivé dans cet état. |
| [`states/05-insertion-confirmee.png`](states/05-insertion-confirmee.png) | Confirmation après import | Le WAV devient un clip sur la piste **Voix**, à la position de lecture au moment de l’insertion. Le message confirme le résultat; aucune durée ou position de cette fixture n’est une donnée réelle. |
| [`states/06-narration-prete-compact.png`](states/06-narration-prete-compact.png) | Vérification de densité à 980 × 780 | Le contenu se replie/défilerait dans la zone de formulaire; titre et pied d’action restent accessibles. Source shell antérieure, donc image indicative et non qualifiée. |

Les libellés `00:04`, `00:18`, le texte de démonstration et `Kore` sont des données de maquette. Les sorties et durées réelles doivent provenir du fichier reçu, jamais de valeurs dessinées ou déduites.

## Mapping UI → comportement

| Contrôle / retour | Action attendue |
|---|---|
| **Générer avec Google Gemini** | Ouvre le formulaire Gemini distinct de la modale Edge. Garde le projet et la composition actifs comme contexte. |
| **Texte de narration**, **Extrait d’essai**, **Voix**, **Consigne de style**, modèle | Gardent le texte complet et l’extrait séparés. Le style est saisi en anglais. Les options de voix/modèle doivent correspondre à la capacité actuellement qualifiée; ne pas reprendre le catalogue Edge ou inventer une disponibilité. |
| **Précontrôle / dry run** | Utilise `audio.gemini-tts` avec `dryRun=true` pour compter les morceaux sans réseau. Il ne valide ni la clé, ni le modèle, ni le quota, ni la gratuité effective. Ne pas appeler cet état « Connecté ». |
| **Tester la voix** | Après l’avertissement et l’accord requis, passe l’extrait court et les options à `audio.gemini-tts`; stocke le WAV temporaire et son reçu pour cette requête. Une génération réussie constitue aussi le premier essai d’accès; aucune requête de ping silencieuse. |
| **Valider l’essai** | Activé seulement après lecture naturelle jusqu’à la fin. Lie l’approbation au projet, texte/extrait, voix, modèle et style. Toute modification de ces valeurs invalide résultat et approbation. |
| **Générer la narration** | Utilise le texte complet, après validation de l’essai; affiche l’attente et l’erreur au même endroit, préserve la saisie et associe résultat/reçu au même projet et à l’identifiant de requête. |
| **Valider la narration** | Activé seulement après lecture complète et approbation dans le projet courant. Un résultat `audition` ne peut jamais passer la garde d’insertion. |
| **Insérer dans la timeline** | Revalide projet, composition, requête, empreinte/texte et résultat `narration`; exige une piste **Voix/Voice** existante et déverrouillée. Utilise l’import officiel `import_composition_asset`, puis ajoute le WAV à la tête de lecture sur la piste Voix. En cas d’échec, ne publie aucun clip et garde le résultat pour correction/reprise. |
| **Fermer / Échap** | Ferme la fenêtre dans les états stables sans effacer texte ni WAV prêt. Pendant une opération, le comportement d’annulation doit suivre le gestionnaire d’opérations; ne pas supprimer le résultat ou prétendre qu’une requête réseau a été annulée avant confirmation. |

## Contrat technique documenté avant implémentation

- Le point d’entrée du moteur est `audio.gemini-tts` dans `tools/agent-script-registry.mjs`; il exige `input`, `output`, `voice`, `authorization`, et accepte `model`, `style`, `maxCharsPerChunk` et `dryRun`. `tools/gemini-tts-runner.mjs` lit `GEMINI_API_KEY`, produit un WAV autonome 24 kHz, et n’émet aucun repère mot à mot.
- `dryRun` ne fait qu’estimer le découpage. Le runner actuel n’expose pas le parcours natif complet « essai approuvé → narration → écoute approuvée → import » ni les états/reçus adaptés à la modale; l’adaptateur et les gardes d’interface restent à concevoir.
- Ne pas réutiliser `audio.tts-generate`, la modale Edge, ses profils, réglages vocaux, reçus ou timecodes. Gemini ne fournit pas de repères mot à mot; ne pas fabriquer de synchronisation.
- Le propriétaire d’insertion Edge actuel (`editing_studio_ui.rs::insert_audio_tts_into_timeline`) vérifie déjà projet/composition, le but narration, la piste Voix non verrouillée, importe via `import_composition_asset`, puis insère à la tête de lecture. Une intégration Gemini doit conserver ces invariants dans son propre adaptateur et ne pas écrire directement dans SQLite.
- États de connexion recommandés : **Non configuré**, **Clé trouvée · accès non vérifié**, **Accès vérifié** (après vraie réponse WAV valide), ou erreur précise. La clé n’est jamais montrée. Les retours de quota/refus ne sont pas une preuve qu’une facturation a été activée; arrêter si le service exige un paiement.

## Sources examinées et limites

Faits confrontés à `native/track-content-desktop/src/app/editing_studio_audio_ui/tts_generation.rs`, `native/track-content-desktop/src/app/editing_studio_ui.rs::insert_audio_tts_into_timeline`, `tools/agent-script-registry.mjs`, `tools/gemini-tts-runner.mjs`, `memory/2026-11-11/google-tts-access-audit.md` et `.agents/skills/google-gemini-tts/SKILL.md`. La palette reprend les valeurs de `editing_studio_theme.rs` (surface `#1B1B1F`, champ `#16161A`, séparateur `#2C2C34`, accent `#00C1CD`, texte `#E4E8E8`).

L’inspection des PNG de maquette d’origine prouve la fidélité du fond choisi et le contrat documenté, pas la lisibilité à DPI différents, le focus/clavier ou une action native. Pour l’état actuel, consulter les captures post-build synthétiques et leurs limites dans la section **Implémentation courante** ci-dessus.
