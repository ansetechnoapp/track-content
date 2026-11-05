from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).parent
base_path = root / '07-reference-texte-audio-compact.png'
regular = 'C:/Windows/Fonts/segoeui.ttf'
bold = 'C:/Windows/Fonts/segoeuib.ttf'


def canvas():
    image = Image.open(base_path).convert('RGB')
    draw = ImageDraw.Draw(image)

    def text(x, y, value, size=11, color='#dfe0e4', weight=False):
        draw.text((x, y), value, font=ImageFont.truetype(bold if weight else regular, size), fill=color)

    def box(x, y, width, height, fill='#1c1d22', outline='#393a42', radius=5):
        draw.rounded_rectangle((x, y, x + width, y + height), radius, fill=fill, outline=outline)

    def button(x, y, width, label, active=False, disabled=False):
        fill = '#12383c' if active else '#26272e'
        outline = '#216269' if active else '#393a42'
        box(x, y, width, 27, fill, outline)
        color = '#777982' if disabled else ('#00d8df' if active else '#e0e0e3')
        text(x + 7, y + 6, label, 11, color)

    # Keep the captured app frame, but replace the existing view selection and workspace.
    draw.rectangle((271, 121, 968, 158), fill='#151519')
    text(272, 126, 'Texte & audio', 12, '#b5b5bf')
    text(370, 126, 'Visuels du script', 12, '#00d8df')
    draw.line((370, 146, 508, 146), fill='#00d8df', width=2)
    draw.rectangle((263, 159, 979, 779), fill='#151519')
    return image, draw, text, box, button


def header(draw, text, button, status, send_label='Envoyer…', send_disabled=True, draft_actions_enabled=True, transfer_status='Séparée · aucun envoi'):
    text(272, 172, status, 10, '#a7a8b0')
    button(440, 164, 58, 'Annuler', disabled=not draft_actions_enabled)
    button(505, 164, 58, 'Rétablir', disabled=not draft_actions_enabled)
    button(570, 164, 79, 'Enregistrer', disabled=not draft_actions_enabled)
    text(659, 172, transfer_status, 10, '#a7a8b0')
    button(800, 164, 168, send_label, disabled=send_disabled)


def panel_tabs(draw, text, button, selected, hint):
    for x, label in [(272, 'Script'), (337, 'Aperçu'), (412, 'Détail')]:
        button(x, 226, {'Script': 58, 'Aperçu': 68, 'Détail': 65}[label], label, active=(label == selected))
    text(490, 234, hint, 10, '#a7a8b0')


def empty_timeline(draw, text, box, title, status, note):
    box(272, 567, 700, 211)
    text(283, 581, title, 11, '#00d8df', True)
    text(482, 582, status, 10, '#d7bd81')
    draw.rectangle((283, 608, 963, 626), fill='#090a0d')
    for x, label in [(405, '0 s'), (620, '2 s'), (835, '4 s')]:
        text(x, 610, label, 10, '#a8aab1')
        draw.line((x, 627, x, 768), fill='#30333b', width=1)
    for y, label in [(631, 'Passages'), (659, 'Voix repère'), (687, 'Visuels'), (715, 'À explorer')]:
        draw.rectangle((283, y, 963, y + 23), fill='#0c0d10')
        text(290, y + 4, label, 10, '#c3c5cb')
    text(405, 636, note, 10, '#a7a9b1')


