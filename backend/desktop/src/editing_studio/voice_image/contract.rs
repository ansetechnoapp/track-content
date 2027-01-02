//! Preuve 1 : chaque phrase dit ce qu'elle montre, avant toute recherche de média.

use std::collections::{HashMap, HashSet};

use super::words::{
    brand_of_term, cited_brands, cited_brands_in_video, cites_key_figure, copies_sentence, stem_set, term_present,
};
use super::{RepresentationMode as Mode, VoiceImageFinding, requires_visual};
use crate::editing_studio::{ScriptVisualDocument, ScriptVisualPassage, VisualTargetMedium};
use crate::text_normalize::{normalize_text, tokenize};

const MIN_RATIONALE_CHARS: usize = 20;
const MIN_SHOWN_TOKENS: usize = 2;
const MAX_CONTINUATIONS_IN_A_ROW: usize = 2;
const MAX_SAME_SHOWN: usize = 2;
/// Les parts ne veulent rien dire sur quelques phrases.
const MIN_PASSAGES_FOR_SHARES: usize = 8;
const MAX_TYPOGRAPHY_SHARE: f64 = 0.15;
const MAX_ABSTRACT_SHARE: f64 = 0.30;
const MAX_WITHOUT_IMAGE_SHARE: f64 = 0.15;

pub fn check_contracts(document: &ScriptVisualDocument) -> Vec<VoiceImageFinding> {
    if document.passages.is_empty() {
        return vec![VoiceImageFinding::global(
            "VISUALS_DOCUMENT_EMPTY",
            "Aucune phrase dans « Visuels du script » : rien ne relie la voix aux images. Lance `editing-studio script-visuals` puis renseigne `contract`.",
        )];
    }
    let video_brands: HashSet<&str> = document
        .passages
        .iter()
        .flat_map(|passage| cited_brands(&passage.text))
        .map(|brand| brand.slug)
        .collect();
    let mut findings = Vec::new();
    let mut continuation_run = 0usize;
    let mut previous_mode = None;
    let mut same_shown: HashMap<String, usize> = HashMap::new();
    for passage in document.passages.iter().filter(|p| requires_visual(p)) {
        check_passage(passage, &video_brands, &mut findings);
        let mode = passage.contract.mode;
        if mode == Mode::Continuation {
            continuation_run += 1;
            if previous_mode.is_none() || continuation_run > MAX_CONTINUATIONS_IN_A_ROW {
                findings.push(VoiceImageFinding::on(
                    passage,
                    "CONTINUATION_ABUSE",
                    "une continuation prolonge un vrai plan, deux phrases de suite au plus.",
                ));
            }
        } else {
            continuation_run = 0;
            let shown = normalize_text(&passage.contract.shown);
            if !shown.is_empty() {
                let count = same_shown.entry(shown).or_default();
                *count += 1;
                if *count > MAX_SAME_SHOWN {
                    findings.push(VoiceImageFinding::on(
                        passage,
                        "SHOWN_REPEATED",
                        "la même image est décrite pour plus de deux phrases : remplissage mécanique.",
                    ));
                }
            }
        }
        if mode == Mode::Typography && previous_mode == Some(Mode::Typography) {
            findings.push(VoiceImageFinding::on(
                passage,
                "TEXT_ONLY_TWICE",
                "deux écrans de texte seul se suivent.",
            ));
        }
        previous_mode = Some(mode);
    }
    check_shares(document, &mut findings);
    findings
}

