use super::VoiceProvider;
use serde::{Deserialize, Serialize};

pub const GEMINI_OFFICIAL_INLINE_TAGS: &[&str] = &[
    "<short pause>",
    "<long pause>",
    "<breath>",
    "<heavy breath>",
    "<exhales>",
    "<sigh>",
    "<laugh>",
    "<chuckle>",
    "<cough>",
    "<gasp>",
    "<pant>",
    "<throat-clearing>",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceOralAudit {
    pub score: u8,
    pub long_sentence_count: usize,
    pub inline_tag_count: usize,
    pub stripped_incompatible_tags: usize,
    pub style_drift_risk: bool,
    pub warnings: Vec<String>,
}

fn markdown_links_to_labels(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0;
    while cursor < bytes.len() {
        if bytes[cursor] == b'['
            && let Some(label_end) = text[cursor + 1..].find(']')
        {
            let label_end = cursor + 1 + label_end;
            if text.as_bytes().get(label_end + 1) == Some(&b'(')
                && let Some(url_end) = text[label_end + 2..].find(')')
            {
                let url_end = label_end + 2 + url_end;
                output.push_str(&text[cursor + 1..label_end]);
                cursor = url_end + 1;
                continue;
            }
        }
        let ch = text[cursor..].chars().next().expect("cursor stays on a char boundary");
        output.push(ch);
        cursor += ch.len_utf8();
    }
    output
}

fn normalize_brackets(text: &str, provider: VoiceProvider) -> String {
    let bytes = text.as_bytes();
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0;
    while cursor < bytes.len() {
        if bytes[cursor] == b'['
            && let Some(relative_end) = text[cursor + 1..].find(']')
        {
            let end = cursor + 1 + relative_end;
            let marker = text[cursor + 1..end].trim().to_ascii_lowercase();
            let replacement = match marker.as_str() {
                "pause" | "pause courte" => match provider {
                    VoiceProvider::Gemini => "<short pause>",
                    VoiceProvider::EdgeTts => "\n",
                },
                "pause longue" => match provider {
                    VoiceProvider::Gemini => "<long pause>",
                    VoiceProvider::EdgeTts => "\n\n",
                },
                _ => "",
            };
            output.push_str(replacement);
            cursor = end + 1;
            continue;
        }
        let ch = text[cursor..].chars().next().expect("cursor stays on a char boundary");
        output.push(ch);
        cursor += ch.len_utf8();
    }
    output
}

fn normalize_angle_tags(text: &str, provider: VoiceProvider) -> String {
    let bytes = text.as_bytes();
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0;
    while cursor < bytes.len() {
        if bytes[cursor] == b'<'
            && let Some(relative_end) = text[cursor + 1..].find('>')
        {
            let end = cursor + 1 + relative_end;
            let original = &text[cursor..=end];
            let normalized = original.to_ascii_lowercase();
            if let Some(official) = GEMINI_OFFICIAL_INLINE_TAGS
                .iter()
                .find(|tag| **tag == normalized)
            {
                match provider {
                    VoiceProvider::Gemini => output.push_str(official),
                    VoiceProvider::EdgeTts => match *official {
                        "<short pause>" => output.push_str("... "),
                        "<long pause>" => output.push_str("\n\n"),
                        _ => {}
                    },
                }
            }
            cursor = end + 1;
            continue;
        }
        let ch = text[cursor..].chars().next().expect("cursor stays on a char boundary");
        output.push(ch);
        cursor += ch.len_utf8();
    }
    output
}

fn remove_ipa_notation(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0;
    while cursor < bytes.len() {
        if bytes[cursor] == b'/'
            && let Some(relative_end) = text[cursor + 1..].find('/')
        {
            let end = cursor + 1 + relative_end;
            let inside = &text[cursor + 1..end];
            let previous = text[..cursor].chars().next_back();
            let starts_notation = previous.is_none_or(|ch| {
                ch.is_whitespace() || (!ch.is_alphanumeric() && ch != '/')
            });
            let looks_like_ipa = inside.chars().any(char::is_alphabetic)
                && inside.chars().count() <= 40
                && !inside.chars().any(|ch| {
                    matches!(ch, '\n' | '\r' | '.' | '?' | '!' | ',' | ';')
                });
            if starts_notation && looks_like_ipa {
                cursor = end + 1;
                continue;
            }
        }
        let ch = text[cursor..].chars().next().expect("cursor stays on a char boundary");
        output.push(ch);
        cursor += ch.len_utf8();
    }
    output
}

fn normalize_spacing(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut spaces = false;
    let mut newlines = 0;
    for ch in text.trim().chars() {
        if ch == '\n' {
            spaces = false;
            newlines += 1;
            if newlines <= 2 {
                output.push('\n');
            }
        } else if ch.is_whitespace() {
            if newlines == 0 {
                spaces = true;
            }
        } else {
            if spaces && !output.is_empty() && !output.ends_with('\n') {
                output.push(' ');
            }
            spaces = false;
            newlines = 0;
            output.push(ch);
        }
    }
    output.trim().to_owned()
}

fn normalize_double_quotes(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut previous_quote = None;
    for ch in text.chars() {
        let quote = matches!(ch, '"' | '“' | '”' | '«' | '»' | '\'');
        if quote && previous_quote == Some(ch) {
            continue;
        }
        previous_quote = quote.then_some(ch);
        output.push(ch);
    }
    output
}

fn fix_french_asml(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0;
    while let Some(relative) = text[cursor..].to_ascii_lowercase().find("que asml") {
        let start = cursor + relative;
        output.push_str(&text[cursor..start]);
        output.push_str("qu'ASML");
        cursor = start + "que ASML".len();
    }
    output.push_str(&text[cursor..]);
    output
}

pub fn prepare_text_for_provider(raw: &str, provider: VoiceProvider) -> String {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let mut cleaned = line.trim();
        if matches!(cleaned, "---" | "***" | "___") {
            continue;
        }
        for prefix in ["### ", "## ", "# ", "- ", "* ", "• ", "> "] {
            if let Some(rest) = cleaned.strip_prefix(prefix) {
                cleaned = rest.trim_start();
                break;
            }
        }
        lines.push(cleaned);
    }
    let text = lines.join("\n");
    let text = markdown_links_to_labels(&text);
    let text = text
        .replace("**", "")
        .replace("__", "")
        .replace(['`', '*'], "");
    let text = normalize_brackets(&text, provider);
    let text = normalize_angle_tags(&text, provider);
    let text = remove_ipa_notation(&text);
    let text = fix_french_asml(&text);
    normalize_spacing(&normalize_double_quotes(&text))
}

