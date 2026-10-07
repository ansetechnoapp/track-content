# Chevauchement du module Scripts agents natif

## Contexte

Le 7 octobre 2026, l’utilisateur a fourni deux captures du module **Scripts agents** de Track Content Desktop. Le catalogue, la fiche « Rendre la composition HyperFrames » et les détails d’exécution étaient affichés dans la même colonne.

## Symptômes observés

- Les captures montrent des diagnostics egui rouges « First/Second use of ScrollArea ID » et « First/Second use of widget ID » par-dessus les libellés.
- Le texte du plan et du journal d’exécution est long, traverse visuellement les limites de son bloc, et les éléments du registre sont serrés avec le formulaire.
- Le dernier rendu HyperFrames affiché est en échec, code 1. Le détail visible demande une confirmation dans Track Content Desktop; aucune sortie MP4 n’est établie par cette capture.

## Cause confirmée

- `script_module_screen` avait plusieurs `ScrollArea::vertical()` sœurs sans `.id_salt(...)` : registre, journal et historique. Dans la version utilisée par le projet (`egui 0.33.3`), `ScrollArea` utilise le salt commun `"scroll_area"` lorsqu’aucun salt n’est fourni, puis le combine à l’identifiant parent. Les zones sœurs partageaient donc un identifiant persistant.
- Catalogue et fiche de script étaient empilés dans le même flux, les paramètres étaient en lignes label/champ fixes, et le plan de commande utilisait un libellé monospace non borné. Cette mise en page comprimait les informations au lieu de séparer clairement sélection, précontrôle et exécution.
- Le texte d’erreur HyperFrames indique que la requête CLI n’avait pas le reçu d’approbation Desktop attendu. Ce blocage est distinct du conflit d’identifiants d’affichage.

## Correction appliquée

- Réorganisation de **Scripts agents** en deux panneaux : catalogue à gauche et paramètres, précontrôle, confirmation et exécution à droite; la largeur du catalogue s’adapte à l’espace disponible.
- Chaque zone de défilement a maintenant son propre salt; les lignes du catalogue, les champs et les journaux/historiques reçoivent des identifiants de ligne distincts.
- Le formulaire place le libellé au-dessus du champ. La commande résolue est contenue dans un champ monospace en lecture seule avec une action « Copier ».
- Les journaux et l’historique sont séparés visuellement. Le module Scripts agents n’est plus enveloppé dans le défilement générique de l’écran Module.

## Validation

- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml` avait réussi après la première correction; le build de diagnostic actuel a aussi réussi après la réorganisation adaptative, avec cinq avertissements `dead_code` déjà présents dans d’autres fonctions.
- Le harnais documenté `native/track-content-desktop/packaging/test-gui-snapshots.mjs --surface scripts --size 1600x1000` a capturé le vrai framebuffer egui depuis la source. La capture a été relue : catalogue à gauche, détails à droite, aucun texte de diagnostic rouge ni chevauchement visible. La fixture était temporaire, sans plan ni décision humaine; la révision synthétique est restée inchangée.
- `rustfmt --check` ciblé sur `app.rs` et `git diff --check` ciblé passent. Le contrôle Cargo global de format signale encore d’autres fichiers natifs préexistants hors de cette correction.

## Limites et prévention

- Le screenshot est une capture de diagnostic de la source avec une fixture synthétique; la sélection y est « Vérifier Node.js », pas le formulaire HyperFrames en échec montré par l’utilisateur.
- Le paquet installé et la fenêtre réelle de l’utilisateur n’ont pas été reconstruits ou manipulés. Cette validation source ne prouve pas que son instance déjà ouverte affiche la correction.
- À chaque ajout d’une zone de défilement sœur dans un même `Ui`, fournir un salt unique. Avant de décrire le parcours en fenêtre, distinguer capture fournie, capture de diagnostic source et observation live.
