//! Native page metadata hands login/challenge pages back to the human.
//! Never inject scripts, alter browser identity, or interact with a CAPTCHA.
use super::FlowBrowser;

#[derive(Debug, PartialEq, Eq)]
enum HumanVerification {
    GoogleLogin,
    SecurityChallenge,
    TikTokLogin,
    TikTokSecurityChallenge,
}

pub(crate) fn classify_active_gate(address: &str, title: &str) -> Option<&'static str> {
    classify(address, title).map(|kind| match kind {
        HumanVerification::GoogleLogin => "google_login",
        HumanVerification::SecurityChallenge => "security_challenge",
        HumanVerification::TikTokLogin => "tiktok_login",
        HumanVerification::TikTokSecurityChallenge => "tiktok_security_challenge",
    })
}

fn classify(address: &str, title: &str) -> Option<HumanVerification> {
    let url = url::Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    let path = url.path().to_ascii_lowercase();
    let query = url.query().unwrap_or_default().to_ascii_lowercase();

    if host == "accounts.google.com" {
        return Some(HumanVerification::GoogleLogin);
    }

    let is_tiktok = host == "tiktok.com" || host.ends_with(".tiktok.com");
    if is_tiktok {
        if path.starts_with("/login") || path.starts_with("/signup") {
            return Some(HumanVerification::TikTokLogin);
        }
        if path.contains("secsdk")
            || path.starts_with("/captcha")
            || path.contains("/verify/captcha")
            || query.contains("secsdk")
            || query.contains("verify-captcha")
        {
            return Some(HumanVerification::TikTokSecurityChallenge);
        }
    }

    let title = title
        .trim()
        .trim_end_matches(['.', '…', '!'])
        .trim()
        .to_lowercase();

    if is_tiktok
        && matches!(
            title.as_str(),
            "verify to continue"
                | "vérifiez pour continuer"
                | "security verification"
                | "tiktok captcha"
                | "security check"
        )
    {
        return Some(HumanVerification::TikTokSecurityChallenge);
    }

    if matches!(
        title.as_str(),
        "just a moment"
            | "un instant"
            | "checking your browser"
            | "performing security verification"
    ) || title == "attention required! | cloudflare"
        || path.starts_with("/cdn-cgi/challenge-platform/")
    {
        return Some(HumanVerification::SecurityChallenge);
    }
    None
}

impl FlowBrowser {
    pub(in crate::sites) fn active_human_verification_kind(&self) -> Option<&'static str> {
        let active_page = self
            .active_page_id
            .and_then(|id| self.pages.iter().find(|page| page.id == id));
        let url = self
            .session
            .as_ref()
            .map(|session| session.component.page.as_str())
            .filter(|value| !value.trim().is_empty())
            .or_else(|| active_page.map(|page| page.url.as_str()))
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(self.requested_url.as_str());
        let title = active_page.map(|page| page.title.as_str()).unwrap_or_default();
        classify_active_gate(url, title)
    }

    pub(super) fn suspend_for_human_verification(&mut self) -> Result<bool, String> {
        if !self.controlled || self.closing_started.is_some() {
            return Ok(false);
        }
        let Some(session) = self.session.as_ref() else {
            return Ok(false);
        };
        let title = self
            .pages
            .iter()
            .find(|page| Some(page.id) == self.active_page_id)
            .map(|page| page.title.as_str())
            .unwrap_or_default();
        let Some(reason) = classify(&session.component.page, title) else {
            return Ok(false);
        };
        self.resume_picker_after_mode_switch = false;
        self.switch_mode(false)?;
        self.set_error_feedback(match reason {
            HumanVerification::GoogleLogin => "Page de connexion Google détectée · sélection suspendue. Termine la connexion dans cette page, retourne dans Flow, puis clique sur Sélectionner les médias.",
            HumanVerification::SecurityChallenge => "Vérification de sécurité détectée · passage au navigateur manuel dans le même profil. Résous le CAPTCHA dans la page; le pilotage et la sélection restent suspendus jusqu’à leur reprise explicite.",
            HumanVerification::TikTokLogin => "Page de connexion TikTok détectée · pilotage agent suspendu. Connecte-toi manuellement dans la session isolée de la chaîne avant de reprendre.",
            HumanVerification::TikTokSecurityChallenge => "Vérification anti-bot TikTok (captcha/slider) détectée · contrôle rendu à l’humain dans la même session isolée.",
        });
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::{HumanVerification, classify, classify_active_gate};

    #[test]
    fn security_pages_hand_back_control_on_any_http_site() {
        for title in [
            "Un instant…",
            "Un instant...",
            "Just a moment...",
            "Checking your browser…",
            "Attention Required! | Cloudflare",
        ] {
            assert_eq!(
                classify("https://www.pexels.com/fr-fr/", title),
                Some(HumanVerification::SecurityChallenge)
            );
        }
        assert_eq!(
            classify("https://example.org/cdn-cgi/challenge-platform/check", ""),
            Some(HumanVerification::SecurityChallenge)
        );
        assert_eq!(
            classify("https://accounts.google.com/v3/signin", "Connexion"),
            Some(HumanVerification::GoogleLogin)
        );
    }

    #[test]
    fn tiktok_login_and_captcha_hand_back_control_to_human() {
        assert_eq!(
            classify_active_gate("https://www.tiktok.com/login/phone-or-email", "Connexion | TikTok"),
            Some("tiktok_login")
        );
        assert_eq!(
            classify_active_gate("https://www.tiktok.com/tiktokstudio?secsdk-captcha=1", "TikTok Studio"),
            Some("tiktok_security_challenge")
        );
        assert_eq!(
            classify_active_gate("https://www.tiktok.com/tiktokstudio/analytics", "Verify to continue..."),
            Some("tiktok_security_challenge")
        );
        assert_eq!(
            classify_active_gate("https://www.tiktok.com/tiktokstudio/analytics", "TikTok Studio · Analytics"),
            None
        );
        assert_eq!(
            classify_active_gate("https://www.tiktok.com/@labo/video/7345678901234567890", "Pourquoi ce captcha bloque tout | TikTok"),
            None
        );
        assert_eq!(
            classify_active_gate("https://www.tiktok.com/tag/captcha", "captcha - TikTok"),
            None
        );
    }

    #[test]
    fn regular_content_and_browser_pages_do_not_trigger_a_restart() {
        for (url, title) in [
            ("https://www.pexels.com/fr-fr/", "Photos gratuites · Pexels"),
            ("https://example.org/video/", "Just a moment in the forest"),
            (
                "https://developers.cloudflare.com/",
                "Cloudflare challenges docs",
            ),
            ("chrome://bookmarks/", "Un instant…"),
            ("not a URL", "Un instant…"),
        ] {
            assert_eq!(classify(url, title), None);
        }
    }

    #[test]
    fn manual_handoff_during_shutdown_keeps_the_restore_plan() {
        use super::super::{FlowBrowser, PageState, page_recovery::StartupPage};
        let mut browser = FlowBrowser {
            controlled: true,
            closing_started: Some(std::time::Instant::now()),
            resume_picker_after_mode_switch: true,
            startup_pages: vec![StartupPage::lazy(PageState::new(
                "https://www.pexels.com/fr-fr/",
                "default",
            ))],
            ..FlowBrowser::default()
        };
        let pages = browser.startup_pages.clone();

        browser.switch_mode(false).unwrap();

        assert!(!browser.controlled);
        assert!(!browser.resume_picker_after_mode_switch);
        assert!(browser.pending_open);
        assert_eq!(browser.startup_pages, pages);
        assert!(browser.closing_started.is_some());
    }
}
