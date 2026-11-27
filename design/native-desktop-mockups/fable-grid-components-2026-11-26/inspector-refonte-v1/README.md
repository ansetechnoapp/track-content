# Inspecteur du gabarit Fable — proposition provisoire

## Tâche et état observé

Tâche principale : modifier le texte ou la couleur d’une scène du playbook Fable, puis vérifier le résultat dans l’aperçu du montage. Les sept beats couvrent les 28 secondes; les valeurs de l’instance et leurs noms viennent des captures fournies par l’utilisateur et des manifestes Fable du dépôt.

Les captures utilisateur montrent le panneau **Gabarit** avec le skill et **Référence visuelle** repliés, les composants dépliés et plusieurs sections du playbook ouvertes. Leur build et leur viewport physique/logique ne sont pas identifiés. Les captures live de la fenêtre de l’utilisateur (1920 × 1028 px; pixels_per_point rapporté à 1) viennent d’un ancien processus; elles ont servi à localiser la vue et sont archivées dans [les captures live](../captures/template-inspector-live-top.png).

La baseline source-parité est une capture diagnostique du 26 novembre, bundle `ef40971011940174c1999c2f9f1a6e7b1f088bb9cb5e44d2fe25a57b1d76dab9`, SHA-256 de l’exécutable `87a6ebaf24f96e7cb0842a4d7c24d8e835a09736953b35e9165d132fe06a4368`. Elle utilise une fixture explicitement synthétique, la scène playbook complète, le projet **Diagnostic natif — fixture synthétique**, un viewport 1920 × 1028 points et le playhead à 00:01.500. La capture et son reçu sont dans [`template-playbook-diagnostic-baseline.png`](../captures/template-playbook-diagnostic-baseline.png) et son [manifeste](../captures/template-playbook-diagnostic-baseline-manifest.json). La baseline affiche l’inspecteur **Gabarit** du build correspondant au code courant. **Référence visuelle** est ouverte; les contrôles composants et paramètres sont plus bas dans la zone défilable. Le titre manifeste courant est **Fable · Le prompt prend forme**; les captures utilisateur montrent un tiret à cet emplacement. La proposition conserve le nom courant du code.

## Proposition

![Proposition de refonte de l’inspecteur Fable avec les paramètres du beat courant au premier plan](inspector-playbook-v1.png)

Proposition déterministe provisoire à 1920 × 1028 px, construite en conservant le framebuffer diagnostique comme fond et en redessinant seulement l’inspecteur. Les onglets **Gabarit / Animation**, l’aperçu, la galerie et la timeline restent ceux du build capturé. L’inspecteur garde l’identité du gabarit, le résumé de durée/calques, l’état **déplié**, **Replier en piste maître** et **Fond visible**. Les champs du beat courant passent en premier; les autres beats gardent leurs noms et timecodes dans des en-têtes repliables. **Composants décomposables** et le skill/référence restent accessibles dans le même inspecteur scrollable. La vue défilée montre toutes les actions de composant et **STRUCTURE**. Les palettes restent présentes pour les manifestes compatibles; le titre vide **PALETTES DE RÉFÉRENCE** est omis ici car les paramètres Fable sont préfixés par scène.

![Vue défilée de l’inspecteur avec toutes les actions des sept composants](inspector-composants-v1.png)

Cette seconde vue montre la liste complète : **Affiché**, **Cibler**, **Isoler**, **Retirer** pour chaque ligne; les nombres et états repliés gardent les valeurs de la capture utilisateur. Les actions **Décomposer** et **Supprimer le template** restent visibles dans **STRUCTURE**. La fiche Skill et le contrôle **Référence visuelle** restent accessibles dans la partie secondaire du panneau.

Cette réorganisation garde les contrôles sous le même inspecteur scrollable. Les valeurs, actions et comportement des clips restent ceux du code courant; l’ordre et le regroupement changent. Les groupes secondaires repliables et le déplacement du formulaire sont des propositions de présentation autorisées par la demande de refonte. Le groupe actuellement édité reste ouvert; les sections restantes gardent le mécanisme de repli existant. Le support de capture `gui-diagnostics` a été ajusté pour appliquer le manifeste playbook complet; il ne modifie pas le rendu en production. L’activation réelle des disclosures, le focus clavier et la variante compacte restent à vérifier hors capture diagnostique.

