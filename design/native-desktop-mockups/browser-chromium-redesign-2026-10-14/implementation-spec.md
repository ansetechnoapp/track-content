# Spécification de la proposition — Navigateur Chromium

**Porte actuelle : validation visuelle utilisateur.** Ne pas commencer l’implémentation avant cette validation.

## Surface et état représentés

- Fenêtre native Track Content Desktop avec sa barre de titre Windows.
- Écran Screen::Browser, viewport d’application de 1280 × 820 points dans la capture complète de 1296 × 859 pixels.
- Profil CEF réel : deux pages Google, première page sélectionnée.
- Cible Flow visible : **Une minute pour commencer**.
- Sélection des médias et import désactivés; avertissements Flow présents au pied de page.

## Composition proposée

1. **Barre de titre Windows :** inchangée.
2. **En-tête Track Content :** bande graphite avec l’icône existante, le petit libellé **SOURCES · NAVIGATION**, le titre **Navigateur intégré**, l’indicateur **FLOW**, la cible **PROJET CIBLE · Une minute pour commencer**, les actions média désactivées, **Favoris**, puis l’icône existante de retour.
3. **Rail des pages :** surface graphite distincte à gauche. Garder **ONGLETS**, le compteur 02, le bouton +, deux lignes nommées **Google**, la première sélectionnée et le contrôle × sur la page active. Le mockup montre le rail large; conserver la poignée et les contraintes existantes (44 à 220 points, minimum 250 points pour le viewport, repli sous 560 points).
4. **Surface Chromium :** conserver l’enfant CEF et son chrome natif : retour, avance, actualisation, adresse, favori, profil, menu et barre de favoris. Ne pas redessiner ces éléments en egui, ni recouvrir l’adresse ou les entrées natives. Garder la page du site en blanc et la laisser rendre son propre contenu.
5. **Bandeau bas :** garder les deux avertissements exacts dans une surface ambre claire et le bouton **Fermer**. Le bouton continue de fermer le message selon son action actuelle.

## Texte et états à conserver

- **SOURCES · NAVIGATION**
- **Navigateur intégré**
- **FLOW**
- **PROJET CIBLE**
- **Une minute pour commencer**
- **Sélectionner les médias** — désactivé dans l’état montré
- **Importer (0)** — désactivé dans l’état montré
- **Favoris**
- **ONGLETS**, 02, +
- Deux onglets **Google**, première ligne sélectionnée
- Adresse Chromium google.com; dossier de favoris **Track Content**
- **Plusieurs pages du navigateur sont actives. Termine la fenêtre de connexion avant de sélectionner les médias.**
- **Les données métier de ce projet ne sont pas importées dans Desktop.**
- **Fermer**

Ne pas afficher un bouton **Réessayer** dans cet état : la capture ne montre pas d’échec récupérable de lecture des favoris. Ne pas inventer de données de projet supplémentaires. Ne pas intégrer les sessions nommées de l’exploration pré-code séparée.

## Direction visuelle proposée

Les couleurs suivantes décrivent le mockup et restent à valider, elles ne sont pas les valeurs finales de l’application :

| Rôle | Proposition |
|---|---|
| En-tête et rail | Graphite profond, environ #17211F |
| Surface des pages | Graphite légèrement éclairci, environ #1D2A27 |
| Sélection du rail | Vert forêt, environ #29493A |
| Accent et icônes | Vert clair, environ #68D69A |
| Texte principal du chrome | Blanc cassé, environ #F1F5F2 |
| Texte secondaire | Vert-gris clair, environ #A9B8B1 |
| Surface Chromium | Blanche, inchangée |
| Avertissement | Fond ivoire chaud, texte ambre foncé |

La proposition préfère un contour net et une hiérarchie forte aux surfaces pastel actuelles. Aucun mouvement décoratif n’est ajouté; la sélection de page conserve son retour immédiat.

## Correspondance action–contrôle

| Contrôle visible | Action à préserver |
|---|---|
| + dans le rail | Créer une page d’accueil |
| Ligne de page | Activer cette page |
| × de la ligne active | Fermer cette page |
| Poignée du rail | Redimensionner dans les limites déjà gérées |
| Chromium : adresse et commandes | Garder le comportement et le propriétaire CEF |
| **Favoris** | Ouvrir le gestionnaire natif des favoris |
| Icône de retour | Revenir à l’écran précédent |
| **Sélectionner les médias**, **Importer (0)** | Garder leur garde et leur état désactivé observé |
| **Fermer** | Fermer le message d’avertissement |

## Points à valider avant le code

- Acceptation du chrome graphite avec un rail sombre et une page Chromium blanche.
- Densité de l’en-tête et largeur illustrée du rail.
- Présentation persistante des avertissements en bas.
- Compatibilité visuelle avec le thème clair ou sombre global de Desktop.

Les validations d’interactions et de tailles compactes appartiennent à la revue post-implémentation si la proposition est acceptée.