# Local draft: semantic analysis can begin at project level, without a composition or voice.
image, d, t, box, button = canvas()
header(d, t, button, 'Diagnostic natif · brouillon local · r1', 'Envoyer…', True)
panel_tabs(d, t, button, 'Script', 'Éditable ici · aucune source de composition')
box(272, 264, 700, 278)
t(282, 277, 'BROUILLON LOCAL · SCRIPT ÉDITABLE', 11, '#00d8df', True)
t(805, 278, 'Modifié · r1', 10, '#e4c582')
box(284, 300, 675, 54, '#111216', '#353741')
t(296, 310, 'Un détail change tout.', 15)
t(284, 372, 'ANNOTATION DE SENS', 11, '#00d8df', True)
box(284, 395, 675, 49, '#263a40', '#47727a')
t(296, 402, 'Un détail change tout.', 12, '#e7e8eb', True)
t(296, 423, 'À valider : une révélation, pas une transformation littérale.', 10, '#c3c9ce')
t(284, 461, 'MOTS REPÈRES', 11, '#00d8df', True)
for x, width, label, active in [(284, 42, 'Un', False), (332, 82, 'détail', True), (421, 82, 'change', True), (510, 46, 'tout', False)]:
    box(x, 485, width, 27, '#31505a' if active else '#24262d', '#53808c' if active else '#41434d')
    t(x + 7, 492, label, 11, '#ecf0f2' if active else '#c2c5cc', active)
t(602, 493, 'Repères à vérifier · le passage reste l’unité visuelle', 10, '#a7a8b0')
box(272, 567, 700, 211)
t(283, 581, 'TIMELINE DES VISUELS', 11, '#00d8df', True)
t(482, 582, 'Plage locale · ~2,5–4 s', 10, '#d7bd81')
d.rectangle((283, 608, 963, 626), fill='#090a0d')
for x, label in [(405, '0 s'), (620, '2 s'), (835, '4 s')]:
    t(x, 610, label, 10, '#a8aab1')
    d.line((x, 627, x, 768), fill='#30333b', width=1)
for y, label in [(631, 'Passages'), (659, 'Voix repère'), (687, 'Visuels'), (715, 'À explorer')]:
    d.rectangle((283, y, 963, y + 23), fill='#0c0d10')
    t(290, y + 4, label, 10, '#c3c5cb')
box(674, 632, 161, 21, '#304c42', '#426c5c')
t(680, 636, 'Un détail change tout.', 10)
box(843, 716, 109, 21, '#4c422e', '#77633e')
t(849, 720, 'Gros plan à chercher', 9, '#efdaa8')
image.save(root / '12-analyse-semantique-compacte.png')


# Empty project-level illustration state: project selected, but no draft or source script.
image, d, t, box, button = canvas()
header(d, t, button, 'Diagnostic natif · aucun script', 'Envoyer…', True, False)
panel_tabs(d, t, button, 'Script', 'Commencer sans ouvrir ni modifier une composition')
box(272, 264, 700, 278)
t(293, 285, 'Aucun script préparé', 22, '#e0e0e4', True)
t(293, 326, 'Le projet actif suffit pour commencer à réfléchir aux visuels.', 13)
t(293, 349, 'Créez un brouillon local ou importez explicitement un script existant.', 12, '#b7bbc2')
button(293, 393, 214, 'Créer un brouillon ici', active=True)
button(518, 393, 236, 'Importer depuis une composition')
t(293, 450, 'L’import crée une copie versionnée ; le texte source reste intact.', 11, '#a7a9b1')
t(293, 470, 'Sans composition destination, l’envoi reste indisponible.', 11, '#a7a9b1')
empty_timeline(d, t, box, 'TIMELINE DES VISUELS', 'Vide · indépendante', 'Créez un brouillon pour préparer les premiers passages.')
image.save(root / '13-brouillon-sans-composition.png')


