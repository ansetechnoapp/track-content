# Spécification — écran Navigateur

> Archive de la première implémentation. Les exigences de chrome indiquées ici (menus, onglets d’espace et icônes d’ancrage conservés) sont remplacées par la [spécification ciblée actuelle](minimal-shell-implementation-spec.md). Les contrats du corps Navigateur et du navigateur partagé restent la référence.

## Éléments visibles

- Barre de fenêtre Windows et barre de menus native existantes.
- Onglets ouverts de l’application; l’onglet **Navigateur** est sélectionné lorsque l’écran est actif.
- Sélecteur de section supérieur : valeur **Navigateur**, avec les destinations déjà présentes et la nouvelle destination **Navigateur**.
- Icône navigateur avant **Contexte actif**, avec l’infobulle **Navigateur**. Elle ouvre ou active `Screen::Browser`.
- Pas de rail gauche, de bibliothèque latérale ni de panneau partagé sur cet écran; leur visibilité enregistrée reste intacte pour le retour à l’écran précédent. Les icônes d’ancrage restent visibles dans la barre supérieure mais sont désactivées tant que Navigateur occupe la surface.
- Corps repris de `SitesWorkspace::compact_browser_ui` : **Navigateur intégré**, **Favoris**, **Ouvrir**, commandes de navigation, champ **Adresse Web ou chrome://bookmarks/**, **Aller**, état des favoris, erreurs et commandes Flow conditionnelles, rail **ONGLETS** avec **+**, puis la surface de page.
- Dans l’état vide observé : **Aucune page ouverte**, **Utilise + pour commencer**, **ESPACE CHROMIUM**, **Prêt à explorer**, **Ouvre un favori ou saisis une adresse HTTP/HTTPS.**, **Tous les domaines sont accessibles.** Les messages de statut conditionnels restent ceux déjà produits par le code.

## Correspondance entre contrôles et actions

| Contrôle | Action |
|---|---|
| Sélecteur supérieur → **Navigateur** | Ouvre/active l’onglet `Screen::Browser`; respecte le cycle de transition si la source est Outils web. |
| Icône globe/fenêtre → **Navigateur** | Même navigation que l’option du sélecteur. |
| Sélecteur supérieur ou onglets de l’application | Permet de revenir à une autre section/écran. |
| Barre d’adresse, précédent, suivant, recharger, favoris, ouvrir et onglets de page | Même état et mêmes handlers que dans le panneau navigateur. |
| Onglets de sites « + », sélection et fermeture | Même gestionnaire de pages CEF que le panneau droit. |

## Comportement d’affichage

Réutiliser `SitesWorkspace::compact_browser_ui` une seule fois par frame et transmettre son rectangle au `SitesWorkspace::sync_browser` existant. Quand `Screen::Browser` est actif, ne pas dessiner le panneau partagé; donner à la fenêtre enfant CEF le rectangle de page calculé dans le grand espace central. En quittant l’écran, la même page revient dans le panneau à son emplacement précédent. Ne pas réinitialiser `FlowBrowser`, l’adresse, le profil CEF ou les pages.

Les transitions depuis **Outils web** doivent passer par le protocole d’extinction sûr déjà porté par `open_or_focus_tab`. Les modes de connexion manuelle et média, le contrôle CDP, les favoris CEF et les gardes de projet ne changent pas.

## Points d’acceptation

1. L’option **Navigateur** apparaît dans le sélecteur supérieur et devient la section active.
2. La nouvelle icône de la barre supérieure ouvre le même écran et reçoit une infobulle française accessible.
3. Le rail et le panneau partagé disparaissent pendant l’écran Navigateur; leurs icônes d’ancrage restent visibles mais désactivées. Le navigateur remplit l’espace de travail et reste redimensionnable par la fenêtre.
4. Après retour au panneau droit, la page et les onglets précédemment ouverts sont conservés.
5. L’ouverture depuis Outils web respecte son acquittement de transition; aucune deuxième instance CEF n’est lancée.
6. À une largeur réduite, le rail d’onglets du navigateur suit son comportement adaptatif existant et les contrôles ne se chevauchent pas.

## Validation visuelle restante

Les captures post-build confirment la composition egui et une page CEF ouverte. La mesure CDP du viewport de page est de 1744 × 615 à 1920 × 1005, et 1104 × 430 à 1280 × 820. Les pixels de la fenêtre CEF restent dans leur capture séparée, pas dans le framebuffer egui. La frappe, le collage et la restauration de la session Meta AI de la capture utilisateur restent à qualifier; cette page n’était pas présente dans la session fraîche.
