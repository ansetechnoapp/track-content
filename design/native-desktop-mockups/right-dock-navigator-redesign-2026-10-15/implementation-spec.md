# Spécification d’implémentation — Navigateur docké

## Écran et état de référence

- Écran : **Sites et médias**, panneau partagé à droite, onglet **Navigateur** sélectionné.
- Capture de référence : 1280 × 820, thème clair, session **Personnel**, trois pages visibles dont **Forest…** active, projet **Une minute pour commencer** et données métier absentes de Desktop.
- États observés : **Sélectionner les médias** et **Importer (0)** désactivés; avertissement d’import métier; erreur de contrôle Flow car aucune page HTTP/HTTPS n’est disponible dans le contexte de sélection; page Web CEF active Pexels.
- Source Rust et capture concordantes pour les contrôles egui. La page CEF est qualifiée par le screenshot CDP séparé; le framebuffer egui seul ne contient pas l’enfant natif.

## Composition

1. **Rangée du shell partagé**, inchangée : onglet **Navigateur** sélectionné, fermeture d’onglet, menu **+**, agrandissement et masquage du panneau.
2. **Rail des pages**, fond lin `#F6F2EC` : identité **SOURCES / Navigateur intégré**, sélecteur **SESSION / Personnel**, puis **ONGLETS**, compteur, ajout et vraies pages CEF. Page active en prune `#302235` avec repère corail `#EF7F70`.
3. **Bandeau Chromium/Flow**, fond prune `#302235` : pastille Flow avec voyant vert, **PROJET CIBLE**, titre actuel, commandes média et Favoris. Les boutons restent des actions existantes et conservent leur activation conditionnelle. Le dock ne montre pas le bouton de retour du plein écran.
4. **Surface Web**, fond blanc : l’adresse, les favoris, menus, navigation et contenu restent dans le BrowserView CEF. L’image de maquette réutilise un screenshot CDP réel de Pexels; aucun chrome Chromium egui ne sera ajouté.
5. **Bandeau de retour**, uniquement lorsqu’un problème est présent : fond ambre `#FFF4E6`, messages courants, **Fermer**, et **Réessayer** si l’état CEF expose cette récupération. Le rectangle de l’enfant CEF s’arrête avant ce bandeau.

## Adaptation à la largeur

- Largeur intérieure du navigateur `< 560` : rail à icônes de 44 px; pages, ajout, sélection de session et fermeture restent pilotables avec leurs infobulles/noms accessibles.
- Largeur `>= 560` : rail initial de 220 px avec les libellés, la session et la liste des pages. Le séparateur permet de l’ajuster entre 44 px et la largeur maximale autorisée par les 250 px minimaux du viewport Web.
- Le panneau reste pilotable aux largeurs minimales prises en charge par le dock. Le titre de projet se tronque si nécessaire et conserve son texte complet au survol.
- Le contenu Web garde au moins 250 px selon le contrat de mise en page actuel. Le séparateur de redimensionnement du dock reste dégagé du HWND CEF.

## Correspondance contrôle → propriétaire

| Contrôle / état | Propriétaire/action conservé(e) |
|---|---|
| Onglet Navigateur, +, agrandir, masquer | `app/work_panel_ui.rs::work_panel_contents` |
| FLOW, projet cible, **Choisir un projet** ou titre actif, sélecteur/import média | `sites/flow_browser/ui.rs`, gardes Flow existantes |
| Favoris et navigation Chromium | gestionnaire natif CEF; aucune copie egui |
| Session, création/activation/fermeture de pages, menu de page | `sites/browser_tab_rail.rs` et `FlowBrowser` |
| Message d’erreur, blocage de projet, Fermer/Réessayer | `SitesWorkspace::browser_error_messages` et état de masquage existant |
| Position/hauteur de l’enfant CEF | rectangle retourné à `sync_browser`; aucun recouvrement avec le dock ou son pied |

## Valeurs de style reprises de l’écran Navigateur

Utiliser les constantes natives existantes : prune `#302235`, prune clair `#45354B`, bord prune `#66546D`, fond pierre `#EFEBE4`, rail `#F6F2EC`, texte `#312735`, atténué `#706572`, corail `#EF7F70`. Le sélecteur ne crée pas de nouvelle palette; le fond ambre du pied conserve le retour visuel déjà défini pour les erreurs du Navigateur.

## Vérifications de revue

- Comparer avant/après à 1280 × 820 et au dock compact de 420 px.
- Vérifier le titre Flow et les commandes désactivées quand les données métier manquent; vérifier leur comportement quand le projet est prêt.
- Vérifier le compteur et les actions réelles de session/pages, l’activation de page et la fermeture du dernier onglet.
- Vérifier que le bandeau local se ferme sans perdre les problèmes actifs, qu’un nouveau message réapparaît, que **Réessayer** ne s’affiche que lorsqu’il est valide et que CEF ne recouvre jamais le pied.
- Comparer pixels egui et screenshot CDP séparément; mentionner explicitement toute surface non observée.