# Recovered transfer: reconcile the operation receipt before offering another insertion.
image, d, t, box, button = canvas()
header(d, t, button, 'Reprise · reçu confirmé · r1', 'Voir le reçu', False, False, 'Envoi confirmé')
panel_tabs(d, t, button, 'Aperçu', 'Envoi confirmé · les timelines restent indépendantes')
box(272, 264, 700, 278)
t(283, 277, 'ENVOI RÉCONCILIÉ', 11, '#74d1a1', True)
box(284, 300, 675, 96, '#20382d', '#426c5c')
t(298, 309, 'Opération retrouvée après interruption', 14, '#e5f3eb', True)
t(298, 333, 'Un clip cible existe déjà : aucun doublon n’a été inséré.', 12, '#d2e4d9')
t(298, 352, 'Copie cible vérifiée · asset A-3B · SHA-256 91ac…', 10, '#afc7b7')
t(298, 373, 'Reçu #TRF-7F2 retrouvé · édition interne déclarée · publication à vérifier', 9, '#afc7b7')
t(284, 407, 'DESTINATION CONFIRMÉE', 10, '#00d8df', True)
t(284, 427, 'Projet Diagnostic natif · Montage principal · révision r18', 11)
t(284, 449, 'Clip cible 84c2… · copie indépendante de la timeline locale', 10, '#b8bdc4')
button(284, 483, 230, 'Afficher la cible dans Montage vidéo')
button(523, 483, 194, 'Afficher dans Timeline')
button(722, 483, 76, 'Terminé')
t(284, 520, 'Après reprise, aucun Undo automatique : vérifier puis retirer le clip dans la composition.', 9, '#a7a9b1')
box(272, 567, 700, 211)
t(283, 581, 'TIMELINE DES VISUELS', 11, '#00d8df', True)
t(482, 582, 'Plage locale · 2,50–4,50 s', 10, '#d7bd81')
d.rectangle((283, 608, 963, 626), fill='#090a0d')
for x, label in [(405, '0 s'), (620, '2 s'), (835, '4 s')]:
    t(x, 610, label, 10, '#a8aab1')
    d.line((x, 627, x, 768), fill='#30333b', width=1)
for y, label in [(631, 'Passages'), (659, 'Voix repère'), (687, 'Visuels'), (715, 'À explorer')]:
    d.rectangle((283, y, 963, y + 23), fill='#0c0d10')
    t(290, y + 4, label, 10, '#c3c5cb')
box(674, 632, 216, 21, '#304c42', '#426c5c')
t(680, 636, 'Un détail change tout.', 10)
box(674, 688, 216, 20, '#315460', '#58858e')
t(680, 692, 'Vidéo A · local', 9, '#edf2f4')
image.save(root / '14-reprise-envoi-reconcilie.png')


# Stale source with repeated occurrences: keep the old mapping until a person reassigns it.
image, d, t, box, button = canvas()
header(d, t, button, 'Montage principal · C-07 · source r18', 'Réassocier…', False, False, 'Transfert bloqué')
panel_tabs(d, t, button, 'Script', 'r17 → r18 · script r1 → r2 · p-04 à revoir')
box(272, 264, 700, 278)
t(282, 277, 'SOURCE PÉRIMÉE · TEXTE SOURCE EN LECTURE SEULE', 10, '#e4c582', True)
box(284, 299, 675, 49, '#44352d', '#987459')
t(296, 305, 'Ancien passage p-04 · script r1 · occurrence 1/1', 9, '#f0d19d', True)
t(296, 322, 'Un détail change tout.', 12, '#f0e4d5')
t(284, 359, 'Texte courant r2 · deux occurrences candidates', 10, '#00d8df', True)
box(284, 381, 326, 52, '#263a40', '#47727a')
t(295, 386, 'Occurrence 1/2 · début du passage', 9, '#cbd6d9')
t(295, 403, 'Un détail change tout.', 11, '#f1f4f4', True)
box(620, 381, 339, 52, '#263a40', '#47727a')
t(631, 386, 'Occurrence 2/2 · passage répété', 9, '#cbd6d9')
t(631, 403, 'Un détail change tout.', 11, '#f1f4f4', True)
button(284, 447, 185, 'Associer occurrence 1')
button(478, 447, 185, 'Associer occurrence 2')
button(672, 447, 220, 'Association manuelle…')
t(284, 493, 'Aucun candidat ni temps ne bouge avant confirmation.', 10, '#a7a9b1')
box(272, 567, 700, 211)
t(283, 581, 'TIMELINE DES VISUELS', 11, '#00d8df', True)
t(482, 582, 'Plage locale · 2,50–4,00 s', 10, '#d7bd81')
d.rectangle((283, 608, 963, 626), fill='#090a0d')
for x, label in [(405, '0 s'), (620, '2 s'), (835, '4 s')]:
    t(x, 610, label, 10, '#a8aab1')
    d.line((x, 627, x, 768), fill='#30333b', width=1)
