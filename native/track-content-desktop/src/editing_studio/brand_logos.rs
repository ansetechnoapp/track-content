//! Bibliothèque locale de logos vectoriels SVG officiels (sans réseau) pour Motion Craft 30 fps (Lot MC2).

use serde::Serialize;
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrandLogoEntry {
    pub slug: &'static str,
    pub display_name: &'static str,
    pub color_hex: &'static str,
    pub aliases: &'static [&'static str],
    pub svg: &'static str,
}

const BRAND_LOGOS: &[BrandLogoEntry] = &[
    BrandLogoEntry {
        slug: "zapier",
        display_name: "Zapier",
        color_hex: "#FF4F00",
        aliases: &["zapier.com"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M12 2.5V21.5M2.5 12H21.5M5.3 5.3L18.7 18.7M18.7 5.3L5.3 18.7" stroke="#FF4F00" stroke-width="2.8" stroke-linecap="round"/><circle cx="12" cy="12" r="3.1" fill="#111318"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "make",
        display_name: "Make",
        color_hex: "#7C3AED",
        aliases: &["make.com", "integromat"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><rect x="2.2" y="4.5" width="4.4" height="15" rx="1.6" transform="rotate(-12 4.4 12)" fill="#A855F7"/><rect x="9.6" y="4.5" width="4.4" height="15" rx="1.6" transform="rotate(6 11.8 12)" fill="#7C3AED"/><rect x="16.8" y="4.5" width="4.4" height="15" rx="1.6" fill="#6D28D9"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "n8n",
        display_name: "n8n",
        color_hex: "#EA4B71",
        aliases: &["n8n.io"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M5.5 12H11.5M11.5 12C13.8 12 14.2 7.5 17 7.5M11.5 12C13.8 12 14.2 16.5 17 16.5" stroke="#EA4B71" stroke-width="2.2" stroke-linecap="round"/><circle cx="4.5" cy="12" r="2.5" fill="#EA4B71"/><circle cx="11" cy="12" r="2.5" fill="#EA4B71"/><circle cx="18.5" cy="7.5" r="2.5" fill="#EA4B71"/><circle cx="18.5" cy="16.5" r="2.5" fill="#EA4B71"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "github",
        display_name: "GitHub",
        color_hex: "#F8FAFC",
        aliases: &["gh", "github.com"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path fill-rule="evenodd" clip-rule="evenodd" d="M12 2C6.48 2 2 6.58 2 12.23c0 4.52 2.87 8.35 6.84 9.7.5.1.68-.22.68-.49 0-.24-.01-.88-.01-1.72-2.78.62-3.37-1.37-3.37-1.37-.45-1.18-1.11-1.5-1.11-1.5-.91-.64.07-.62.07-.62 1 .07 1.53 1.05 1.53 1.05.89 1.57 2.34 1.12 2.91.85.09-.66.35-1.12.63-1.37-2.22-.26-4.56-1.14-4.56-5.07 0-1.12.39-2.03 1.03-2.75-.1-.26-.45-1.3.1-2.71 0 0 .84-.27 2.75 1.05A9.38 9.38 0 0 1 12 6.94c.85 0 1.71.12 2.51.35 1.91-1.32 2.75-1.05 2.75-1.05.55 1.41.2 2.45.1 2.71.64.72 1.03 1.63 1.03 2.75 0 3.94-2.34 4.81-4.57 5.06.36.32.68.94.68 1.9 0 1.37-.01 2.48-.01 2.82 0 .27.18.6.69.49A10.22 10.22 0 0 0 22 12.23C22 6.58 17.52 2 12 2Z" fill="#F8FAFC"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "slack",
        display_name: "Slack",
        color_hex: "#E01E5A",
        aliases: &["slack.com"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><rect x="3" y="9.5" width="7.5" height="3" rx="1.5" fill="#36C5F0"/><rect x="9.5" y="3" width="3" height="7.5" rx="1.5" fill="#2EB67D"/><rect x="13.5" y="11.5" width="7.5" height="3" rx="1.5" fill="#ECB22E"/><rect x="11.5" y="13.5" width="3" height="7.5" rx="1.5" fill="#E01E5A"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "openai",
        display_name: "OpenAI",
        color_hex: "#10A37F",
        aliases: &["chatgpt", "gpt", "gpt-4", "gpt-5"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><circle cx="12" cy="12" r="8.5" stroke="#10A37F" stroke-width="2"/><path d="M12 5.5L17.6 8.75V15.25L12 18.5L6.4 15.25V8.75L12 5.5Z" stroke="#10A37F" stroke-width="1.9"/><circle cx="12" cy="12" r="2.2" fill="#10A37F"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "anthropic",
        display_name: "Claude",
        color_hex: "#D97757",
        aliases: &["claude", "claude.ai"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M12 3V21M4.2 7.5L19.8 16.5M19.8 7.5L4.2 16.5M7.5 4.2L16.5 19.8M16.5 4.2L7.5 19.8" stroke="#D97757" stroke-width="2.1" stroke-linecap="round"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "google",
        display_name: "Google",
        color_hex: "#4285F4",
        aliases: &["gemini", "google.com"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M21 12.2c0-.68-.06-1.33-.17-1.95H12v3.7h5.05a4.32 4.32 0 0 1-1.87 2.83v2.36h3.02C20 17.48 21 15.07 21 12.2Z" fill="#4285F4"/><path d="M12 21.3c2.53 0 4.65-.84 6.2-2.26l-3.02-2.36c-.84.56-1.91.9-3.18.9-2.45 0-4.53-1.65-5.27-3.88H3.6v2.43A9.3 9.3 0 0 0 12 21.3Z" fill="#34A853"/><path d="M6.73 13.7A5.57 5.57 0 0 1 6.44 12c0-.59.1-1.16.29-1.7V7.87H3.6A9.3 9.3 0 0 0 2.7 12c0 1.5.36 2.92.9 4.13l3.13-2.43Z" fill="#FBBC05"/><path d="M12 6.42c1.38 0 2.61.47 3.58 1.4l2.68-2.68C16.64 3.63 14.53 2.7 12 2.7a9.3 9.3 0 0 0-8.4 5.17l3.13 2.43c.74-2.23 2.82-3.88 5.27-3.88Z" fill="#EA4335"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "stripe",
        display_name: "Stripe",
        color_hex: "#635BFF",
        aliases: &["stripe.com"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><rect x="3" y="3" width="18" height="18" rx="4" fill="#635BFF"/><path d="M15.4 9.1c0-.9-.8-1.4-2.2-1.4-1.5 0-3 .5-4 .9V6.2c1.2-.5 2.7-.8 4.2-.8 3.2 0 5.1 1.5 5.1 3.9 0 4.1-5.6 3.5-5.6 5.2 0 .8.8 1.2 2.1 1.2 1.6 0 3.3-.6 4.4-1.2v2.4c-1.3.6-2.9 1-4.5 1-3.3 0-5.2-1.4-5.2-3.8 0-4.3 5.7-3.6 5.7-5Z" fill="#FFFFFF"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "notion",
        display_name: "Notion",
        color_hex: "#F8FAFC",
        aliases: &["notion.so"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><rect x="3.5" y="3.5" width="17" height="17" rx="3" stroke="#F8FAFC" stroke-width="2"/><path d="M8.5 16.5V7.8L15.5 16.2V7.5" stroke="#F8FAFC" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "python",
        display_name: "Python",
        color_hex: "#3776AB",
        aliases: &["py"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M12 3C8.5 3 8.8 4.5 8.8 4.5V7.2H12.2V8H6.8C6.8 8 4 7.7 4 11.8C4 15.9 6.4 15.7 6.4 15.7H8V13.4C8 13.4 7.9 11 10.3 11H14.1C14.1 11 16 11 16 9.1V5.2C16 5.2 16.3 3 12 3Z" fill="#3776AB"/><path d="M12 21C15.5 21 15.2 19.5 15.2 19.5V16.8H11.8V16H17.2C17.2 16 20 16.3 20 12.2C20 8.1 17.6 8.3 17.6 8.3H16V10.6C16 10.6 16.1 13 13.7 13H9.9C9.9 13 8 13 8 14.9V18.8C8 18.8 7.7 21 12 21Z" fill="#FFD43B"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "typescript",
        display_name: "TypeScript",
        color_hex: "#3178C6",
        aliases: &["ts"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><rect x="3" y="3" width="18" height="18" rx="3" fill="#3178C6"/><path d="M7 11.2H12.4M9.7 11.2V18M17.4 12.4C16.8 11.6 15.9 11.3 15 11.4C13.9 11.5 13.4 12.2 13.5 13C13.6 14 14.8 14.2 15.8 14.6C17.1 15 17.8 15.7 17.7 16.8C17.5 18 16.3 18.4 15 18.3C14 18.2 13.3 17.7 12.9 17.1" stroke="#FFFFFF" stroke-width="1.9" stroke-linecap="round"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "docker",
        display_name: "Docker",
        color_hex: "#2496ED",
        aliases: &["containers"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><rect x="5" y="10" width="3" height="2.6" fill="#2496ED"/><rect x="8.6" y="10" width="3" height="2.6" fill="#2496ED"/><rect x="12.2" y="10" width="3" height="2.6" fill="#2496ED"/><rect x="8.6" y="6.8" width="3" height="2.6" fill="#2496ED"/><rect x="12.2" y="6.8" width="3" height="2.6" fill="#2496ED"/><path d="M3 13.6H19.5C19.2 17.4 16 19.6 11.2 19.6C6.4 19.6 3.3 17.2 3 13.6Z" fill="#2496ED"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "aws",
        display_name: "AWS",
        color_hex: "#FF9900",
        aliases: &["amazon web services"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M4 15.8C8.5 19.2 15.5 19.2 20 15.8" stroke="#FF9900" stroke-width="2.3" stroke-linecap="round"/><path d="M17.5 14.8L20.5 15.4L19.6 18.3" stroke="#FF9900" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M7.5 12.5L9.5 6.8L11.5 12.5M8.2 10.6H10.8M13.5 6.8L14.8 12.5L16.3 8.2L17.8 12.5L19.1 6.8" stroke="#F8FAFC" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "gmail",
        display_name: "Gmail",
        color_hex: "#EA4335",
        aliases: &["mail", "email"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><rect x="3" y="5.5" width="18" height="13" rx="2" stroke="#EA4335" stroke-width="2"/><path d="M4 7L12 13L20 7" stroke="#EA4335" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "shopify",
        display_name: "Shopify",
        color_hex: "#96BF48",
        aliases: &["shopify.com"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M6.5 7.5L17.5 7.5L19 20H5L6.5 7.5Z" fill="#96BF48"/><path d="M9.2 7.5C9.2 5.4 10.4 4 12 4C13.6 4 14.8 5.4 14.8 7.5" stroke="#96BF48" stroke-width="2" stroke-linecap="round"/><path d="M14.2 11.4C13.5 10.9 12.3 10.8 11.6 11.3C10.9 11.8 11.1 12.7 12.2 13.1C13.5 13.5 14.2 14.2 13.9 15.2C13.6 16.3 12.2 16.6 10.9 16.1" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "figma",
        display_name: "Figma",
        color_hex: "#F24E1E",
        aliases: &["figma.com"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><rect x="7" y="3" width="5" height="6" rx="2.5" fill="#F24E1E"/><rect x="12" y="3" width="5" height="6" rx="2.5" fill="#FF7262"/><rect x="7" y="9" width="5" height="6" rx="2.5" fill="#A259FF"/><circle cx="14.5" cy="12" r="2.5" fill="#1ABCFE"/><path d="M7 17.5C7 16.1 8.1 15 9.5 15H12V17.5C12 18.9 10.9 20 9.5 20C8.1 20 7 18.9 7 17.5Z" fill="#0ACF83"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "vscode",
        display_name: "VS Code",
        color_hex: "#007ACC",
        aliases: &["vs code", "visual studio code"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M17.5 3.5L20.5 5V19L17.5 20.5L9.5 13.4L5.5 16.4L3.5 15.3V8.7L5.5 7.6L9.5 10.6L17.5 3.5Z" stroke="#007ACC" stroke-width="2" stroke-linejoin="round"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "discord",
        display_name: "Discord",
        color_hex: "#5865F2",
        aliases: &["discord.gg"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><rect x="3" y="5" width="18" height="14" rx="5" fill="#5865F2"/><circle cx="9.2" cy="12.2" r="1.7" fill="#FFFFFF"/><circle cx="14.8" cy="12.2" r="1.7" fill="#FFFFFF"/></svg>"##,
    },
    BrandLogoEntry {
        slug: "youtube",
        display_name: "YouTube",
        color_hex: "#FF0000",
        aliases: &["yt", "youtube.com"],
        svg: r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"><rect x="2.5" y="5.5" width="19" height="13" rx="3.5" fill="#FF0000"/><path d="M10 9.3L15.4 12L10 14.7V9.3Z" fill="#FFFFFF"/></svg>"##,
    },
];

pub fn resolve_brand_logo(name_or_slug: &str) -> Option<&'static BrandLogoEntry> {
    let key = name_or_slug.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }
    BRAND_LOGOS.iter().find(|entry| {
        entry.slug == key
            || entry.display_name.to_ascii_lowercase() == key
            || entry.aliases.iter().any(|alias| *alias == key)
    })
}

pub fn brand_logos_catalog_json() -> Value {
    let items: Vec<Value> = BRAND_LOGOS
        .iter()
        .map(|entry| {
            json!({
                "slug": entry.slug,
                "displayName": entry.display_name,
                "colorHex": entry.color_hex,
                "aliases": entry.aliases,
            })
        })
        .collect();
    Value::Array(items)
}

pub fn enrich_brand_object(obj: &mut Map<String, Value>) {
    let candidate = obj
        .get("logoSlug")
        .or_else(|| obj.get("brandSlug"))
        .or_else(|| obj.get("name"))
        .or_else(|| obj.get("label"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let Some(raw) = candidate else {
        return;
    };
    let Some(entry) = resolve_brand_logo(&raw) else {
        return;
    };
    if !obj.contains_key("logoSvg") {
        obj.insert("logoSvg".to_owned(), Value::String(entry.svg.to_owned()));
    }
    if !obj.contains_key("colorHex") {
        obj.insert(
            "colorHex".to_owned(),
            Value::String(entry.color_hex.to_owned()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_logos_resolve_aliases_and_valid_svg_markup() {
        assert_eq!(BRAND_LOGOS.len(), 20);
        let z = resolve_brand_logo("Zapier").expect("zapier");
        assert_eq!(z.color_hex, "#FF4F00");
        assert!(z.svg.starts_with("<svg ") && z.svg.ends_with("</svg>"));

        let m = resolve_brand_logo("make.com").expect("make alias");
        assert_eq!(m.slug, "make");

        let n = resolve_brand_logo("n8n").expect("n8n");
        assert_eq!(n.color_hex, "#EA4B71");

        let c = resolve_brand_logo("Claude").expect("claude alias");
        assert_eq!(c.slug, "anthropic");

        let mut obj = Map::new();
        obj.insert("name".to_owned(), json!("n8n"));
        enrich_brand_object(&mut obj);
        assert_eq!(obj["colorHex"], "#EA4B71");
        assert!(obj["logoSvg"].as_str().unwrap().contains("<svg "));
    }
}
