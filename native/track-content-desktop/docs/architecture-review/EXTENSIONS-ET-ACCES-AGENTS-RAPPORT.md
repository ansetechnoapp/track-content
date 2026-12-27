# Extensions du navigateur et accès des agents — rapport du 27 décembre 2026

Mode d’emploi : [accès complet des agents](../agent-first/acces-complet.md). Ce rapport garde les constats, les limites et les décisions à prendre.

## 1. Extensions : ce qui était cassé

Essais sur le vrai moteur CEF, avec des profils jetables et l’extension Bitwarden.

| Situation | Avant | Après |
|---|---|---|
| Installée dans une session, visible dans l’autre après relance | Oui | Oui |
| Supprimée après une relance, depuis la session d’origine | Revenait toujours | Absente des deux sessions, même après deux relances |
| Supprimée après une relance, depuis l’autre session | Revenait toujours | Absente des deux sessions, même après deux relances |
| Version plus récente sur le Chrome Web Store | Jamais reçue | 2026.1.0 → 2026.11.2, identifiant conservé |
| Nouvelle version qui demande plus de droits | Sans objet | Retenue jusqu’à un accord explicite |

**Cause des suppressions perdues.** Après une relance, Chromium charge la copie partagée du logiciel. « Supprimer » vide alors la fiche de l’extension dans la session, mais laisse le dossier d’origine. Le code ne regardait que ce dossier. Il lit maintenant la fiche de chaque session.

**Cause des mises à jour absentes.** Chromium ne met pas à jour une extension chargée depuis un dossier. Le logiciel interroge maintenant le Chrome Web Store toutes les 24 h.

## 2. Pilotage par script : difficultés et corrections

| Difficulté rencontrée | Correction |
|---|---|
| Plus de 500 actions internes, sans liste ni accès général | `desktop rpc list` et `desktop rpc <méthode>`; un test échoue si la liste ne suit plus le code |
| Les commandes du navigateur répondaient « ok » avant d’agir; les refus se perdaient | Chaque commande est numérotée et la CLI rend le résultat réel |
| `agent-control.mjs` attendait le protocole CEF 12 alors que le moteur est au 13 | Version lue dans le moteur |
| Boîtes de dialogue Windows hors de portée | `dialogs` et `dialog-click`, limités aux fenêtres du logiciel |
| Aucun essai isolé prêt à l’emploi | `sandbox-start`, `--sandbox`, `sandbox-stop` |
| État des extensions par session invisible | `browser extensions status`, même logiciel fermé |
| `browser session delete` annoncée dans le registre, mais inexistante | Commande écrite, avec `list`, `select`, `create`, `rename` et `detach` |

## 3. Préoccupations

### 3.1 « Toutes les permissions » et tes décisions

Les agents peuvent tout appeler. Pour les actions qui remplacent ta décision ou détruisent des données, ils doivent citer tes mots; la citation est enregistrée. Cela garde les règles 02 et 07 du dépôt, qui te réservent l’approbation des planches et des corrections.

**Limite :** le logiciel vérifie qu’une citation est présente, pas qu’elle est vraie. C’est une trace, pas un verrou. Un agent qui parle directement au pont interne la contourne aussi.

### 3.2 Accès aux comptes connectés

En mode `controlled`, un agent peut lire et utiliser toute page où tu es connecté, sans distinction entre un site de médias et une messagerie. Rien ne le limite aujourd’hui. Conseil : garder les comptes sensibles hors des sessions utilisées par les agents.

### 3.3 Le changement de session redémarre tout le moteur

Quand une extension est à appliquer, toutes les sessions redémarrent. Un téléchargement en cours ou une sélection de médias bloque ce redémarrage. **Un envoi de vidéo vers YouTube ou une génération Google Flow ne le bloque pas** : le code ne les voit pas. Conseil : reporter aussi le redémarrage quand une page a un envoi en cours. Non fait ici, car un autre chantier modifie ces mêmes fichiers (3.6).

### 3.4 Erreurs de page masquées

Le changement qui supprime le bandeau rouge, déjà présent avant ce travail, retire le message affiché quand une page est refusée. Les fausses alertes disparaissent, mais les vraies aussi.

### 3.5 Mises à jour automatiques

La source est limitée aux serveurs de Google en HTTPS. L’empreinte est vérifiée quand Google la fournit, l’identifiant de l’extension toujours. La signature cryptographique du paquet n’est pas vérifiée. Une version mise à jour sert au démarrage suivant, pas immédiatement. L’ancienne copie est effacée au lancement du moteur.

### 3.6 Chantier parallèle

`docs/browser-lazy-startup/` prévoit de modifier `flow_browser.rs`, `media_helpers.rs`, `embed.rs` et `agent-control/core.mjs`. Son lot P0 commence par commiter les fichiers d’extensions : il doit inclure les nouveaux fichiers de ce travail, sinon la compilation casse. Son passage au protocole 14 ne demande plus de modifier `core.mjs`.

## 4. Vérifications

**Moteur réel, profils jetables :** suppression depuis chaque session, mise à jour depuis le Chrome Web Store, mise à jour retenue puis acceptée. Ces essais utilisent le moteur et le code de synchronisation, sans la fenêtre du logiciel.

**Logiciel complet, copie isolée :**

- créer, choisir et supprimer une session; refus réel sur une session inconnue;
- redémarrage automatique au changement de session : onglets restaurés, extension présente dans les deux sessions;
- installer, désactiver et retirer une extension locale par commande;
- fermer puis remplir un sélecteur de dossier Windows;
- garde : refus sans citation, puis exécution et trace avec citation.

**Tests automatiques :** suite complète sans échec, puis nouvelle exécution des deux modules modifiés après les dernières corrections, sans échec. Interface : 0 erreur, 3 avertissements dans des fichiers non modifiés ici.

**Non vérifié :**

- une suppression d’extension faite à la main dans la fenêtre du logiciel;
- une suppression manuelle d’extension locale sur le vrai moteur (couverte par un test automatique seulement);
- l’effet d’un redémarrage sur un vrai envoi YouTube ou une vraie génération Flow;
- chacune des 562 actions : la liste est complète, mais elles n’ont pas toutes été appelées.

## 5. Décisions à prendre

1. Faut-il bloquer le redémarrage pendant un envoi ou une génération en cours ? **Conseillé.**
2. Faut-il interdire certains sites ou certaines sessions aux agents ? À décider selon tes comptes.
3. Faut-il réafficher les vrais refus de page dans un message discret ? **Conseillé.**