fn check_passage(
    passage: &ScriptVisualPassage,
    video_brands: &HashSet<&str>,
    findings: &mut Vec<VoiceImageFinding>,
) {
    let contract = &passage.contract;
    let mut fail = |code: &str, message: String| {
        findings.push(VoiceImageFinding::on(passage, code, message));
    };
    let excerpt: String = passage.text.trim().chars().take(60).collect();
    if contract.mode == Mode::Unspecified {
        fail(
            "CONTRACT_MISSING",
            format!("« {excerpt} » ne dit pas ce qui est montré."),
        );
        return;
    }
    let justified = contract.rationale.trim().chars().count() >= MIN_RATIONALE_CHARS;
    if matches!(
        contract.mode,
        Mode::Metaphor | Mode::Typography | Mode::Continuation
    ) && !justified
    {
        fail(
            "RATIONALE_MISSING",
            format!("« {excerpt} » : ce choix indirect doit être justifié ({MIN_RATIONALE_CHARS} caractères)."),
        );
    }
    check_citations(passage, video_brands, &mut fail);
    if contract.mode == Mode::Continuation {
        return;
    }
    if tokenize(&contract.shown).len() < MIN_SHOWN_TOKENS {
        fail("SHOWN_MISSING", format!("« {excerpt} » : `shown` doit décrire l'image."));
    } else if contract.mode != Mode::Typography && copies_sentence(&contract.shown, &passage.text) {
        fail(
            "SHOWN_COPIES_VOICE",
            format!("« {excerpt} » : `shown` recopie la voix au lieu de décrire une image."),
        );
    }
    if contract.must_show.is_empty() {
        fail(
            "MUST_SHOW_MISSING",
            format!("« {excerpt} » : aucun élément à reconnaître à l'écran."),
        );
    }
    let trigger = tokenize(&contract.trigger_word);
    let sentence = tokenize(&passage.text);
    if trigger.is_empty() || !sentence.windows(trigger.len()).any(|w| w == trigger.as_slice()) {
        fail(
            "TRIGGER_WORD_ABSENT",
            format!("« {excerpt} » : le mot déclencheur « {} » n'est pas dit.", contract.trigger_word),
        );
    }
    if matches!(contract.mode, Mode::LiteralSubject | Mode::Action)
        && passage.target_medium == VisualTargetMedium::TextGraphic
    {
        fail(
            "WORD_INSTEAD_OF_IMAGE",
            format!("« {excerpt} » : un sujet ou une action se montre, il ne s'écrit pas."),
        );
    }
}

/// Une marque ou un chiffre dit à voix haute se voit, ou son absence est expliquée.
fn check_citations(
    passage: &ScriptVisualPassage,
    video_brands: &HashSet<&str>,
    fail: &mut impl FnMut(&str, String),
) {
    let contract = &passage.contract;
    let explained = stem_set([contract.rationale.as_str()]);
    for brand in cited_brands_in_video(&passage.text, video_brands) {
        let shown = contract
            .must_show
            .iter()
            .any(|term| brand_of_term(term).is_some_and(|found| found.slug == brand.slug));
        if !shown && !term_present(brand.display_name, &explained) {
            fail(
                "BRAND_NOT_SHOWN",
                format!("{} est cité mais absent de `must_show`.", brand.display_name),
            );
        }
    }
    let has_digit = |text: &str| text.chars().any(|c| c.is_ascii_digit());
    if cites_key_figure(&passage.text)
        && !contract.must_show.iter().any(|term| has_digit(term))
        && !has_digit(&contract.rationale)
    {
        fail(
            "FIGURE_NOT_SHOWN",
            "un chiffre est dit mais aucun chiffre n'est prévu dans `must_show`.".to_owned(),
        );
    }
}

fn check_shares(document: &ScriptVisualDocument, findings: &mut Vec<VoiceImageFinding>) {
    if document.passages.len() < MIN_PASSAGES_FOR_SHARES {
        return;
    }
    let weight = |passage: &ScriptVisualPassage| match (passage.start_us, passage.end_us) {
        (Some(start), Some(end)) if end > start => (end - start) as f64,
        _ => 1_000_000.0,
    };
    let total: f64 = document.passages.iter().map(weight).sum();
    let share = |keep: &dyn Fn(&ScriptVisualPassage) -> bool| {
        document.passages.iter().filter(|p| keep(p)).map(weight).sum::<f64>() / total
    };
    let limits: [(&str, f64, f64, &str); 3] = [
        (
            "TOO_MUCH_TEXT",
            share(&|p| requires_visual(p) && p.contract.mode == Mode::Typography),
            MAX_TYPOGRAPHY_SHARE,
            "de texte seul",
        ),
        (
            "TOO_ABSTRACT",
            share(&|p| {
                requires_visual(p) && matches!(p.contract.mode, Mode::Typography | Mode::Metaphor)
            }),
            MAX_ABSTRACT_SHARE,
            "de texte seul ou de métaphores",
        ),
        (
            "TOO_MANY_WITHOUT_IMAGE",
            share(&|p| !requires_visual(p)),
            MAX_WITHOUT_IMAGE_SHARE,
            "de phrases déclarées sans image",
        ),
    ];
    for (code, value, max, label) in limits {
        if value > max {
            findings.push(VoiceImageFinding::global(
                code,
                format!("{:.0} % {label} (maximum {:.0} %).", value * 100.0, max * 100.0),
            ));
        }
    }
}
