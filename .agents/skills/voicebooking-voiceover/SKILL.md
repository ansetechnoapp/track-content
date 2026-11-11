---
name: voicebooking-voiceover
description: Générer une voix off française avec VoiceBooking dans le navigateur CEF de Track Content; vérifier les voix et limites actuelles, puis importer l'audio par le flux officiel du Studio.
---

# Générateur de Voix Off VoiceBooking dans Track Content

Skill de production audio pour le logiciel Track Content, accessible dans **Studio de montage → Montage vidéo → Skills → Sites**.

## Références et règles transversales obligatoires
- **Lien direct du service** : `https://www.voicebooking.com/fr/generateur-voix-off-gratuit`
- **Navigateur autorisé** : Exclusivement le navigateur CEF embarqué dans le logiciel Track Content (voir `memory/agents/07-logiciel-de-bureau.md`, section *Collaboration dans le Studio et navigateur autorisé*). Les navigateurs externes (Chrome autonome, Edge, navigateurs de plugins...) sont formellement interdits.
- **Règle budgétaire** : Continuer seulement dans les limites du forfait sans paiement et d'un compte déjà disponible. Au 2026-11-11, la page officielle affiche un forfait gratuit limité à 1 projet, 3 téléchargements et 1 000 caractères; le forfait Bronze affiche 1 500 caractères et est payant. Vérifier les conditions actuelles avant chaque usage. Ne pas créer de compte, souscrire ni saisir un moyen de paiement sans demande explicite; voir `memory/agents/02-budget-automatisation.md`.

## Parcours d'utilisation

1. Utiliser uniquement le navigateur CEF de Track Content. Réutiliser la session existante; ne pas créer de compte ni ouvrir une nouvelle session sans demande explicite.
2. Vérifier la langue, les voix et les contrôles réellement proposés. Choisir selon la demande; ne pas imposer de nom ou de menu qui n'apparaît pas.
3. Vérifier le forfait, le compteur de caractères et les téléchargements disponibles avant d'envoyer du texte. Au 2026-11-11, la page officielle affiche 1 projet, 3 téléchargements et 1 000 caractères pour le forfait gratuit; le forfait Bronze, payant, affiche 1 500 caractères. Ces limites peuvent changer.
4. Coller le texte fourni sans le traduire ni le réécrire sauf demande. Si le texte dépasse la limite gratuite, planifier les segments en tenant compte du quota; ne pas souscrire ni demander un paiement.
5. Générer, écouter et télécharger seulement si le quota gratuit le permet. Si le site demande une formule payante, un moyen de paiement ou un compte non existant, arrêter et signaler le blocage.
6. Importer le fichier téléchargé par l'interface officielle du Studio (`import_composition_asset`). Si l'import échoue, arrêter; ne pas modifier SQLite, les assets ou la composition à la main.

## Procédure opératoire pour l'agent

1. **Extraction du texte** :
   - Récupérer le texte du clip ou du passage ciblé dans la composition active du Studio de montage, ou le script transmis dans la demande.
2. **Navigation et vérification** : Dans la surface CEF intégrée, ouvrir `https://www.voicebooking.com/fr/generateur-voix-off-gratuit`. Lire les options de langue et de voix, le forfait et les limites qui apparaissent dans la session actuelle.
3. **Saisie et génération** : Coller le texte fourni sans traduction implicite, respecter le compteur courant et le quota gratuit, écouter le résultat, puis télécharger seulement si le quota le permet.
4. **Import et vérification** : Importer le fichier téléchargé par l'interface officielle du Studio; vérifier l'asset, caler la voix sur la timeline et écouter la synchronisation. Si l'import échoue, arrêter; ne pas modifier SQLite, les assets ou la composition à la main.
