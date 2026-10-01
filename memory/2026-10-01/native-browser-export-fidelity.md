# Fidélité de l’export navigateur pour Track Content Desktop

## Faits observés

- Le bouton d’export est monté sur le tableau de bord `/tools` et récupère les clés localStorage Track Content connues ainsi que les bases IndexedDB énumérables.
- Le stockage navigateur Desktop utilise des `File` (qui héritent de `Blob`) dans `track-production-drafts-v2`. Le sérialiseur précédent les ramenait à `Blob`, perdant leur nom et `lastModified`.
- Une transaction readonly distincte par object store pouvait mélanger des états successifs d’une même base pendant un export.
- Après l’ajout d’un marqueur `$type: "file"` dans le fixture d’import, `preview.embedded_binary_bytes` comptait `AQIDBA==` comme 6 octets au lieu de 4.

## Cause confirmée

- Le pont navigateur utilisait une transaction IndexedDB pour chaque store, et sérialisait `File` après le cas `Blob`.
- Le compteur Rust ne prenait la taille déclarée que pour `$type: "blob"`; toute autre valeur base64 utilisait `longueur × 3 / 4` sans retirer le padding `=`.
- Le helper de découverte localStorage absorbait les erreurs d’énumération, ce qui pouvait présenter un stockage inaccessible comme une archive vide.

## Résolution appliquée

- Lire tous les object stores d’une base dans une transaction readonly commune, puis fermer la base après la capture.
- Sérialiser les `File` en conservant leur type, leur nom, leur date de modification, leur MIME, leur taille et leurs octets. Préserver aussi les valeurs structurées prises en charge; interrompre l’export avec un message visible pour les cycles ou types non pris en charge.
- Faire échouer l’export si localStorage ou ses clés ne peuvent pas être lus; créer le Blob d’archive une seule fois et le transmettre à l’action de téléchargement.
- Faire compter les binaires par taille déclarée, avec un repli qui tient compte du padding base64; le test Rust d’import vérifie que les métadonnées File subsistent après extraction du contenu binaire.

## Prévention et validation

- L’export reste versionné `track-content-browser-storage-export` v1, limité à 512 Mio et n’écrit pas dans le stockage source.
- Tests ciblés navigateur simulé : 5/5 réussis pour la sérialisation, la conservation de File/Blob, le filtre des clés, la transaction commune par base et le format v1.
- `pnpm exec tsc --noEmit` réussit. La suite Rust native réussit avec 85 tests passés et 1 test réel D1 ignoré; l’import navigateur ciblé valide l’empreinte du média, l’idempotence, les métadonnées File et l’archive source inchangée.
- Aucune archive réelle n’a été récupérée depuis un profil navigateur; l’export historique doit encore être apporté à Desktop pour la validation sur données utilisateur.
