//! Comparaison de mots sans modèle : accents, pluriels, mots vides, synonymes `a|b`.

use std::collections::HashSet;

use crate::editing_studio::brand_logos::{BrandLogoEntry, brand_logos};
use crate::text_normalize::tokenize;

const STOP_WORDS: [&str; 34] = [
    "le", "la", "les", "l", "un", "une", "des", "de", "du", "d", "et", "ou", "a", "au", "aux",
    "en", "dans", "sur", "avec", "par", "pour", "qui", "que", "ce", "son", "sa", "ses", "the",
    "an", "of", "and", "in", "on", "with",
];

/// Marques dont le nom est aussi un mot courant : en tête de phrase, la majuscule ne prouve rien.
const AMBIGUOUS_BRANDS: [&str; 4] = ["make", "notion", "stripe", "python"];

fn stem(token: &str) -> String {
    let plural = token.len() > 3 && (token.ends_with('s') || token.ends_with('x'));
    if plural {
        token[..token.len() - 1].to_owned()
    } else {
        token.to_owned()
    }
}

pub fn significant_stems(text: &str) -> Vec<String> {
    tokenize(text)
        .iter()
        .filter(|token| !STOP_WORDS.contains(&token.as_str()))
        .map(|token| stem(token))
        .collect()
}

pub fn stem_set<'a>(texts: impl IntoIterator<Item = &'a str>) -> HashSet<String> {
    texts
        .into_iter()
        .flat_map(significant_stems)
        .collect()
}

/// Vrai si une des variantes `a|b|c` est entièrement présente.
pub fn term_present(term: &str, haystack: &HashSet<String>) -> bool {
    term.split('|').any(|variant| {
        let stems = significant_stems(variant);
        !stems.is_empty() && stems.iter().all(|token| haystack.contains(token))
    })
}

pub fn brand_of_term(term: &str) -> Option<&'static BrandLogoEntry> {
    let tokens = tokenize(term);
    brand_logos().iter().find(|brand| {
        let name = tokenize(brand.display_name);
        !name.is_empty() && tokens.windows(name.len()).any(|window| window == name.as_slice())
    })
}

/// Marques de la bibliothèque citées dans la phrase, casse respectée (« Make », pas « make »).
pub fn cited_brands(sentence: &str) -> Vec<&'static BrandLogoEntry> {
    brands_in(sentence, &|brand| !AMBIGUOUS_BRANDS.contains(&brand.slug))
}

/// Comme `cited_brands`, mais un nom ambigu compte aussi en tête de phrase quand la vidéo
/// parle déjà de cette marque (« Make compte des crédits »).
pub fn cited_brands_in_video(
    sentence: &str,
    video_brands: &HashSet<&str>,
) -> Vec<&'static BrandLogoEntry> {
    brands_in(sentence, &|brand| {
        !AMBIGUOUS_BRANDS.contains(&brand.slug) || video_brands.contains(brand.slug)
    })
}

fn brands_in(
    sentence: &str,
    counts_at_start: &dyn Fn(&BrandLogoEntry) -> bool,
) -> Vec<&'static BrandLogoEntry> {
    brand_logos()
        .iter()
        .filter(|brand| {
            sentence
                .match_indices(brand.display_name)
                .any(|(at, name)| {
                    let before = &sentence[..at];
                    let after = &sentence[at + name.len()..];
                    let whole_word = !before.chars().next_back().is_some_and(char::is_alphanumeric)
                        && !after.chars().next().is_some_and(char::is_alphanumeric);
                    let opens_sentence = before
                        .trim_end()
                        .chars()
                        .next_back()
                        .is_none_or(|c| matches!(c, '.' | '!' | '?' | '…' | '«' | '"'));
                    whole_word && (!opens_sentence || counts_at_start(brand))
                })
        })
        .collect()
}

/// La phrase porte un chiffre qui mérite d'être vu (15 %, 9 €, 750, « quinze pour cent »).
pub fn cites_key_figure(sentence: &str) -> bool {
    let chars: Vec<char> = sentence.chars().collect();
    let digits = chars.iter().filter(|c| c.is_ascii_digit()).count();
    let has_unit = chars.iter().any(|c| matches!(c, '%' | '€' | '$' | '£'));
    let long_number = sentence
        .split(|c: char| !c.is_ascii_digit())
        .any(|run| run.len() >= 2);
    let tokens = tokenize(sentence);
    let spoken_unit = tokens
        .windows(2)
        .any(|pair| pair[0] == "pour" && pair[1] == "cent")
        || tokens
            .iter()
            .any(|token| matches!(token.as_str(), "euro" | "euros" | "dollar" | "dollars"));
    long_number || (digits > 0 && has_unit) || spoken_unit
}

/// Recopie de la voix : même texte ou presque, au lieu d'une image décrite.
pub fn copies_sentence(shown: &str, sentence: &str) -> bool {
    let shown_tokens = tokenize(shown);
    if shown_tokens.len() < 5 {
        return false;
    }
    let sentence_tokens = tokenize(sentence);
    if sentence_tokens
        .windows(shown_tokens.len())
        .any(|window| window == shown_tokens.as_slice())
    {
        return true;
    }
    let left: HashSet<&String> = shown_tokens.iter().collect();
    let right: HashSet<&String> = sentence_tokens.iter().collect();
    let common = left.intersection(&right).count();
    common * 100 >= left.union(&right).count() * 85
}
