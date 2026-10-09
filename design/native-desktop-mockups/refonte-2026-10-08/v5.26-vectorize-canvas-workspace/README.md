# v5.26 — Vectorize en atelier de sources et d’aperçu

Cette proposition remplace l’empilement de cartes par un espace de travail à trois zones : ressources du brouillon, grand aperçu de l’illustration, inspecteur des réglages et commandes. La v5.1 reste archivée; elle était trop proche de la page actuelle pour répondre à la demande d’une refonte nettement visible.

## Maquettes

- [Projet lié, lecture pas encore lancée](native/vectorize-linked-empty-workspace.png)
- [Aucun projet actif](native/vectorize-projectless-workspace.png)
- [Comparaison code, capture et proposition](implementation-notes.md)
- [Générateur déterministe](generate_vectorize_v526.py)
- [Captures avant implémentation](../observations/build-current/module-vectorize-current-v526-linked-empty.png) et [sans projet](../observations/build-current/module-vectorize-current-v526-projectless.png)
- [Captures après implémentation](../observations/build-current/module-vectorize-current-v526-linked-final.png) et [sans projet](../observations/build-current/module-vectorize-current-v526-projectless-final.png), avec [manifeste d’empreintes](../observations/build-current/module-vectorize-current-v526-manifest.json)

Les captures du build ont été prises à 1600 × 1000 avec `gui-diagnostics`, un profil temporaire et une racine de registre synthétique isolée sous `%TEMP%`. Aucun dossier de production, média CapCut, plan, décision ou commande n’a été lu ou lancé.

## Intention

La liste d’images devient une bibliothèque dédiée; une grande scène centrale reçoit l’aperçu local de la photo sélectionnée; le panneau Inspecteur garde le profil et le prompt auprès des commandes qui en dépendent. L’état initial ne contient aucune photo, aucun aperçu, aucun précontrôle ni résultat, et la maquette n’en invente pas.

Le contraste sombre reprend les captures utilisateur. Le binaire de diagnostic a résolu le thème `Auto` en clair; le code doit continuer à suivre les réglages d’apparence existants, sans forcer un thème.

**Statut : implémentation native de l’état initial vérifiée visuellement en fixture liée et projectless.** Les trois zones, l’aperçu vide centré, l’avertissement et les sélecteurs natifs sont visibles; les formulaires, états avec média, précontrôle, exécution et résultat restent à vérifier. Le thème `Auto` est clair dans les captures du build, tandis que la maquette suit les captures sombres de référence; le code conserve le thème adaptatif.