### Spécification de mise en œuvre

- Conserver les couleurs et la typographie du thème natif actuel (`PANEL`, `PANEL_RAISED`, `TEXT`, `TEXT_MUTED`, `ACCENT`, `SEPARATOR`); pas de nouveaux tokens.
- En-tête stable : onglets existants, nom du gabarit, durée, compte de calques, état replié/déplié, boutons existants.
- Faire dominer **Sections du playbook**. Chaque beat est un groupe avec numéro, nom, timecode et ses champs déclarés; ne pas renommer les labels ni les clés.
- Conserver la liste complète des actions de composant (**Affiché/Masqué, Cibler, Isoler, Retirer**) et les actions de structure. Le groupe composants peut être replié pour libérer de la place, sans supprimer d’action.
- Afficher les commandes de palette seulement si une palette peut changer au moins un champ de couleur déclaré. Tous les boutons restent disponibles pour les manifestes compatibles.
- Garder **Référence visuelle** et le skill accessible. Le panneau ne doit pas laisser déborder ses liens ou ses images hors de la zone scrollable.
- Aucun mouvement décoratif. Un éventuel repli/dépli reste instantané selon le comportement actuel; aucune nouvelle animation n’est proposée.

### Évaluation

Revue critique : le champ à éditer domine immédiatement; les sections secondaires restent accessibles dans la même zone scrollable; les labels et commandes sont lisibles à la largeur capturée. La maquette est une proposition de composition, pas une preuve du comportement egui. Le v0 est conservé dans [`explorations/`](explorations/) : son aperçu et son shell n’étaient pas appariés au framebuffer courant. Le focus clavier, l’activation réelle des disclosures et la variante compacte restent non observés; aucune observation de parcours utilisateur n’est revendiquée.


## Implémentation et capture finale — 26 novembre 2026

La présentation est maintenant implémentée dans `src/app/editing_studio_template_ui.rs`. Le beat correspondant au playhead passe en premier et reste ouvert; ses champs remplacent le titre de paramètres générique. Les champs des beats repliés sont reconnus comme spécifiques à leur beat, afin qu’ils ne soient pas répétés dans **Réglages communs**. Les en-têtes restent consultables en lecture seule, tandis que seuls les champs sont désactivés. **Composants décomposables** est replié par défaut pour le playbook; les actions **Affiché/Masqué**, **Cibler**, **Isoler** et **Retirer** restent disponibles après ouverture. **STRUCTURE**, le skill et la référence ont aussi un accès repliable. Le titre de palette disparaît si aucune palette n’est applicable.

![Capture diagnostique post-implémentation](../captures/template-playbook-inspector-post-implementation.png)

La capture provient du bundle diagnostique `85d1e61a1c48e40d14d1d55a1b8fc338539ce8d838150dcfaf520fdee9f18ad0`; SHA-256 de l’exécutable `832227d3dbc84eb5f593a5bf80b98300fc4e8f4595bbd8b7dc3f638008a69600`. Fenêtre synthétique 1920 × 1028, playhead 00:01.500, fixture `motion-templates` et playbook complet. SHA-256 du PNG `e72f2bea9a6a1afbd22fcbf153a5cdd307acc9ecbcc6f2441db3082a517ea02d`; reçu original dans [`le manifeste de capture`](../captures/template-playbook-inspector-post-implementation-manifest.json), qui indique `fixtureRevisionUnchanged: true`. La revue visuelle confirme que le beat 1 est visible en premier avec ses six valeurs; les beats 2–7 restent repliés et aucun de leurs champs n’est présenté comme commun.

**Validation et limites :** le build `Build-AgentUpdate.mjs --diagnostics` réussit avec trois avertissements dead-code déjà présents et aucune erreur. `git diff --check` passe. Aucun test n’a été lancé. La capture est diagnostique/synthétique; elle ne prouve pas les gestes clavier/souris, les actions de composant, le paquet Release, ni l’affichage dans la fenêtre Desktop déjà ouverte (qui doit redémarrer pour charger ce bundle).