fn count_angle_tags(text: &str) -> usize {
    let mut count = 0;
    let mut cursor = 0;
    while let Some(relative_start) = text[cursor..].find('<') {
        let start = cursor + relative_start;
        let Some(relative_end) = text[start + 1..].find('>') else {
            break;
        };
        count += 1;
        cursor = start + relative_end + 2;
    }
    count
}

/// Plafond de mots par tour de parole d'un script Duo.
const DUO_MAX_TURN_WORDS: usize = 75;
/// Tics de complaisance interdits entre locuteurs d'un script Duo.
const DUO_FORBIDDEN_TICS: [&str; 4] = [
    "excellente question",
    "tout à fait",
    "c'est fascinant",
    "absolument",
];
/// Nombre de tours consécutifs de longueur voisine qui forme un ping-pong monotone.
const DUO_MONOTONE_RUN_TURNS: usize = 5;
/// Écart de longueur (en mots) sous lequel deux tours voisins sont jugés équivalents.
const DUO_MONOTONE_MAX_GAP_WORDS: usize = 5;
/// Part de parole maximale (en %) d'un seul locuteur.
const DUO_MAX_SPEAKER_SHARE_PERCENT: usize = 85;

struct DuoTurn {
    speaker: usize,
    words: usize,
    text: String,
}

fn spoken_word_count(text: &str) -> usize {
    text.split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count()
}

