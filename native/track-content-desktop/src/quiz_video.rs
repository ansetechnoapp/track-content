use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;
pub const DEFAULT_DURATION_SECONDS: u32 = 9;
pub const MIN_DURATION_SECONDS: u32 = 5;
pub const MAX_DURATION_SECONDS: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Country {
    pub id: &'static str,
    pub name: &'static str,
    pub flag_pattern: &'static str,
    pub title: &'static str,
    pub hook: &'static str,
    pub question: &'static str,
    pub options: [&'static str; 3],
    pub correct_index: usize,
    pub explanation: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub animation_variant: &'static str,
    pub background_color: &'static str,
    pub accent_color: &'static str,
    pub secondary_color: &'static str,
    pub tags: &'static [&'static str],
}

pub const COUNTRIES: &[Country] = &[
    Country {
        id: "ghana",
        name: "Ghana",
        flag_pattern: "ghana",
        title: "Quiz drapeaux d’Afrique · Ghana",
        hook: "Tu reconnais ce drapeau ?",
        question: "Quel pays correspond à ce drapeau ?",
        options: ["Ghana", "Éthiopie", "Sénégal"],
        correct_index: 0,
        explanation: "Le Ghana se reconnaît à ses bandes rouge, jaune et verte, avec une étoile noire.",
    },
    Country {
        id: "senegal",
        name: "Sénégal",
        flag_pattern: "senegal",
        title: "Quiz drapeaux d’Afrique · Sénégal",
        hook: "Ce drapeau te dit quelque chose ?",
        question: "Quel pays possède ce drapeau ?",
        options: ["Sénégal", "Mali", "Cameroun"],
        correct_index: 0,
        explanation: "Le Sénégal possède trois bandes verticales verte, jaune et rouge, avec une étoile verte au centre.",
    },
    Country {
        id: "nigeria",
        name: "Nigeria",
        flag_pattern: "nigeria",
        title: "Quiz drapeaux d’Afrique · Nigeria",
        hook: "À quel pays appartient ce drapeau ?",
        question: "Quel pays correspond à ce drapeau ?",
        options: ["Nigeria", "Niger", "Côte d’Ivoire"],
        correct_index: 0,
        explanation: "Le drapeau du Nigeria alterne trois bandes verticales : vert, blanc, vert.",
    },
];

pub const TEMPLATES: &[Template] = &[
    Template {
        id: "africa-flags-mosaic",
        name: "Mosaïque éclat",
        description: "Les couleurs du drapeau se construisent en tuiles, puis les réponses poppent une par une.",
        animation_variant: "mosaic-pop",
        background_color: "#12182d",
        accent_color: "#f8c84e",
        secondary_color: "#ee5b4d",
        tags: &["drapeaux", "Afrique", "mosaïque", "pop"],
    },
    Template {
        id: "africa-flags-scanner",
        name: "Scanner national",
        description: "Une ligne de scan traverse l’indice et verrouille la bonne réponse à la fin.",
        animation_variant: "scanner-reveal",
        background_color: "#0b2030",
        accent_color: "#65e6cf",
        secondary_color: "#ffd166",
        tags: &["drapeaux", "Afrique", "scanner", "pédagogie"],
    },
    Template {
        id: "africa-flags-scoreboard",
        name: "Scoreboard express",
        description: "Un rendu plus compétitif : points, impact sonore suggéré et révélation punchy.",
        animation_variant: "score-punch",
        background_color: "#24152b",
        accent_color: "#ff7b54",
        secondary_color: "#9e7bff",
        tags: &["drapeaux", "Afrique", "score", "compétition"],
    },
];

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub version: u32,
    pub template_id: String,
    pub country_id: String,
    pub title: String,
    pub hook: String,
    pub question: String,
    pub options: Vec<String>,
    pub correct_index: usize,
    pub explanation: String,
    pub duration_seconds: u32,
    pub updated_at: String,
}

impl Default for Draft {
    fn default() -> Self {
        Self::for_country("ghana")
    }
}

impl Draft {
    pub fn for_country(country_id: &str) -> Self {
        let country = get_country(country_id);
        let template = &TEMPLATES[0];
        Self {
            version: VERSION,
            template_id: template.id.to_owned(),
            country_id: country.id.to_owned(),
            title: country.title.to_owned(),
            hook: country.hook.to_owned(),
            question: country.question.to_owned(),
            options: country
                .options
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
            correct_index: country.correct_index,
            explanation: country.explanation.to_owned(),
            duration_seconds: DEFAULT_DURATION_SECONDS,
            updated_at: iso_timestamp_now(),
        }
    }

    pub fn template(&self) -> &'static Template {
        TEMPLATES
            .iter()
            .find(|template| template.id == self.template_id)
            .unwrap_or(&TEMPLATES[0])
    }

    pub fn country(&self) -> &'static Country {
        get_country(&self.country_id)
    }

    pub fn set_template(&mut self, template_id: &str) {
        self.template_id = get_template(template_id).id.to_owned();
        self.updated_at = iso_timestamp_now();
    }

    pub fn touch(&mut self) {
        self.updated_at = iso_timestamp_now();
    }

    pub fn set_country(&mut self, country_id: &str) {
        let template_id = self.template_id.clone();
        *self = Self::for_country(country_id);
        self.set_template(&template_id);
    }
}

pub fn get_country(id: &str) -> &'static Country {
    COUNTRIES
        .iter()
        .find(|country| country.id == id)
        .unwrap_or(&COUNTRIES[0])
}

pub fn get_template(id: &str) -> &'static Template {
    TEMPLATES
        .iter()
        .find(|template| template.id == id)
        .unwrap_or(&TEMPLATES[0])
}

fn iso_timestamp_now() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}", now.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_three_country_presets_and_three_templates() {
        assert_eq!(COUNTRIES.len(), 3);
        assert_eq!(TEMPLATES.len(), 3);
        assert_eq!(Draft::default().country().id, "ghana");
        assert_eq!(get_country("nigeria").id, "nigeria");
        assert_eq!(get_country("unknown").id, COUNTRIES[0].id);
        assert_eq!(get_template("africa-flags-scanner").animation_variant, "scanner-reveal");
    }
}
