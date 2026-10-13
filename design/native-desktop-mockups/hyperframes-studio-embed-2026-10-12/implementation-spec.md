# Spécification — HyperFrames Studio intégré

## Portée

Ajouter une destination séparée dans le shell natif, nommée HyperFrames Studio, qui affiche l’application servie à http://localhost:3002/. Elle ouvre la WebView dans la fenêtre Desktop. Ce parcours n’est pas le module natif HyperFrames qui précontrôle et rend des compositions pour un projectId Track Content.

## État de référence

- Shell natif : build gui-diagnostics de la capture Studio de montage, 1280 × 820. Les menus, onglets et trois destinations actuelles correspondent au code de shell_ui.rs. La page native actuelle est Studio de montage; elle contient un contexte de démonstration étiqueté et un lecteur WebView2 distinct.
- HyperFrames Studio : page locale observée le 12 octobre 2026, version du paquet serveur 0.8.149, titre HTML HyperFrames Studio. Les libellés visibles sont en anglais et proviennent du site existant; la capture affichée pendant l’inspection n’a pas été copiée car elle contient la composition du projet local.
- Le mockup reprend la forme générale du site observé, avec contenu synthétique étiqueté dans ce document. Il ne propose pas de refonte de l’éditeur web.

## Interface exacte à ajouter

### Navigation native

- Libellé de destination : HyperFrames Studio.
- Le bouton est sélectionné seulement quand cet écran est actif.
- Le changement depuis Outils web suit l’accusé de sauvegarde et le contrôle de cycle de vie déjà imposés à la WebView /tools.
- La page reste une destination distincte de l’Atelier natif, d’Outils web, de Sites et médias et du Studio de montage.

### Barre native au-dessus de la WebView

- Titre : HyperFrames Studio.
- Adresse visible : http://localhost:3002/.
- État : Connexion en cours, Connecté, ou Hors ligne selon la vérification locale et le chargement de la page.
- Bouton unique : Actualiser quand le service est prêt; Réessayer quand il est hors ligne.
- Hors ligne : texte HyperFrames Studio n’est pas accessible sur http://localhost:3002/. Démarre le serveur local puis réessaie.
- La section ne démarre, ne redémarre et n’arrête aucun processus. Le service reste géré par son propriétaire actuel.

### Contrôles Web HyperFrames observés

La WebView conserve l’interface du Studio : Capture; Inspector; bascule de thème; menu Window; Export; panneaux Compositions, Assets, Code et Catalog; Preview; panneaux Design, Layers, Renders et Variables; Timeline et commandes de lecture/timeline. Ces contrôles restent la propriété du site HyperFrames. Le mockup illustre leur disposition sans reprendre les noms ou médias du projet actuellement ouvert.

## État et cycle de vie

- Chaque destination possède un profil WebView2 persistant dédié, distinct des profils Tools et Sites.
- Le service local est vérifié sur le loopback avant l’ouverture de la page. La vérification ne bloque pas le thread UI.
- Le navigateur intégré accepte uniquement HTTP sur localhost:3002 et son alias 127.0.0.1:3002. Les popups sont refusées; une navigation vers une autre origine n’est pas intégrée.
- Quand l’écran est masqué, l’application conserve l’URL locale courante, suspend la WebView partagée et conserve le profil. Au retour, elle vérifie de nouveau le service et reprend l’URL mémorisée.
- Un échec de création ou une indisponibilité reste visible dans la barre native et donne une action Réessayer.
- Les exports explicitement déclenchés sont enregistrés dans `TrackContent/Desktop/hyperframes-studio-downloads`. Les extensions acceptées sont CSV, HTML, JPEG, JSON, M4A, MP3, MP4, OGG, PNG, SRT, SVG, TXT, VTT, WAV, WebM et ZIP. La source doit être le serveur local ou une URL Blob/Data créée par sa page. Aucun export ne démarre automatiquement.

## Vérification avant code

La proposition en ligne et la variante hors ligne ont été comparées au shell natif capturé, au code Rust actuel et à l’interface HyperFrames observée dans le navigateur. Le nouveau nom de destination, la barre de statut, l’adresse et l’action conditionnelle Actualiser / Réessayer sont les seules additions natives proposées. Les libellés internes du site repris dans le schéma correspondent aux contrôles AX live; les éléments de composition montrés sont synthétiques et ne représentent pas de données projet. Le schéma du site ne prétend pas remplacer une capture de l’éditeur intégré.

## Revue post-build

Le build Desktop avec `gui-diagnostics` réussit et une capture egui isolée confirme la destination sélectionnée, l’adresse et l’état connecté. La capture native n’inclut pas les pixels du contrôle WebView2 enfant; elle ne suffit donc pas à évaluer la mise en page du site réellement embarqué. L’ouverture crée le profil WebView2 et son fichier CDP dédié.

Capture relue : [en-tête natif 1280 × 820](post-build-native-header-1280x820.png).
