# Projet 00000002 — import D1 appliqué et étape audio — 6 octobre 2026

## Contexte

Reprise du montage « La discipline bat la motivation » après autorisation de l’utilisateur d’appliquer l’import D1 global. Le code CLI courant du logiciel Track Content Desktop et le profil partagé ont été utilisés.

## Symptôme observé

Avant l’import, la projection des identités était synchronisée mais `projects show` indiquait `native_business_available: false`. L’aperçu D1 présentait sept projets à importer, dix révisions historiques, sept liaisons sûres, zéro conflit et zéro liaison bloquée.

Après l’import D1, un aperçu Dossiers global a été produit. L’application s’est arrêtée avec le message : « L’import de dossiers dans le registre canonique est désactivé; les dossiers doivent être écrits par le gestionnaire de projets partagé. » Aucun fichier source n’a été copié.

## Cause confirmée

`DossierStore::discover()` ouvre directement la racine canonique `project/` et marque la source comme canonique. `DossierStore::apply_import_inner()` refuse cette source avant toute écriture. La copie documentaire serait une seconde projection évitable des dossiers; les lectures `dossiers list/show` utilisent déjà le registre source.

Les consignes du plan projet et le catalogue CLI décrivaient encore l’ancien import documentaire après l’import D1. Cette étape n’est pas applicable au registre canonique actuel.

## Résolution

- Import D1 appliqué depuis l’aperçu vérifié, empreinte source `35d21077bf66630889b950f53867faaceab4aa84495d6b757d8b06d7f787c224` : `projects_imported: 7`, `revisions_added: 10`, `history_revisions_added: 10`, `links_added: 7`, `conflicts_preserved: 0`, `blocked_links: 0`, `idempotent_replay: false`.
- `projects show projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952` confirme le titre `La discipline bat la motivation`, le `draftId` exact, `link_status: verified`, `native_business_available: true` et `synchronization.verified: true`.
- L’aperçu Dossiers (lecture seule) a recensé 7 projets, 298 fichiers, 117 artefacts, 22 artefacts hérités, 17 exécutions héritées, 82 historiques non liés, 2 208 551 355 octets et zéro divergence. L’application a été refusée; aucune donnée Desktop supplémentaire n’a été écrite.
- Le plan du projet, le guide `AGENT-SCRIPTS.md`, le guide CLI natif, le catalogue des outils et l’aide CLI ont été corrigés pour indiquer que les documents sont lus depuis le registre canonique et qu’aucune copie documentaire distincte n’est à appliquer.
- Edge TTS répond `ready`. Le plan `audio.voice-audition` est prêt pour deux extraits et trois voix françaises, profil `natural`, mais requiert une approbation Desktop à usage unique. Aucun texte n’a été transmis et aucun audio n’a été généré.

## Prévention

- Après une application D1, vérifier le rapport d’import puis `projects show` et l’audit du registre.
- Ne pas lancer une copie des dossiers canoniques après D1 : `DossierStore` les lit directement et protège leur unicité.
- Avant une génération audio, vérifier la santé Edge TTS et le plan du script; l’approbation Desktop reste nécessaire et précède l’envoi du texte.
- Après l’audition, faire écouter et valider l’audio par l’utilisateur avant la narration complète, le minutage ou les visuels.

## Validation

- Import D1 : rapport JSON réussi, sept projets ajoutés, dix révisions et sept liaisons.
- Projet `00000002` : liaison CapCut exacte et synchronisation vérifiées; `native_business_available: true`.
- Audit du registre canonique : état synchronisé, sept dossiers, sept identités Desktop, sept projets Studio/D1 et six brouillons CapCut liés.
- Santé Edge TTS : prête; plan du run : `requires_human_approval: true`.
- Aucune piste CapCut n’a été modifiée; aucun audio, image ou rendu vidéo n’a été produit.

## Limites

Les captures de la fenêtre Desktop fournies ensuite par l’utilisateur montrent `Nettoyage voix off` ouvert sur le bon projet, le mode `Audition courte`, un champ de texte vide, et `Accueil agents` / `Opérations et résultats` à zéro exécution et zéro artefact. Le plan `scripts plan` du CLI n’est donc pas un run en attente et n’a produit aucun fichier à écouter. Mon précédent message qui parlait d’une approbation d’audition déjà en attente était inexact.

## Mise à jour — parcours réel de l’audition dans Desktop

- **Cause confirmée :** `scripts plan` affiche les commandes et la garde d’approbation, mais ne crée pas une exécution persistée. La fenêtre Desktop n’avait donc rien à afficher ni à faire écouter. Le module natif `Nettoyage voix off` est le bon écran pour la génération et la sélection liées à la narration.
- **Résolution / consigne :** dans `Audition courte`, remplir le champ, choisir langue, voix et profil; utiliser `Préparer l’audition et le précontrôle`, lancer le précontrôle de `audio.tts-preflight`, puis passer à `audio.tts-generate` et confirmer explicitement. La sortie apparaît plus bas sous `Audition à écouter avant la narration complète`; `Ouvrir l’audition avec le lecteur associé` lit le MP3 et `J’ai écouté et je valide cette audition` enregistre le choix. Pour comparer plusieurs rendus : même texte et réglages, voix différente; cocher les candidats sous `Historique et comparaison simultanée`, préparer le comparatif puis `Tout écouter en même temps`.
- **Validation :** le parcours a été confirmé par lecture des gestionnaires UI dans `native/track-content-desktop/src/app.rs` et comparé aux captures. Aucun texte n’a été envoyé et aucune génération supplémentaire n’a été lancée.
- **Prévention :** distinguer un plan CLI (`scripts plan`, non persistant) d’un run Desktop approuvable ou terminé; ne dire qu’un fichier est prêt à écouter qu’après une opération réussie et un artefact audio présent.

## Mise à jour — espace de validation partagé — 6 octobre 2026

Les lignes précédentes consignent ce que montrait la capture à ce moment-là, mais leur consigne « le parcours réel commence dans Nettoyage voix off » est désormais obsolète et ne doit plus être suivie pour l’audition du projet 00000002. L’agent a généré six MP3 avec `audio.voice-audition`; les résultats sont maintenant liés à `owner_key=local-dev-user` et apparaissent dans **Outils web → Vue d’ensemble → À écouter et valider**. L’agent attend le choix enregistré dans ce panneau avant la narration complète. La correction du propriétaire et du journal partagé CLI, la preuve par les API et les limites de vérification visuelle sont consignées dans [`project-00000002-voice-auditions.md`](project-00000002-voice-auditions.md).