for y, label in [(631, 'Passages'), (659, 'Voix repère'), (687, 'Visuels'), (715, 'À explorer')]:
    d.rectangle((283, y, 963, y + 23), fill='#0c0d10')
    t(290, y + 4, label, 10, '#c3c5cb')
box(674, 632, 161, 21, '#4c422e', '#77633e')
t(680, 636, 'p-04 · à réassocier', 9, '#efdaa8')
box(674, 688, 161, 21, '#315460', '#58858e')
t(680, 692, 'Vidéo A · local', 9, '#edf2f4')
image.save(root / '15-source-a-reassocier.png')


# Indeterminate transfer outcome: do not expose retry until the target is reconciled.
image, d, t, box, button = canvas()
header(d, t, button, 'TRF-7F2 · résultat à vérifier', 'Vérifier…', False, False, 'À réconcilier')
panel_tabs(d, t, button, 'Aperçu', 'Réconciliation requise · nouvelle insertion bloquée')
box(272, 264, 700, 278)
t(283, 277, 'ENVOI À L’ÉTAT INDÉTERMINÉ', 11, '#efc082', True)
box(284, 300, 675, 79, '#44352d', '#987459')
t(298, 308, 'La session s’est interrompue pendant l’envoi.', 13, '#f4e4cc', True)
t(298, 332, 'Aucun reçu fiable : la copie du placement unique peut avoir commencé.', 11, '#f0d19d')
t(298, 352, 'Ne pas relancer tant que la cible n’a pas été vérifiée.', 10, '#f0d19d')
t(284, 398, 'OPÉRATION ET DESTINATION', 10, '#00d8df', True)
t(284, 419, 'TRF-7F2 · Diagnostic natif · Montage principal · précontrôle r17', 10)
t(284, 443, 'Candidats et placements locaux conservés ; aucun nouvel envoi.', 10, '#b8bdc4')
button(284, 476, 191, 'Réconcilier la cible', active=True)
button(485, 476, 171, 'Ouvrir la composition')
button(666, 476, 85, 'Fermer')
button(759, 476, 151, 'Réessayer', disabled=True)
t(284, 518, 'Si le résultat reste ambigu, bloquer le transfert et demander une résolution.', 9, '#a7a9b1')
box(272, 567, 700, 211)
t(283, 581, 'TIMELINE DES VISUELS', 11, '#00d8df', True)
t(482, 582, 'Plage locale · 2,50–4,50 s', 10, '#d7bd81')
d.rectangle((283, 608, 963, 626), fill='#090a0d')
for x, label in [(405, '0 s'), (620, '2 s'), (835, '4 s')]:
    t(x, 610, label, 10, '#a8aab1')
    d.line((x, 627, x, 768), fill='#30333b', width=1)
for y, label in [(631, 'Passages'), (659, 'Voix repère'), (687, 'Visuels'), (715, 'À explorer')]:
    d.rectangle((283, y, 963, y + 23), fill='#0c0d10')
    t(290, y + 4, label, 10, '#c3c5cb')
box(674, 632, 161, 21, '#304c42', '#426c5c')
t(680, 636, 'Un détail change tout.', 10)
t(674, 692, 'Vidéo A · fichier conservé', 10, '#c9d9df')
image.save(root / '16-envoi-a-reconcilier.png')


