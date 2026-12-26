//! Tableau CSV exporté par une plateforme : guillemets, séparateur, en-têtes, nombres et dates FR/EN.

use time::{Date, Month, OffsetDateTime};

pub struct CsvTable {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl CsvTable {
    /// Lit le texte d’un bloc : une légende entre guillemets peut contenir des retours à la ligne.
    pub fn parse(text: &str) -> Self {
        let text = text.trim_start_matches('\u{FEFF}');
        let mut rows = split_rows(text, delimiter(text)).into_iter();
        let headers = rows.next().unwrap_or_default();
        Self {
            headers: headers.iter().map(|header| normalize(header)).collect(),
            rows: rows.collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn header_line(&self) -> String {
        self.headers.join(", ")
    }

    /// Cherche l’en-tête exact, puis une expression entière. Un mot seul doit être l’en-tête
    /// complet : « views » ne désigne pas « profile views ».
    pub fn column(&self, aliases: &[&str]) -> Option<usize> {
        let find = |fits: &dyn Fn(&str, &str) -> bool| {
            aliases
                .iter()
                .find_map(|alias| self.headers.iter().position(|header| fits(header, alias)))
        };
        find(&|header, alias| header == alias).or_else(|| {
            find(&|header, alias| {
                alias.contains(' ') && format!(" {header} ").contains(&format!(" {alias} "))
            })
        })
    }

    pub fn texts(&self, column: Option<usize>) -> Vec<&str> {
        self.rows
            .iter()
            .map(|row| column.and_then(|index| row.get(index)).map_or("", String::as_str))
            .collect()
    }

    /// Nombres entiers : « 1,234 » vaut 1 234. Cellule vide ou illisible : `None`, jamais zéro.
    pub fn counts(&self, column: Option<usize>) -> Vec<Option<f64>> {
        self.texts(column).into_iter().map(|cell| number(cell, true)).collect()
    }

    /// L’unité est décidée pour toute la colonne : « 0.5 » à côté de « 42 » reste 0,5 %.
    pub fn percents(&self, column: Option<usize>) -> Vec<Option<f64>> {
        let cells = self.texts(column);
        let values: Vec<Option<f64>> = cells
            .iter()
            .map(|cell| number(cell.trim_end().trim_end_matches('%'), false))
            .collect();
        let ratios = !cells.iter().any(|cell| cell.contains('%'))
            && values.iter().flatten().all(|value| *value <= 1.0);
        let factor = if ratios { 100.0 } else { 1.0 };
        values
            .into_iter()
            .map(|value| value.map(|value| (value * factor * 100.0).round() / 100.0))
            .collect()
    }

    /// Durées en secondes : `18,5s`, `0:18`, `1:02:03` ou un nombre seul.
    pub fn seconds(&self, column: Option<usize>) -> Vec<Option<f64>> {
        self.texts(column).into_iter().map(seconds).collect()
    }

    /// Minuit UTC de chaque date. L’ordre jour/mois est déduit de toute la colonne ;
    /// s’il reste incertain, la date est inconnue plutôt que fausse.
    pub fn days(&self, column: Option<usize>, now_ms: i64) -> Vec<Option<i64>> {
        let today = OffsetDateTime::from_unix_timestamp(now_ms.div_euclid(1_000))
            .unwrap_or(OffsetDateTime::UNIX_EPOCH)
            .date();
        let cells: Vec<Vec<String>> = self
            .texts(column)
            .into_iter()
            .map(|cell| normalize(cell).split(' ').map(str::to_owned).collect())
            .collect();
        let above_12 = |index: usize| {
            cells.iter().any(|tokens| {
                tokens.len() >= 3
                    && leading_number(&tokens[0]).is_some_and(|first| first <= 31)
                    && leading_number(&tokens[index]).is_some_and(|value| (13..=31).contains(&value))
            })
        };
        let day_first = match (above_12(0), above_12(1)) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        };
        cells
            .iter()
            .map(|tokens| {
                let date = day(tokens, day_first, today)?;
                Some(date.midnight().assume_utc().unix_timestamp() * 1_000)
            })
            .collect()
    }
}

/// Séparateur le plus fréquent dans l’en-tête, hors guillemets.
fn delimiter(text: &str) -> char {
    let mut quoted = false;
    let mut counts = [(',', 0), (';', 0), ('\t', 0)];
    for ch in text.trim_start().chars() {
        match ch {
            '"' => quoted = !quoted,
            '\n' if !quoted => break,
            _ if !quoted => {
                for (candidate, count) in &mut counts {
                    *count += usize::from(*candidate == ch);
                }
            }
            _ => {}
        }
    }
    let mut best = counts[0];
    for candidate in counts {
        if candidate.1 > best.1 {
            best = candidate;
        }
    }
    best.0
}

fn split_rows(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().chain(['\n']).peekable();
    while let Some(ch) = chars.next() {
        // Un guillemet jamais refermé ne doit pas faire perdre la dernière ligne.
        let end_of_text = chars.peek().is_none();
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => quoted = true,
            _ if quoted && !end_of_text => cell.push(ch),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut cell).trim().to_owned());
                let finished = std::mem::take(&mut row);
                if finished.iter().any(|value| !value.is_empty()) {
                    rows.push(finished);
                }
            }
            _ if ch == delimiter => row.push(std::mem::take(&mut cell).trim().to_owned()),
            _ => cell.push(ch),
        }
    }
    rows
}

