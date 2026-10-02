# Sites intégrés et commandes d’agent

## Contexte

Le 2 octobre 2026, ajout au prototype natif Windows Track Content Desktop de la demande « Sites intégrés et commandes pour les agents externes ». Ordre d’interface demandé : Meta AI, Google Flow, Google Vids, Pexels, Pixabay.

## Symptôme observé

L’application native disposait déjà d’une GUI egui, d’un stockage SQLite d’opérations/artefacts et d’un ordonnanceur partagé, mais ne disposait pas d’écran intégré pour ces fournisseurs ni de commande agent `sites`.

## Cause confirmée

Les sites de génération exigent une session WebView et leurs formulaires, sélecteurs, quotas et exports réels n’étaient pas vérifiés dans un compte connecté. Aucun parcours génératif ne pouvait donc être annoncé comme fonctionnel sur la seule base de son URL.

## Résolution

- Ajout d’un écran « Sites et médias » avec une seule WebView2 Wry dans la fenêtre egui, profil local séparé, navigation HTTPS, refus des fenêtres séparées et suspension à la navigation. Pas d’extension navigateur, de pont JavaScript ou de connexion Chrome réutilisée.
- Ajout d’une CLI `sites` à commandes et paramètres fermés, d’une file SQLite persistante/idempotente, de transitions pause/reprise/annulation et d’un superviseur qui réserve le scheduler partagé.
- Implémentation des recherches et téléchargements média par les API officielles Pexels et Pixabay. Les clés restent dans le Gestionnaire d’informations d’identification Windows. Les URL de téléchargement sont vérifiées, les fichiers sont limités à 1 Gio, les partiels supprimés; la reprise après renommage vérifie le SHA-256 du fichier final au lieu de le redemander. Progression reçue enregistrée dans le statut; opération/artefact et reçu sont enregistrés ensemble sous le projet source.
- Meta AI, Flow et Google Vids apparaissent au catalogue et s’ouvrent dans la vue; leurs commandes de génération/export restent bloquées jusqu’à validation d’un parcours connecté avec capacités gratuites.
- Corrections faites pendant l’audit : `sites open <provider>` routé vers la file d’ouverture, URL saisie honorée à la première ouverture, et fichiers WebView manuels limités aux formats image/vidéo usuels avec noms assainis.

## Prévention

Ne pas activer une capacité de génération sur la seule base d’un nom de bouton ou d’un site ouvert. Vérifier les sélecteurs et transitions de page observés, le contrôle gratuit disponible, le reçu de génération et le téléchargement du fichier original avant de publier l’action comme disponible. Les changements de navigation doivent invalider le contexte agent.

## Validation

La source `sites.rs` a passé `rustfmt` après correction d’expressions conditionnelles `cfg`; le parseur Rust des fichiers natifs modifiés et `node --check` du superviseur ont passé. Les tests Rust ont été écrits pour la validation fermée, l’idempotence, la réclamation concurrente, les transitions, la reprise sans double téléchargement, l’isolation de projet, les hôtes et le nettoyage des fichiers partiels; ils ne sont pas encore exécutés. Le build Cargo et l’actualisation de `Cargo.lock` attendent la fin du smoke/assemblage r39 qui utilise le même `target` et les fichiers de packaging. Aucun compte utilisateur n’a servi à tester Meta AI, Flow ou Vids; aucune génération ni aucun crédit n’a été lancé.

## Limites / risques

Le runtime WebView2 doit être préinstallé. Les fenêtres de connexion séparées sont bloquées et peuvent être incompatibles avec certains parcours OAuth; le logiciel l’affiche au lieu de les prétendre réussies. La capacité d’API Pexels/Pixabay ne garantit ni l’état du quota ni l’acceptation réelle par le fournisseur. Les téléchargements lancés manuellement depuis les pages ne sont pas encore importés automatiquement comme artefacts de projet.
