# Vérification visuelle avant aide d’interface

**Contexte** : le 19 octobre 2026, l’utilisateur a demandé où ouvrir le terminal et consulter les ports depuis la capture du Studio de montage.

**Symptôme observé** : la réponse a proposé le menu Affichage, puis le panneau partagé et son bouton « + » à partir du code. La capture fournie ne montrait pas la barre d’onglets du panneau partagé ni ce bouton; le seul « + » visible était dans la recherche Google. Le menu Affichage était fermé.

**Cause confirmée** : le parcours trouvé dans le code a été présenté comme s’il correspondait à l’état visuel fourni. La vérification live par Computer Use n’a pas trouvé de fenêtre Track Content accessible; l’interface active et le contenu du menu n’ont donc pas été observés.

**Résolution** : les instructions de clic précédentes ont été retirées et l’incertitude a été expliquée à l’utilisateur. La règle permanente de vérification UI dans `memory/agents/01-conduite-communication.md` a été renforcée.

**Prévention** : avant toute explication d’usage, vérifier que l’écran et les contrôles cités sont visibles dans la capture courante ou la fenêtre live, puis rapprocher cet état du parcours dans le code. Si l’état nécessaire n’est pas observable, ne pas annoncer un chemin comme vérifié; nommer la limite et demander seulement la capture de l’état manquant.

**Validation** : capture jointe rouverte à sa résolution d’origine; absence du « + » du panneau partagé confirmée visuellement. `sky.list_apps()` et `sky.list_windows()` n’ont retourné aucune fenêtre Track Content, donc aucune validation live ni ouverture du menu n’a été possible.

**Limites / risques** : le build exact qui a produit la capture n’est pas établi. Les commandes disponibles dans le menu fermé n’ont pas été vérifiées visuellement.