/// Découpe un script Duo en tours. Renvoie `None` sauf si `Locuteur 1:` et
/// `Locuteur 2:` (ou `Speaker 1:` / `Speaker 2:`) apparaissent tous les deux.
fn parse_duo_turns(raw_text: &str) -> Option<Vec<DuoTurn>> {
    let mut turns: Vec<DuoTurn> = Vec::new();
    let mut seen = [false; 2];
    for line in raw_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        let labelled = [
            ("locuteur 1:", 0),
            ("speaker 1:", 0),
            ("locuteur 2:", 1),
            ("speaker 2:", 1),
        ]
        .into_iter()
        .find_map(|(prefix, speaker)| {
            lower
                .strip_prefix(prefix)
                .map(|rest| (speaker, trimmed[trimmed.len() - rest.len()..].trim()))
        });
        match labelled {
            Some((speaker, spoken)) => {
                seen[speaker] = true;
                turns.push(DuoTurn {
                    speaker,
                    words: 0,
                    text: spoken.to_owned(),
                });
            }
            None => match turns.last_mut() {
                Some(turn) => {
                    turn.text.push(' ');
                    turn.text.push_str(trimmed);
                }
                None => turns.push(DuoTurn {
                    speaker: 0,
                    words: 0,
                    text: trimmed.to_owned(),
                }),
            },
        }
    }
    if !(seen[0] && seen[1]) {
        return None;
    }
    for turn in &mut turns {
        turn.words = spoken_word_count(&turn.text);
    }
    turns.retain(|turn| turn.words > 0);
    Some(turns)
}

