# Navigation Tools dans la barre native

## Faits observés

La capture montrait les commandes retour, avance et rechargement dans une rangée séparée au-dessus de `/tools`. L’en-tête Desktop affichait le retour à l’atelier, un contrôle de bandeau et une zone sans bouton Terminal visible.

## Cause confirmée

Les trois commandes de navigation étaient rendues par `tools_web_workspace.rs`, dans le bandeau du contenu web. Le contrôle Terminal de l’en-tête était un `selectable_label` à faible emphase plutôt qu’un bouton visuellement distinct.

## Résolution

Les actions retour, avance et rechargement sont accessibles depuis l’en-tête natif du mode Outils, à côté du retour vers l’atelier. Leurs implémentations restent dans `Workspace` pour conserver le statut et le protocole de rechargement. Les commandes sont désactivées avant la création de la WebView. Le Terminal est un bouton contrasté, avec un état bleu lorsqu’il est ouvert.

## Prévention

Les commandes de navigation principales du shell doivent rester dans l’en-tête natif; réserver le bandeau `/tools` aux actions spécifiques de session, de téléchargements et de journal.

## Audit et corrections du 5 octobre

La capture synthétique `work/desktop-tools-toolbar-audit-2026-10-05/tools.png` (1280×820) a été inspectée : Retour, Avancer et Recharger sont groupés à gauche d’Atelier natif; Terminal est visible à droite. Le profil de diagnostic n’a pas de WebView active, les trois contrôles de navigation sont donc désactivés comme prévu. Le manifeste indique que l’inspection visuelle de cette capture est faite; il ne valide pas une fenêtre WebView2 réelle.

Le premier test complet a révélé deux assertions obsolètes dans `tool_catalog.rs` : le statut Dossiers attendait encore le texte « import local », alors que le code indique maintenant le coordinateur canonique et l’import distinct; la liste d’identifiants connus omettait `project.registry-audit`, pourtant présent dans le registre. Le commentaire disait aussi à tort que la création était suspendue. Le catalogue et ses attentes de test ont été réalignés sur le coordinateur partagé et le contrôle registre en lecture seule.

Après correction, la suite complète avec `gui-diagnostics` compte 188 réussis, 0 échec et 1 ignoré (import D1 opt-in). Le harnais confirme `fixtureRevisionUnchanged: true` et `agentPlansOrHumanDecisionsCreated: false`. Le binaire standard a été reconstruit sans la feature de diagnostic. Les builds émettent cinq avertissements `dead_code` sans rapport avec ces changements.

## Validation et limites restantes

`cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`, `cargo build --locked --jobs 2`, `rustfmt --check` ciblé sur `tools_web_workspace.rs` et `git diff --check` ciblé passent sous scheduler partagé. La fenêtre Desktop réelle, les clics navigation/rechargement et l’attachement WebView2 restent à vérifier.
