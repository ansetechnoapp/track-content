# Production commune — 31 août 2026

Snapshot technique du 31 août 2026 sur les contrats et la persistance des données de production. Les références d’interface de ce document décrivent l’état historique; la surface de travail actuelle est `/tools`, selon `AGENTS.md`. L’ancien audit technique ne fait plus partie du parcours utilisateur.

## Contrats et responsabilités

- thought-tree.ts : idées, variantes, sources, observations. D1 content_ideas contient le champ tree, sans nouvelle bibliothèque de stockage.
- content-production.ts : projet, scènes, images, étapes ; schemaVersion 2, revision serveur, origin.
- production-workflow.ts : essais immuables, empreintes des entrées, médias, décisions humaines, sélection par scène, apprentissages, packs, dépendances du montage final.
- workspace-store.ts : source commune des trois pages, brouillons IndexedDB par compte, sauvegarde différée, notifications BroadcastChannel et secours storage, fusion à trois versions et conflit explicite.
- repositories : document JSON borné dans D1. L’écriture compare la révision dans SQL ; la sauvegarde de la révision précédente, la mutation et son reçu sont atomiques. Vingt révisions sont retenues ; aucune taille illimitée n’est promise. Aucune sauvegarde mémoire ne se fait passer pour D1.
- actions métier : routes commands ; les PUT des pages ne peuvent ni fabriquer ni écraser le registre d’essais/médias/décisions.
- fichiers : service Node existant sur 127.0.0.1:8788, namespace production-media, propriétaire haché et identifiants opaques. Import borné, signature de format, décodage de contrôle FFmpeg, durée/dimensions, SHA-256 ; aucune fonction de montage ajoutée.
- archives : ZIP non compressé, CRC et empreintes contrôlés. Les médias sont déjà compressés. Restauration dans une nouvelle identité ; aucun écrasement. Formats et chemins contrôlés, volume borné.
- accès : requireRequestUser sur toutes les routes. Les médias ne sont disponibles qu’au propriétaire du projet. Le service Node refuse Origin et Sec-Fetch-Site et exige le marqueur interne ; il fait confiance aux autres processus locaux, ce qui n’est pas une isolation contre un logiciel malveillant sur l’ordinateur.

## Migration et conservation

Les anciennes données navigateur sont importées uniquement pour local-dev-user après identification. Deux documents divergents donnent une copie récupérée, pas un choix fondé uniquement sur l’horloge. Les anciennes clés ne sont pas effacées. Les données fictives du Deck ne deviennent pas des preuves de production.

Le projet rénovation historique comportait sept scènes et douze images avec plusieurs associations incohérentes. Son découpage a été aligné explicitement sur les douze scènes des prompts, après sauvegarde ZIP. Le parseur ne remplace plus automatiquement les fichiers et prompts personnalisés par ceux du modèle.

## Exploitation sans budget

pnpm run dev démarre le projet et les services locaux. Aucun npm, abonnement, nouveau fournisseur ni carte bancaire. Le montage reste dans CapCut.

D1 de développement est local. Un déploiement distant de l’interface ne donne pas accès aux fichiers de cet ordinateur. Il faut concevoir et autoriser séparément le transport des octets avant de revendiquer une utilisation multi-appareil.

Limites : 256 Mo/import, 512 Mo/archive, 1,1,5 Mo/projet. Les reçus d’écriture et fichiers orphelins issus d’une panne ne sont pas purgés automatiquement ; leur nettoyage doit être un outil explicite avec aperçu, sauvegarde et vérification des références. Ne pas supprimer à l’aveugle le répertoire work/production-media.

## Vérification

- pnpm run typecheck
- pnpm run build
- node --experimental-strip-types --test tests/*.test.mjs tests/*.test.ts
- node --experimental-strip-types tools/verify-production.mjs : contre localhost:3100 ; crée uniquement des dossiers de test, exporte/restaure une fixture technique puis archive les dossiers.
- Contrôles navigateur : transfert vers le projet existant, contexte conservé, mutations entre onglets, vrais lecteurs et validations.

## Priorités ultérieures et seuils

1. Conserver une sauvegarde hors machine avant tout changement d’hébergement ou nettoyage.
2. Si les historiques approchent 1,5 Mo, séparer essais, médias et événements en tables normalisées, avec migration vérifiée et export préalable ; l’interface métier reste inchangée.
3. Si un second poste est nécessaire, choisir explicitement le transport gratuit et privé des médias ; ne pas prétendre que BroadcastChannel traverse les appareils.
4. Intégrer les modules historiques voix/captures/Control Room par leurs identifiants et contrats propres ; ne pas leur injecter des états approximatifs.
5. Ajouter des API de génération uniquement après vérification de leur accès gratuit, de leurs conditions et de l’autorisation ; le fonctionnement manuel reste disponible.

## Résultat de recette de cette livraison

100 tests de régression réussis ; compilation et contrôle TypeScript réussis. Parcours HTTP complet testé deux fois avec un MP4 technique : import, empreinte, lecture partielle, décision, apprentissage, pack et restauration ZIP. Contrôles supplémentaires : restauration JSON sans validations fictives, historique, origine externe refusée, JSON invalide refusé. Dans le navigateur : conflit réel entre deux onglets, résolution propagée, import par sélecteur de fichier, lecture vidéo décodée et apprentissage visible dans l’arbre. Les projets de test sont archivés.