# Receipt details expose the target-owned asset identity and verified copy hash.
image, d, t, box, button = canvas()
header(d, t, button, 'Diagnostic natif · reçu #TRF-7F2', 'Afficher la cible…', False, False, 'Envoi confirmé')
panel_tabs(d, t, button, 'Détail', 'Reçu vérifiable · copie cible indépendante')
box(272, 264, 700, 278)
t(282, 277, 'REÇU DE TRANSFERT · CONFIRMÉ', 11, '#74d1a1', True)
t(284, 305, 'OPÉRATION ET SOURCE', 10, '#00d8df', True)
t(284, 324, 'TRF-7F2 · 1 clip · illustration locale r1', 10)
t(284, 344, 'Diagnostic natif · source C-03/r18 · script r1 · p-04/occ. 1 · asset D9A1…', 8, '#b8bdc4')
t(284, 368, 'SHA-256 source', 9, '#aeb6c0', True)
t(284, 385, '91ac4ee8f33d73a0c217e6b996aecb91c8ca7b512f10d13f5e7a4c8391ac5e20', 9, '#dfe0e4')
t(284, 409, 'DESTINATION ET COPIE', 10, '#00d8df', True)
t(284, 428, 'Montage principal · C-07 · r18 · clip 84c2…', 10)
t(284, 448, 'Asset cible a3b1f2d0-0c7b-49a2-8c92-efc066e1a3b1', 9, '#dfe0e4')
t(284, 468, 'editing-studio/<projet>/compositions/C-07/assets/a3b1f2d0.mp4', 8, '#b8bdc4')
t(284, 488, 'SHA-256 cible identique · copie vérifiée · usage : édition interne', 9, '#afc7b7')
t(284, 510, '25 i/s · source 00:12–00:14 → local 02,50–04,50 → cible 02,52–04,52 s (+20 ms).', 9, '#b8bdc4')
t(284, 528, 'Déclaration non certifiée · publication à vérifier · Undo seulement si cette opération est en tête.', 8, '#a7a9b1')
box(272, 567, 700, 211)
t(283, 581, 'TIMELINE DES VISUELS', 11, '#00d8df', True)
t(482, 582, 'Plage locale · 2,50–4,50 s', 10, '#d7bd81')
d.rectangle((283, 608, 963, 626), fill='#090a0d')
for x, label in [(405, '0 s'), (620, '2 s'), (835, '4 s')]:
    t(x, 610, label, 10, '#a8aab1')
    d.line((x, 627, x, 768), fill='#30333b', width=1)
for y, label in [(631, 'Passages'), (659, 'Voix repère'), (687, 'Visuels'), (715, 'À explorer')]:
    d.rectangle((283, y, 963, y + 23), fill='#0c0d10')
    t(290, y + 4, label, 10, '#c3c5cb')
box(674, 632, 216, 21, '#304c42', '#426c5c')
t(680, 636, 'Un détail change tout.', 10)
box(674, 688, 216, 20, '#315460', '#58858e')
t(680, 692, 'Vidéo A · local', 9, '#edf2f4')
image.save(root / '17-detail-recu-transfert.png')


# Search through existing project media routes: results are references until source rights are checked.
image, d, t, box, button = canvas()
header(d, t, button, 'Diagnostic natif · recherche p-04', 'Retour au brouillon', False, False)
panel_tabs(d, t, button, 'Détail', 'Résultats fictifs · disponibilité à revérifier')
box(272, 264, 700, 278)
t(282, 277, 'RECHERCHE DE MÉDIAS POUR L’INTENTION', 10, '#00d8df', True)
box(284, 298, 675, 34, '#111216', '#353741')
t(296, 307, 'femme qui court en ville · requête modifiable', 11, '#e0e1e5')
t(284, 338, 'Routes média du projet · précontrôle obligatoire à chaque recherche', 9, '#b8bdc4')
box(284, 355, 675, 47, '#263a40', '#47727a')
t(296, 360, 'Femme qui court en ville', 11, '#e7e8eb', True)
t(296, 380, 'Pexels · vidéo · page source · licence/usage à vérifier', 9, '#c3c9ce')
button(816, 365, 128, 'Ouvrir la source')
box(284, 410, 675, 47, '#1c1d22', '#393a42')
t(296, 415, 'Femme courant en ville · image fixe', 11, '#e7e8eb', True)
t(296, 435, 'Openverse · CC0/PDM indexé · original à vérifier', 9, '#c3c9ce')
button(816, 420, 128, 'Ouvrir la source')
t(284, 466, 'Résultats = références : aucun fichier n’est téléchargé automatiquement.', 9, '#e4c582')
button(284, 487, 156, 'Garder la référence', active=True)
button(449, 487, 145, 'Acquérir le média…', disabled=True)
t(606, 495, 'Acquisition après vérification de la page et de l’usage.', 8, '#a7a9b1')
box(272, 567, 700, 211)
t(283, 581, 'TIMELINE DES VISUELS', 11, '#00d8df', True)
t(482, 582, 'Plage locale · ~2,5–4 s', 10, '#d7bd81')
d.rectangle((283, 608, 963, 626), fill='#090a0d')
for x, label in [(405, '0 s'), (620, '2 s'), (835, '4 s')]:
    t(x, 610, label, 10, '#a8aab1')
    d.line((x, 627, x, 768), fill='#30333b', width=1)
