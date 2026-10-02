# Import Dossiers réel, asynchrone et interruptible dans Desktop

## Contexte

Le 1er octobre 2026, validation de l’import des dossiers de production existants vers Track Content Desktop, puis correction de son exécution depuis egui.

## Symptôme observé

L’import de `project/`, des productions et des historiques `work/` peut copier plusieurs gigaoctets et calculer des empreintes. Déclenché directement par l’interface, ce travail occupait le thread egui pendant plusieurs minutes.

## Cause confirmée

Les actions d’aperçu et d’application appelaient les méthodes du `DossierStore` de façon synchrone depuis le traitement des événements de l’interface. En plus, l’index mémoire est inclus dans l’empreinte source; des mises à jour concurrentes de cet index faisaient légitimement refuser l’application à partir d’un aperçu périmé.

## Résolution

- `native/track-content-desktop/src/app.rs` lance l’aperçu et l’application dans des threads de travail, récupère leurs résultats sans bloquer egui, désactive les contrôles concernés pendant le traitement et affiche l’état dans la barre globale, même après navigation.
- `native/track-content-desktop/src/dossiers.rs` expose un contrôle d’import partagé qui suit octets/fichiers et phase, vérifie l’annulation pendant l’énumération, le hachage et la copie en blocs de 64 Kio. L’annulation d’une copie supprime le fichier `.pending`; les fichiers déjà finalisés sont conservés et réutilisés au rejeu grâce aux empreintes.
- La barre d’état Desktop affiche la progression et le fichier courant, et propose « Annuler l’import » pendant l’aperçu ou l’application. Après annulation d’application, l’aperçu reste disponible pour relancer l’import.
- Le test opt-in de `native/track-content-desktop/src/dossiers.rs` fige `memory/index.md` dans son profil temporaire et utilise cette même copie pour l’aperçu et l’application. Le garde d’empreinte en production n’est pas affaibli.
- Les résultats et erreurs de l’import rafraîchissent les opérations; un échec reste visible dans l’interface.

## Prévention

Garder les travaux de copie/hash hors du thread de l’interface. Toute importation volumineuse doit rester annulable pendant le travail et reprendre sans supprimer les sorties déjà vérifiées. Un aperçu réel doit être appliqué avec une empreinte source stable; pour les tests opt-in longs, figer les documents opérationnels inclus dans cette empreinte au lieu d’ignorer les changements.

## Validation

- Test opt-in réel `imports_real_project_production_to_a_temporary_desktop_copy_when_configured` : 1 réussi en 907,27 s; les sept dossiers, plus de 100 fichiers de production, plus de 2 Go et les exécutions historiques sont vérifiés dans la destination temporaire.
- Après le test : aucune modification de fichiers détectée sous `project/`, `work/tools-artifacts/` ou `work/agent-script-runs/`.
- Suite Rust après ajout du contrôle d’annulation : 98 réussis, 0 échec, 1 ignoré. Le test `dossier_import_cancellation_cleans_pending_copy_and_can_resume_idempotently` vérifie l’annulation au milieu d’un fichier, le nettoyage temporaire, l’immutabilité source et la reprise idempotente.

## Limites / risques

Le test d’annulation utilise un dossier synthétique local; le test réel de sept dossiers (plus de 2 Go) a vérifié le chemin d’import complet mais n’a pas exercé l’annulation. L’installateur contenant ce nouveau contrôle doit être reconstruit et testé. La parité des modules et l’import depuis un vrai profil navigateur ne sont pas démontrés par ces validations.
