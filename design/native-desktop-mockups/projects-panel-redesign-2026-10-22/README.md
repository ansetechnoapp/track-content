# Projets — refonte responsive et preuves visuelles

La proposition initiale réorganise l’écran **Projets** et montre séparément le panneau droit masqué et affiché. Ces maquettes restent une référence de conception; les captures live de l’implémentation sont conservées à part.

## Comparaison runtime — même viewport `1280 × 820`

### Panneau masqué — avant

![Avant, panneau masqué — ancien exécutable à 1280 × 820](implementation-captures/before-panel-hidden-live-1280x820.png)

### Panneau masqué — après

![Après, panneau masqué — bundle recompilé à 1280 × 820](implementation-captures/after-panel-hidden-live.png)

### Panneau visible — avant

![Avant, panneau visible — ancien exécutable à 1280 × 820](implementation-captures/before-panel-visible-live-1280x820.png)

### Panneau visible — après

![Après, panneau visible — bundle recompilé à 1280 × 820](implementation-captures/after-panel-visible-live.png)

## Avant — ancien build, même viewport

Pour une comparaison directe, l’ancien exécutable Debug (SHA-256 `419F6D15BDAE5481D223105E3118A4574EEA1F235A364F432C8F1882411EA854`) a été relancé dans la même session Projets à `1280 × 820` : [dock masqué](implementation-captures/before-panel-hidden-live-1280x820.png) et [dock visible](implementation-captures/before-panel-visible-live-1280x820.png). Le dock visible rogne les boutons des cartes; dock masqué ou affiché, l’action Créer reste sous le titre et la liste conserve une seule colonne.

Les premières captures avant à `1920 × 1032` sont conservées aussi : [dock masqué](implementation-captures/before-panel-hidden-live.png) et [dock visible](implementation-captures/before-panel-visible-live.png). La synchronisation du registre s’était relancée entre ces prises; cette différence d’état ne doit pas être attribuée à la mise en page.

## Après — binaire recompilé, fenêtre réelle

Les deux captures après viennent du bundle `d147ed025875dc7727889b156dc0024f9dda9327d1d993706143276cc7f3ca60`, avec le runtime CEF 154 vérifié, dans le même viewport `1280 × 820` : [dock masqué](implementation-captures/after-panel-hidden-live.png) et [dock visible](implementation-captures/after-panel-visible-live.png). Le dock masqué laisse deux colonnes; le dock visible réduit la zone Projets et déclenche une colonne. Dans les deux images, `Projets` et `＋ Créer un projet` restent sur la même rangée.

La fenêtre réelle a révélé puis permis de corriger un défaut que les aperçus statiques ne montraient pas : l’action de création descendait à la ligne malgré l’espace disponible. Le calcul utilisait la largeur disponible depuis l’intérieur de la rangée enveloppée. Il utilise désormais la largeur capturée avant cette rangée et tient compte de l’espacement réel.

La session de capture affiche encore `Synchronisation indisponible : Le pont des scripts agents est arrêté.`; les cartes viennent donc du registre local mis en cache, et leur correspondance Studio/CapCut reste non vérifiée dans ces images. Ce message appartient au service de synchronisation de la session, pas au changement de mise en page. Le premier démarrage CEF a aussi signalé l’ancien profil encore en fermeture; une reprise a démarré Chromium 154, vérifié son identité et permis de refaire les captures sans cette erreur navigateur.

## Maquettes de conception

Voir la [planche statique avant/après](before-after-panel-states.png), les [propositions initiales dock masqué](after-panel-closed-proposal.png) et [dock visible](after-panel-open-proposal.png), les [comparaisons statiques](panel-hidden-before-after.png) et [capture diagnostic historique](before-panel-open-archived.png). Elles utilisent une fixture synthétique et un viewport illustratif de `1280 × 800`; elles ne prouvent pas le rendu du binaire.

## Implémentation

Le code de l’écran propriétaire réunit l’en-tête et l’action de création, regroupe les statuts du registre, répartit les cartes dans une grille responsive et enveloppe les boutons lorsque la largeur diminue. Le seuil est de `1120` points disponibles : deux colonnes au-dessus, une en dessous. Les règles d’activation et les actions existantes sont conservées.

Les [aperçus statiques dock masqué](after-preview-panel-hidden-live.png) et [dock visible](after-preview-panel-visible-live.png) restent des documents de conception. La preuve de l’implémentation est constituée des deux captures « après » du binaire recompilé ci-dessus.