for y, label in [(631, 'Passages'), (659, 'Voix repère'), (687, 'Visuels'), (715, 'À explorer')]:
    d.rectangle((283, y, 963, y + 23), fill='#0c0d10')
    t(290, y + 4, label, 10, '#c3c5cb')
box(674, 632, 161, 21, '#304c42', '#426c5c')
t(680, 636, 'Un détail change tout.', 10)
t(405, 636, '~2,5–4 s · estimé', 9, '#b6bcc3')
box(674, 716, 161, 21, '#4c422e', '#77633e')
t(680, 720, 'Femme qui court', 9, '#efdaa8')
image.save(root / '18-recherche-medias.png')

# Safe retry after interruption: no target receipt or mutation exists, and the
# exact source and target revisions still match the frozen operation.
image, d, t, box, button = canvas()
header(d, t, button, 'Reprise sûre · TRF-7F2 · r1', 'Envoyer…', True, False, 'Aucune insertion cible')
panel_tabs(d, t, button, 'Aperçu', 'Même opération · cible et brouillon distincts')
box(272, 264, 700, 278)
t(283, 277, 'REPRISE POSSIBLE · AUCUN EFFET CIBLE', 11, '#e4c582', True)
box(284, 300, 675, 88, '#302c20', '#74623d')
t(298, 309, 'Aucun reçu ni clip cible pour TRF-7F2.', 13, '#f0e2b9', True)
t(298, 333, 'Fichier retrouvé · SHA-256 concordant · copie prête.', 10, '#dfd3ad')
t(298, 353, 'Montage principal · révision r18 toujours attendue.', 10, '#dfd3ad')
t(284, 405, 'CHOISIR LA SUITE', 10, '#00d8df', True)
t(284, 425, 'Reprendre garde le même identifiant et n’insère qu’un seul clip.', 10)
button(284, 474, 204, 'Reprendre cet envoi', active=True)
button(498, 474, 178, 'Annuler sans insertion')
t(284, 516, 'L’annulation est durable ; le brouillon et sa timeline restent intacts.', 9, '#a7a9b1')
box(272, 567, 700, 211)
t(283, 581, 'TIMELINE DES VISUELS', 11, '#00d8df', True)
t(482, 582, 'Plage locale · 2,50–4,50 s', 10, '#d7bd81')
d.rectangle((283, 608, 963, 626), fill='#090a0d')
for x, label in [(405, '0 s'), (620, '2 s'), (835, '4 s')]:
    t(x, 610, label, 10, '#a8aab1')
    d.line((x, 627, x, 768), fill='#30333b', width=1)
for y, label in [(631, 'Passages'), (659, 'Voix repère'), (687, 'Visuels'), (715, 'À explorer')]:
    d.rectangle((283, y, 963, y + 23), fill='#0c0d10')
    t(290, y + 4, label, 10, '#c3c5cb')
box(674, 632, 216, 21, '#304c42', '#426c5c')
t(680, 636, 'Un détail change tout.', 10)
box(674, 688, 216, 20, '#315460', '#58858e')
t(680, 692, 'Vidéo A · local', 9, '#edf2f4')
image.save(root / '19-reprise-sans-effet-cible.png')

