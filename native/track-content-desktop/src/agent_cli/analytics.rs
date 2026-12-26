//! Commandes `analytics *` : lecture compacte pour les agents, imports et synchronisations.
//!
//! `pulse` et `post-mortem` lisent SQLite sans ouvrir de navigateur.

use crate::channel_analytics::{
    AnalyticsError, AnalyticsResult, ChannelScope, overview, post_mortem,
    probes::{self, BrowserActivity, ProbeRecipeId},
    sync,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

const USAGE: &str = "Usage : track-content-desktop [--compact] analytics \
pulse [--channel <id>] | \
post-mortem <project-id|external-video-id> [--composition <id>] [--channel <id>] | \
probe --recipe <id> [--channel <id>] [--video-id <id>] [--visual] | \
sync-youtube [--channel <id>] | \
reporting-sync [--channel <id>] | \
import-tiktok-csv --file <path.csv> [--channel <id>] [--level overview|video --video-id <id> --duration-sec <n>]";

pub fn dispatch(args: &[String]) -> Result<Value, String> {
    let (action, rest) = args.split_first().ok_or(USAGE)?;
    match action.as_str() {
        "pulse" => {
            let options = Options::parse(rest, &["--channel"], &[], 0)?;
            reply(overview::pulse(options.value("--channel")))
        }
        "post-mortem" => {
            let options = Options::parse(rest, &["--composition", "--channel"], &[], 1)?;
            let scope = options.scope()?;
            reply(post_mortem::report(
                &scope.account_id,
                options.value("--channel").map(|_| scope.channel.channel_id.as_str()),
                &options.positional[0],
                options.value("--composition"),
            ))
        }
        "probe" => {
            let options =
                Options::parse(rest, &["--recipe", "--channel", "--video-id"], &["--visual"], 0)?;
            let recipe = ProbeRecipeId::parse(options.required("--recipe")?).map_err(display)?;
            reply(probes::prepare_for_desktop(
                &options.scope()?,
                recipe,
                options.value("--video-id").map(str::to_owned),
                options.flags.iter().any(|flag| flag == "--visual"),
                live_browser_activity(),
            ))
        }
        "sync-youtube" => {
            let scope = Options::parse(rest, &["--channel"], &[], 0)?.scope()?;
            notifying(&scope, sync::sync_youtube(&scope))
        }
        "reporting-sync" => {
            let scope = Options::parse(rest, &["--channel"], &[], 0)?.scope()?;
            notifying(&scope, sync::sync_reach(&scope))
        }
        "import-tiktok-csv" => {
            let options = Options::parse(
                rest,
                &["--file", "--channel", "--level", "--video-id", "--duration-sec"],
                &[],
                0,
            )?;
            let video = video_level(&options)?;
            let scope = options.scope()?;
            let file = Path::new(options.required("--file")?);
            notifying(&scope, sync::import_tiktok_csv(&scope, file, video))
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn video_level(options: &Options) -> Result<Option<(&str, f64)>, String> {
    match options.value("--level").unwrap_or("overview") {
        "overview" => {
            if options.value("--video-id").or(options.value("--duration-sec")).is_some() {
                return Err("--video-id et --duration-sec exigent --level video.".to_owned());
            }
            Ok(None)
        }
        "video" => {
            let seconds = options
                .required("--duration-sec")?
                .parse::<f64>()
                .ok()
                .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
                .ok_or("--duration-sec attend un nombre de secondes positif.")?;
            Ok(Some((options.required("--video-id")?, seconds)))
        }
        other => Err(format!("--level inconnu : {other} (attendu : overview, video).")),
    }
}

/// Sans fenêtre Desktop, aucun Navigateur ne tourne ; sinon son état doit être lisible.
fn live_browser_activity() -> AnalyticsResult<BrowserActivity> {
    let status = crate::agent_runtime::store::Store::open()
        .and_then(|store| store.status())
        .map_err(|error| BrowserActivity::unknown(&error))?;
    let windows = status["sessions"]
        .as_array()
        .ok_or_else(|| BrowserActivity::unknown("liste des fenêtres absente"))?;
    windows.iter().try_fold(BrowserActivity::default(), |activity, window| {
        Ok(activity.merge(BrowserActivity::from_snapshot(&window["state"]["browser"])?))
    })
}

/// Un Desktop ouvert relit ses chiffres après une écriture faite ici.
fn notifying<T: Serialize>(
    scope: &ChannelScope,
    result: AnalyticsResult<T>,
) -> Result<Value, String> {
    let value = reply(result)?;
    crate::events::cli_notify::notify_event(
        "analytics.updated",
        json!({ "channelId": scope.channel.channel_id }),
    );
    Ok(value)
}

fn reply<T: Serialize>(result: AnalyticsResult<T>) -> Result<Value, String> {
    serde_json::to_value(result.map_err(display)?)
        .map_err(|error| format!("Réponse analytics illisible : {error}"))
}

fn display(error: AnalyticsError) -> String {
    error.to_string()
}

#[derive(Debug, Default)]
struct Options {
    positional: Vec<String>,
    values: HashMap<String, String>,
    flags: Vec<String>,
}

impl Options {
    fn parse(
        args: &[String],
        value_options: &[&str],
        flag_options: &[&str],
        positional: usize,
    ) -> Result<Self, String> {
        let mut parsed = Self::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if value_options.contains(&arg.as_str()) {
                let value = args
                    .next()
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| format!("Une valeur est requise après {arg}."))?;
                if parsed.values.insert(arg.clone(), value.clone()).is_some() {
                    return Err(format!("L’option {arg} ne peut apparaître qu’une fois."));
                }
            } else if flag_options.contains(&arg.as_str()) {
                parsed.flags.push(arg.clone());
            } else if arg.starts_with("--") {
                return Err(format!("Option inconnue : {arg}. {USAGE}"));
            } else {
                parsed.positional.push(arg.clone());
            }
        }
        if parsed.positional.len() != positional {
            return Err(USAGE.to_owned());
        }
        Ok(parsed)
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    fn required(&self, name: &str) -> Result<&str, String> {
        self.value(name).ok_or_else(|| format!("{name} est requis. {USAGE}"))
    }

    fn scope(&self) -> Result<ChannelScope, String> {
        ChannelScope::load(self.value("--channel")).map_err(display)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn import(args: &[&str]) -> Result<Options, String> {
        let args = args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
        Options::parse(&args, &["--file", "--level", "--video-id", "--duration-sec"], &[], 0)
    }

    #[test]
    fn a_misspelled_or_empty_option_is_refused_instead_of_ignored() {
        assert!(import(&["--file", "--level"]).unwrap_err().contains("après --file"));
        assert!(import(&["--fichier", "a.csv"]).unwrap_err().contains("--fichier"));
        assert!(import(&["--file", "a.csv", "--file", "b.csv"]).is_err());
        assert!(import(&["a.csv"]).is_err());
    }

    #[test]
    fn a_video_curve_needs_its_video_and_its_duration() {
        let level = |args: &[&str]| video_level(&import(args).unwrap()).map(|v| v.is_some());
        assert_eq!(level(&["--file", "a.csv"]), Ok(false));
        assert_eq!(level(&["--level", "video", "--video-id", "7", "--duration-sec", "32"]), Ok(true));
        assert!(level(&["--level", "video", "--video-id", "7", "--duration-sec", "0"]).is_err());
        assert!(level(&["--level", "video", "--duration-sec", "32"]).is_err());
        assert!(level(&["--video-id", "7"]).is_err());
        assert!(level(&["--level", "vidéo"]).is_err());
    }
}