/// Avertissements non bloquants propres aux scripts Duo; vide pour un texte solo.
fn duo_dialogue_warnings(raw_text: &str) -> Vec<String> {
    let Some(turns) = parse_duo_turns(raw_text) else {
        return Vec::new();
    };
    let mut warnings = Vec::new();

    let long_turns = turns
        .iter()
        .filter(|turn| turn.words > DUO_MAX_TURN_WORDS)
        .count();
    if long_turns > 0 {
        warnings.push(format!(
            "Duo : {long_turns} tour(s) dépassent {DUO_MAX_TURN_WORDS} mots; scinde-les avec une relance de l'autre locuteur."
        ));
    }

    let mut tics: Vec<&str> = Vec::new();
    for turn in &turns {
        let lowered = turn.text.to_lowercase().replace('\u{2019}', "'");
        for tic in DUO_FORBIDDEN_TICS {
            if lowered.contains(tic) && !tics.contains(&tic) {
                tics.push(tic);
            }
        }
    }
    if !tics.is_empty() {
        warnings.push(format!(
            "Duo : tic(s) de complaisance à supprimer ({}); prouve l'accord par un fait ajouté.",
            tics.iter()
                .map(|tic| format!("« {tic} »"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    let mut run = 1_usize;
    let mut longest_run = 1_usize;
    for pair in turns.windows(2) {
        if pair[0].words.abs_diff(pair[1].words) <= DUO_MONOTONE_MAX_GAP_WORDS {
            run += 1;
            longest_run = longest_run.max(run);
        } else {
            run = 1;
        }
    }
    if longest_run >= DUO_MONOTONE_RUN_TURNS {
        warnings.push(format!(
            "Duo : ping-pong monotone, {longest_run} tours consécutifs de longueur voisine (écart de {DUO_MONOTONE_MAX_GAP_WORDS} mots ou moins); alterne réplique brève et réplique longue."
        ));
    }

    let mut words_by_speaker = [0_usize; 2];
    for turn in &turns {
        words_by_speaker[turn.speaker] += turn.words;
    }
    let total_words = words_by_speaker[0] + words_by_speaker[1];
    let dominant_words = words_by_speaker[0].max(words_by_speaker[1]);
    if total_words > 0 && dominant_words * 100 > DUO_MAX_SPEAKER_SHARE_PERCENT * total_words {
        warnings.push(format!(
            "Duo : déséquilibre {}/{} entre les locuteurs (plafond {}/{}); redistribue la parole.",
            dominant_words * 100 / total_words,
            100 - dominant_words * 100 / total_words,
            DUO_MAX_SPEAKER_SHARE_PERCENT,
            100 - DUO_MAX_SPEAKER_SHARE_PERCENT
        ));
    }
    warnings
}

pub fn audit_text_for_voice(
    raw_text: &str,
    style: Option<&str>,
    provider: VoiceProvider,
) -> VoiceOralAudit {
    let cleaned = prepare_text_for_provider(raw_text, provider);
    let long_sentence_count = cleaned
        .split(['.', '!', '?', '\n'])
        .filter(|sentence| sentence.split_whitespace().count() > 32)
        .count();
    let inline_tag_count = count_angle_tags(raw_text);
    let incompatible_tags = raw_text
        .split('<')
        .skip(1)
        .filter_map(|part| part.split_once('>').map(|(tag, _)| tag))
        .filter(|tag| {
            !GEMINI_OFFICIAL_INLINE_TAGS
                .iter()
                .any(|official| official.eq_ignore_ascii_case(&format!("<{tag}>")))
        })
        .count();
    let without_markdown_links = markdown_links_to_labels(raw_text);
    let mut bracket_count = 0;
    let mut cursor = 0;
    while let Some(relative_start) = without_markdown_links[cursor..].find('[') {
        let start = cursor + relative_start;
        let Some(relative_end) = without_markdown_links[start + 1..].find(']') else {
            break;
        };
        let end = start + 1 + relative_end;
        let marker = without_markdown_links[start + 1..end]
            .trim()
            .to_ascii_lowercase();
        if !matches!(
            marker.as_str(),
            "pause" | "pause courte" | "pause longue"
        ) {
            bracket_count += 1;
        }
        cursor = end + 1;
    }
    let stripped_incompatible_tags = incompatible_tags + bracket_count;
    let mut score = 100_u8;
    let mut warnings = Vec::new();
    if long_sentence_count > 0 {
        score = score.saturating_sub((long_sentence_count.min(4) * 8) as u8);
        warnings.push(format!(
            "{long_sentence_count} phrase(s) dépassent 32 mots : raccourcis-les ou ajoute des virgules/pauses pour éviter un débit essoufflé."
        ));
    }
    if stripped_incompatible_tags > 0 {
        warnings.push(format!(
            "{stripped_incompatible_tags} balise(s) ou didascalie(s) incompatible(s) seront nettoyées automatiquement."
        ));
    }
    let mut style_drift_risk = false;
    if provider == VoiceProvider::Gemini
        && let Some(style) = style
    {
        if style.chars().count() > 140 {
            style_drift_risk = true;
            score = score.saturating_sub(15);
            warnings.push(
                "Consigne de style trop longue (> 140 car.) : risque de dérive vocale. Préfère vide ou 3–6 mots constants."
                    .to_owned(),
            );
        }
        let lower = style.to_ascii_lowercase();
        if [
            "quiet",
            "flat",
            "monotone",
            "careful",
            "no rush",
            "keep the same voice",
        ]
        .iter()
        .any(|word| lower.contains(word))
        {
            style_drift_risk = true;
            score = score.saturating_sub(10);
            warnings.push(
                "La consigne de style contient un terme qui peut réduire l'expressivité; préfère un style bref, positif et constant."
                    .to_owned(),
            );
        }
    }
    warnings.extend(duo_dialogue_warnings(raw_text));
    VoiceOralAudit {
        score,
        long_sentence_count,
        inline_tag_count,
        stripped_incompatible_tags,
        style_drift_risk,
        warnings,
    }
}

pub fn split_duo_text_into_parts(text: &str, style: Option<&str>) -> Vec<super::gemini_client::GeminiSynthesisPart> {
    let mut parts: Vec<super::gemini_client::GeminiSynthesisPart> = Vec::new();
    let mut current_speaker = "Locuteur 1";
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        let (speaker, spoken) = if let Some(rest) = lower
            .strip_prefix("locuteur 1:")
            .or_else(|| lower.strip_prefix("speaker 1:"))
        {
            current_speaker = "Locuteur 1";
            let offset = trimmed.len() - rest.len();
            (current_speaker, trimmed[offset..].trim())
        } else if let Some(rest) = lower
            .strip_prefix("locuteur 2:")
            .or_else(|| lower.strip_prefix("speaker 2:"))
        {
            current_speaker = "Locuteur 2";
            let offset = trimmed.len() - rest.len();
            (current_speaker, trimmed[offset..].trim())
        } else {
            (current_speaker, trimmed)
        };
        if spoken.is_empty() {
            continue;
        }
        if let Some(last) = parts.last_mut()
            && last.speaker.as_deref() == Some(speaker)
        {
            last.text.push('\n');
            last.text.push_str(spoken);
        } else {
            parts.push(super::gemini_client::GeminiSynthesisPart {
                text: spoken.to_owned(),
                style: style.map(str::to_owned),
                speaker: Some(speaker.to_owned()),
            });
        }
    }
    parts
}