# Confirmed cancellation before the target transaction.
image, d, t, box, button = canvas()
header(d, t, button, 'Envoi annulé · TRF-7F2 · r1', 'Envoyer…', True, False, 'Aucune insertion cible')
panel_tabs(d, t, button, 'Aperçu', 'Annulation confirmée · aucune piste d’envoi')
box(272, 264, 700, 278)
t(283, 277, 'ANNULÉ SANS INSERTION', 11, '#b8bdc4', True)
box(284, 300, 675, 88, '#202329', '#4b4e57')
t(298, 309, 'TRF-7F2 a été arrêté avant le commit cible.', 13, '#e0e2e6', True)
t(298, 333, 'Aucun clip ni reçu n’a été créé dans Montage principal.', 10, '#c8cbd0')
t(298, 353, 'La copie temporaire a été vérifiée puis retirée.', 10, '#aeb3bc')
t(284, 405, 'VOTRE BROUILLON EST CONSERVÉ', 10, '#00d8df', True)
t(284, 425, 'Le passage, le candidat, sa provenance et le placement restent disponibles.', 10)
button(284, 474, 180, 'Retour au brouillon', active=True)
button(474, 474, 207, 'Préparer un nouvel envoi')
t(284, 516, 'Un nouvel envoi reçoit un nouvel identifiant après précontrôle.', 9, '#a7a9b1')
box(272, 567, 700, 211)
t(283, 581, 'TIMELINE DES VISUELS', 11, '#00d8df', True)
t(482, 582, 'Plage locale · 2,50–4,50 s', 10, '#d7bd81')
d.rectangle((283, 608, 963, 626), fill='#090a0d')
for x, label in [(405, '0 s'), (620, '2 s'), (835, '4 s')]:
    t(x, 610, label, 10, '#a8aab1')
    d.line((x, 627, x, 768), fill='#30333b', width=1)
for y, label in [(631, 'Passages'), (659, 'Voix repère'), (687, 'Visuels'), (715, 'À explorer')]:
    d.rectangle((283, y, 963, y + 23), fill='#0c0d10')
    t(290, y + 4, label, 10, '#c3c5cb')
box(674, 632, 216, 21, '#304c42', '#426c5c')
t(680, 636, 'Un détail change tout.', 10)
box(674, 688, 216, 20, '#315460', '#58858e')
t(680, 692, 'Vidéo A · local', 9, '#edf2f4')
image.save(root / '20-annule-sans-insertion.png')

# The receipt proves a past insertion even when the target clip was later
# removed. Never replay that operation; a new copy is a separate decision.
image, d, t, box, button = canvas()
header(d, t, button, 'Reçu #TRF-7F2 · cible modifiée · r1', 'Afficher la cible…', False, False, 'Envoyé puis retiré')
panel_tabs(d, t, button, 'Détail', 'Reçu conservé · aucune restauration automatique')
box(272, 264, 700, 278)
t(283, 277, 'ENVOYÉ PUIS RETIRÉ DE LA CIBLE', 11, '#e4c582', True)
box(284, 300, 675, 88, '#302c20', '#74623d')
t(298, 309, 'TRF-7F2 confirme l’insertion du clip 84c2… à r18.', 13, '#f0e2b9', True)
t(298, 333, 'Ce clip est absent de la cible actuelle r19 (Undo ou suppression).', 10, '#dfd3ad')
t(298, 353, 'Le même identifiant ne sera jamais rejoué automatiquement.', 10, '#dfd3ad')
t(284, 405, 'LE BROUILLON ET LE REÇU SONT CONSERVÉS', 10, '#00d8df', True)
t(284, 425, 'Vérifiez la composition avant de préparer une nouvelle copie.', 10)
button(284, 474, 190, 'Ouvrir Montage vidéo')
button(484, 474, 218, 'Préparer une nouvelle copie…')
t(284, 516, 'Une nouvelle copie crée un identifiant distinct et peut réinsérer le média.', 9, '#a7a9b1')
box(272, 567, 700, 211)
t(283, 581, 'TIMELINE DES VISUELS', 11, '#00d8df', True)
t(482, 582, 'Plage locale · 2,50–4,50 s', 10, '#d7bd81')
d.rectangle((283, 608, 963, 626), fill='#090a0d')
for x, label in [(405, '0 s'), (620, '2 s'), (835, '4 s')]:
    t(x, 610, label, 10, '#a8aab1')
    d.line((x, 627, x, 768), fill='#30333b', width=1)
