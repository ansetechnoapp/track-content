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