/// Minuscules sans accents ; la ponctuation devient une espace.
fn normalize(raw: &str) -> String {
    let plain: String = raw
        .to_lowercase()
        .chars()
        .map(|ch| match ch {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' | 'ä' => 'a',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other if other.is_alphanumeric() => other,
            _ => ' ',
        })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Accepte `4 000`, `1,234`, `1.234,5`, `12.5K`. Avec `grouping`, un seul séparateur suivi de
/// trois chiffres sépare les milliers.
fn number(raw: &str, grouping: bool) -> Option<f64> {
    let compact: String = raw
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    let (digits, factor) = [("k", 1e3), ("m", 1e6), ("b", 1e9)]
        .into_iter()
        .find_map(|(suffix, factor)| compact.strip_suffix(suffix).map(|rest| (rest, factor)))
        .unwrap_or((compact.as_str(), 1.0));
    let normalized = match digits.rfind([',', '.']) {
        None => digits.to_owned(),
        Some(index) => {
            let (whole, separator, fraction) =
                (&digits[..index], &digits[index..=index], &digits[index + 1..]);
            let thousands = grouping
                && factor == 1.0
                && fraction.len() == 3
                && !whole.contains([',', '.'])
                && !matches!(whole, "" | "0" | "-0");
            let plain = whole.replace([',', '.'], "");
            if thousands || whole.contains(separator) {
                plain + fraction
            } else {
                format!("{plain}.{fraction}")
            }
        }
    };
    normalized
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .map(|value| value * factor)
}

fn seconds(raw: &str) -> Option<f64> {
    let cell = raw.trim().trim_end_matches(['s', 'S']).trim_end();
    cell.split(':')
        .map(|part| number(part, false).filter(|value| *value >= 0.0))
        .try_fold(0.0, |total, part| Some(total * 60.0 + part?))
}

fn leading_number(token: &str) -> Option<i32> {
    let end = token
        .find(|ch: char| !ch.is_ascii_digit())
        .unwrap_or(token.len());
    token[..end].parse().ok()
}

fn day(tokens: &[String], day_first: Option<bool>, today: Date) -> Option<Date> {
    let numbers: Vec<i32> = tokens.iter().filter_map(|token| leading_number(token)).collect();
    if let Some(month) = tokens.iter().find_map(|token| month_name(token)) {
        let day = numbers.iter().find(|value| (1..=31).contains(*value))?;
        if let Some(year) = numbers.iter().find(|value| **value >= 2000) {
            return date(*year, month, *day);
        }
        // Sans année, l’export parle de la dernière occurrence passée.
        return [today.year(), today.year() - 1]
            .into_iter()
            .filter_map(|year| date(year, month, *day))
            .find(|candidate| *candidate <= today);
    }
    match numbers[..] {
        [year, month, day, ..] if year >= 2000 => date(year, month, day),
        [first, second, year, ..] if year >= 2000 => match day_first? {
            true => date(year, second, first),
            false => date(year, first, second),
        },
        _ => None,
    }
}

fn date(year: i32, month: i32, day: i32) -> Option<Date> {
    let month = Month::try_from(u8::try_from(month).ok()?).ok()?;
    Date::from_calendar_date(year, month, u8::try_from(day).ok()?).ok()
}

fn month_name(token: &str) -> Option<i32> {
    const MONTHS: [(&str, i32); 18] = [
        ("jan", 1), ("feb", 2), ("fev", 2), ("mar", 3), ("apr", 4), ("avr", 4),
        ("may", 5), ("mai", 5), ("jun", 6), ("juin", 6), ("jul", 7), ("juil", 7),
        ("aug", 8), ("aou", 8), ("sep", 9), ("oct", 10), ("nov", 11), ("dec", 12),
    ];
    MONTHS
        .iter()
        .find(|(name, _)| token.starts_with(name))
        .map(|(_, month)| *month)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 26/12/2026 03:00 UTC.
    const NOW: i64 = 1_798_254_000_000;

    fn iso(cells: &[&str]) -> Vec<Option<String>> {
        CsvTable::parse(&format!("date\n{}", cells.join("\n")))
            .days(Some(0), NOW)
            .into_iter()
            .map(|day| {
                let day = OffsetDateTime::from_unix_timestamp(day? / 1_000).unwrap();
                Some(day.date().to_string())
            })
            .collect()
    }

    #[test]
    fn quotes_protect_separators_and_line_breaks() {
        let table = CsvTable::parse("\u{FEFF}Titre;Vues\r\n\"Un \"\"test\"\";\nsur deux lignes\";12\r\n\r\nEcran 12\";7");
        assert_eq!(table.texts(Some(0)), ["Un \"test\";\nsur deux lignes", "Ecran 12\""]);
        assert_eq!(table.counts(Some(1)), [Some(12.0), Some(7.0)]);
        let unclosed = CsvTable::parse("a,b\n1,\"fin");
        assert_eq!(unclosed.texts(Some(1)), ["fin"]);
        assert!(CsvTable::parse("").is_empty());
    }

    #[test]
    fn a_header_is_never_matched_by_accident() {
        let table = CsvTable::parse("Client,Profile views,Total views,Average watch time (s)\n1,2,3,4");
        assert_eq!(table.column(&["lien"]), None);
        assert_eq!(table.column(&["views"]), None);
        assert_eq!(table.column(&["video views", "total views"]), Some(2));
        assert_eq!(table.column(&["average watch time"]), Some(3));
    }

    #[test]
    fn localized_numbers_keep_their_value() {
        for (raw, expected) in [
            ("12.5K", 12_500.0), ("1,2M", 1_200_000.0), ("1234.0", 1_234.0), ("4 000", 4_000.0),
            ("4\u{202F}000", 4_000.0), ("1,234", 1_234.0), ("1,234,567", 1_234_567.0),
            ("1.234,56", 1_234.56), ("-12", -12.0), ("0.125", 0.125),
        ] {
            assert_eq!(number(raw, true), Some(expected), "{raw}");
        }
        assert_eq!(number("18.500", false), Some(18.5));
        for raw in ["", "-", "N/A", "inf"] {
            assert_eq!(number(raw, true), None, "{raw}");
        }
        for (raw, expected) in [("18,5s", 18.5), ("0:18", 18.0), ("1:02:03", 3_723.0)] {
            assert_eq!(seconds(raw), Some(expected), "{raw}");
        }
        assert_eq!(seconds("bientôt"), None);
    }

    #[test]
    fn the_percent_unit_belongs_to_the_whole_column() {
        assert_eq!(CsvTable::parse("t\n0.42\n1\n").percents(Some(0)), [Some(42.0), Some(100.0)]);
        assert_eq!(CsvTable::parse("t\n0.5\n42\n").percents(Some(0)), [Some(0.5), Some(42.0)]);
        assert_eq!(CsvTable::parse("t\n\"0,5 %\"\n-\n").percents(Some(0)), [Some(0.5), None]);
    }

    #[test]
    fn dates_are_read_only_when_their_order_is_certain() {
        let some = |value: &str| Some(value.to_owned());
        assert_eq!(iso(&["2026-12-05 14:32", "2026-12-06T08:00:00Z"]), [some("2026-12-05"), some("2026-12-06")]);
        assert_eq!(iso(&["05/12/2026", "25/12/2026"]), [some("2026-12-05"), some("2026-12-25")]);
        assert_eq!(iso(&["12/05/2026", "12/25/2026"]), [some("2026-12-05"), some("2026-12-25")]);
        assert_eq!(iso(&["05/12/2026"]), [None]);
        assert_eq!(
            iso(&["December 24", "28 décembre", "3 juil. 2026", "Aug 2 2025"]),
            [some("2026-12-24"), some("2025-12-28"), some("2026-07-03"), some("2025-08-02")]
        );
        assert_eq!(iso(&["hier"]), [None]);
    }
}