for y, label in [(631, 'Passages'), (659, 'Voix repère'), (687, 'Visuels'), (715, 'À explorer')]:
    d.rectangle((283, y, 963, y + 23), fill='#0c0d10')
    t(290, y + 4, label, 10, '#c3c5cb')
box(674, 632, 216, 21, '#304c42', '#426c5c')
t(680, 636, 'Un détail change tout.', 10)
box(674, 688, 216, 20, '#315460', '#58858e')
t(680, 692, 'Vidéo A · local', 9, '#edf2f4')
image.save(root / '21-transfert-retire-de-la-cible.png')

# The target clip can still exist while the editor has changed it. Keep both
# versions visible and never push the local plan over the user's target edits.
image, d, t, box, button = canvas()
header(d, t, button, 'Reçu #TRF-7F2 · cible retouchée · r1', 'Afficher la cible…', False, False, 'Envoyé puis modifié')
panel_tabs(d, t, button, 'Détail', 'Montage cible indépendant · aucun écrasement')
box(272, 264, 700, 278)
t(283, 277, 'ENVOYÉ PUIS RETOUCHÉ DANS LE MONTAGE', 11, '#e4c582', True)
box(284, 300, 675, 88, '#302c20', '#74623d')
t(298, 309, 'TRF-7F2 a créé le clip 84c2… dans la cible r18.', 13, '#f0e2b9', True)
t(298, 333, 'La cible r19 l’a déplacé à 05,10 s et raccourci à 1,4 s.', 10, '#dfd3ad')
t(298, 353, 'Ces retouches sont conservées; le même reçu ne les écrase pas.', 10, '#dfd3ad')
t(284, 405, 'TEMPS À COMPARER', 10, '#00d8df', True)
t(284, 425, 'Plan local : 02,50–04,50 s · cible actuelle : 05,10–06,50 s.', 10)
button(284, 474, 210, 'Afficher la cible dans Montage vidéo')
button(504, 474, 76, 'Terminé')
t(284, 516, 'Une nouvelle copie exige une action explicite et un nouvel identifiant.', 9, '#a7a9b1')
box(272, 567, 700, 211)
t(283, 581, 'TIMELINE DES VISUELS', 11, '#00d8df', True)
t(482, 582, 'Plage locale · 2,50–4,50 s', 10, '#d7bd81')
d.rectangle((283, 608, 963, 626), fill='#090a0d')
for x, label in [(405, '0 s'), (620, '2 s'), (835, '4 s')]:
    t(x, 610, label, 10, '#a8aab1')
    d.line((x, 627, x, 768), fill='#30333b', width=1)
for y, label in [(631, 'Passages'), (659, 'Voix repère'), (687, 'Visuels'), (715, 'À explorer')]:
    d.rectangle((283, y, 963, y + 23), fill='#0c0d10')
    t(290, y + 4, label, 10, '#c3c5cb')
box(674, 632, 216, 21, '#304c42', '#426c5c')
t(680, 636, 'Un détail change tout.', 10)
box(674, 688, 216, 20, '#315460', '#58858e')
t(680, 692, 'Vidéo A · local', 9, '#edf2f4')
image.save(root / '22-transfert-retouche-cible.png')

print('États compacts : brouillons, reprises, annulation, transferts modifiés/retirés, réconciliation, reçu détaillé et recherche médias générés.')
