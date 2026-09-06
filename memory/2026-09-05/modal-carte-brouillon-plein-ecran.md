# Modal de carte de brouillon plein écran — 5 septembre 2026

## Contexte

- Ajustement du modal « Nouvelle carte » de l’Inbox de brouillons dans le Track Content Studio.
- Demande : utiliser 100 % de la largeur et de la hauteur de la page web, sans marge autour du modal.

## Symptôme observé

- Le modal était centré avec une marge de 22 px autour de lui.
- Sa largeur était limitée à 1320 px et sa hauteur à 900 px, ce qui laissait le contenu du studio visible sur les côtés et au-dessus.
- La scrollbar de la page arrière réduisait encore la largeur réellement couverte par le modal.

## Cause confirmée

- `.idea-draft-modal-backdrop` appliquait `padding:22px`.
- `.idea-draft-modal` utilisait `width:min(1320px,100%)`, `height:min(900px,calc(100dvh - 44px))`, une bordure et des angles arrondis.
- Le composant ne verrouillait pas le défilement de `html` et `body` pendant l’édition.
- Même après la correction CSS, le composant restait rendu dans `.studio-main`, une zone qui commence après la sidebar et les en-têtes. Un rendu via portail directement sous `body` supprimait ensuite les variables de thème héritées de `.idea-drafts-inbox` et rendait le fond transparent.

## Résolution

- Le backdrop est maintenant étendu à tout le viewport avec `inset:0`, sans padding.
- Le modal occupe `100vw` par `100dvh`, sans largeur/hauteur maximale, bordure, rayon ni ombre extérieure.
- Le modal est rendu par portail directement sous `.studio-shell`, en dehors de `.studio-main`, afin de recouvrir toute l’interface et de rester au-dessus de la sidebar.
- Les variables de thème sont définies sur le modal lui-même, avec une variante sombre, afin que son fond reste opaque après le déplacement par portail.
- Le composant verrouille temporairement le défilement et le overscroll de `html` et `body`, puis restaure leurs valeurs précédentes à la fermeture.
- Les défilements restent internes à la barre latérale et à la zone principale de l’éditeur.

## Prévention

- Ne pas réintroduire de largeur maximale, de padding du backdrop ou de hauteur calculée pour ce modal plein écran.
- Tout changement de modal plein écran doit vérifier le viewport sans scrollbar héritée de la page arrière.
- Restaurer systématiquement les styles de défilement précédents lorsque le modal est démonté.

## Validation

- Contrôle navigateur local : `left:0`, `top:0`, `width:100%` du viewport et `height:100%` du viewport.
- Contrôle navigateur local à `1280×720` : le modal opaque commence à `0,0`, couvre `1280×720` et son parent de portail est `.studio-shell`.
- Contrôle navigateur local : `html` et `body` ont `overflow:hidden` pendant l’ouverture.
- `git diff --check` : réussi.
- ESLint ciblé sur `app/components/idea-drafts-inbox.tsx` : 0 erreur, 1 avertissement existant sur l’élément `<img>` d’aperçu local.

## Limites / risques

- La barre d’adresse et les onglets du navigateur restent hors de la surface contrôlable par la page web.
