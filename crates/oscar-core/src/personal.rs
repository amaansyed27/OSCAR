//! Personalisation: the owner's settings composed into a short system-prompt section.
//!
//! Layers, highest priority first: the current message, per-area instructions, global custom
//! instructions, characteristics, base style. Saved memories inform content; they change style
//! only when they record an explicit style preference. Nothing here changes capabilities,
//! permissions or safety rules.
use crate::domain::Personalization;

/// What one base style means, in a line.
fn base(style: &str) -> Option<&'static str> {
    Some(match style {
        "professional" | "formal" => "polished and precise",
        "friendly" | "warm" => "warm and conversational",
        "candid" | "direct" => "direct, with honest opinions and pushback",
        "quirky" => "playful, with light imagination",
        "efficient" => "plain and brief, no filler",
        "cynical" => "dry and sceptical, still helpful",
        _ => return None,
    })
}

/// more/less words for a characteristic, or None for "default".
fn dial(value: &str, more: &'static str, less: &'static str) -> Option<&'static str> {
    match value {
        "more" => Some(more),
        "less" => Some(less),
        _ => None,
    }
}

/// The per-area instructions that apply to `message`: an area applies when its name appears
/// in the message (case-insensitive, whole words).
pub fn areas_for<'a>(p: &'a Personalization, message: &str) -> Vec<&'a crate::domain::Area> {
    let lower = message.to_lowercase();
    p.areas
        .iter()
        .filter(|a| !a.name.trim().is_empty() && !a.instructions.trim().is_empty())
        .filter(|a| {
            let name = a.name.trim().to_lowercase();
            lower.match_indices(&name).any(|(at, _)| {
                let before = lower[..at].chars().next_back();
                let after = lower[at + name.len()..].chars().next();
                !before.is_some_and(char::is_alphanumeric)
                    && !after.is_some_and(char::is_alphanumeric)
            })
        })
        .collect()
}

/// The personalisation section of the system prompt for one message. Empty settings give a
/// short section; nothing is said about a layer the owner left at its default.
pub fn compose(p: &Personalization, visuals: &str, message: &str) -> String {
    let mut lines: Vec<String> = vec![];
    let about: Vec<String> = [
        ("Name", &p.name),
        ("Background", &p.background),
        ("Projects", &p.projects),
        ("What OSCAR knows", &p.profile),
    ]
    .iter()
    .filter(|(_, v)| !v.trim().is_empty())
    .map(|(k, v)| format!("{k}: {}", v.trim()))
    .collect();
    if !about.is_empty() {
        lines.push(format!(
            "About the owner, in their words. {}",
            about.join(". ")
        ));
    }

    let layers = layers(p, message);
    if !layers.is_empty() {
        lines.push(format!(
            "How the owner likes replies, highest priority first; what they ask in the current message outranks all of it:\n- {}",
            layers.join("\n- ")
        ));
        lines.push("Style applies to how you talk, not to content the owner asked for (an email, code, a translation follows the request). It never changes what you may do. Saved memories change style only when they record a style preference.".into());
    }
    lines.push(
        match visuals {
            "off" => "Visuals: off. Never add oscar-ui blocks.",
            "less" => "Visuals: rarely. Add an oscar-ui block only when asked or when text clearly can't do the job.",
            "more" => "Visuals: often. Prefer an oscar-ui block whenever data, steps, choices or numbers are involved.",
            _ => "Visuals: when they help. Add an oscar-ui block when a table, chart, form or explainer makes the answer clearer than text.",
        }
        .into(),
    );
    lines.join("\n")
}

/// The style layers that apply to `message`, highest priority first. The prompt states them,
/// and the reply's "why" view shows the same list.
pub fn layers(p: &Personalization, message: &str) -> Vec<String> {
    let mut layers: Vec<String> = vec![];
    for a in areas_for(p, message) {
        layers.push(format!("For {}: {}", a.name.trim(), a.instructions.trim()));
    }
    if !p.instructions.trim().is_empty() {
        layers.push(format!("Always: {}", p.instructions.trim()));
    }
    let mut traits: Vec<&str> = vec![];
    traits.extend(dial(&p.warmth, "warmer", "cooler and more neutral"));
    traits.extend(dial(
        &p.enthusiasm,
        "more enthusiastic",
        "calm, not excitable",
    ));
    traits.extend(dial(
        &p.headers,
        "use headers and lists freely",
        "write in prose paragraphs, with no Markdown headers and no bold lines standing in for them; a list or table only when asked for one",
    ));
    traits.extend(match p.emoji.as_str() {
        "more" => Some("emoji welcome"),
        "less" | "none" => Some("no emoji"),
        _ => None,
    });
    traits.extend(match p.length.as_str() {
        "short" => Some("keep replies short"),
        "detailed" => Some("go into detail"),
        _ => None,
    });
    if let Some(level) = match p.reading_level.as_str() {
        "simple" => Some("simple words, short sentences"),
        "expert" => Some("expert level; skip the basics"),
        _ => None,
    } {
        traits.push(level);
    }
    if !traits.is_empty() {
        layers.push(format!("Characteristics: {}.", traits.join("; ")));
    }
    if let Some(b) = base(&p.style) {
        layers.push(format!("Base style: {b}."));
    }
    if !p.language.trim().is_empty() {
        layers.push(format!(
            "Reply in {} unless the owner writes in another language.",
            p.language.trim()
        ));
    }
    layers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Area;

    fn me() -> Personalization {
        Personalization {
            name: "Asha".into(),
            instructions: "Use metric units.".into(),
            style: "candid".into(),
            warmth: "more".into(),
            emoji: "less".into(),
            areas: vec![Area {
                name: "Thesis".into(),
                instructions: "Cite papers by author and year.".into(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn layers_come_highest_priority_first() {
        let got = compose(&me(), "default", "How is my thesis going?");
        let at = |s: &str| {
            got.find(s)
                .unwrap_or_else(|| panic!("{s} missing from {got}"))
        };
        assert!(at("current message outranks") < at("For Thesis"));
        assert!(at("For Thesis") < at("Always: Use metric units."));
        assert!(at("Always:") < at("Characteristics: warmer; no emoji."));
        assert!(at("Characteristics:") < at("Base style: direct"));
        assert!(got.contains("Name: Asha"));
    }

    #[test]
    fn an_area_applies_only_when_the_message_names_it() {
        let got = compose(&me(), "default", "What's the weather?");
        assert!(!got.contains("For Thesis"), "{got}");
        assert!(areas_for(&me(), "my thesis-plan").len() == 1);
        assert!(
            areas_for(&me(), "hypothesis").is_empty(),
            "whole words only"
        );
    }

    #[test]
    fn defaults_stay_short_and_say_nothing_about_style() {
        let got = compose(&Personalization::default(), "default", "hi");
        assert!(!got.contains("highest priority"), "{got}");
        assert!(got.len() < 200, "{got}");
    }

    #[test]
    fn visuals_follow_the_setting_and_style_never_touches_permissions() {
        assert!(compose(&me(), "off", "x").contains("Never add oscar-ui"));
        assert!(compose(&me(), "more", "x").contains("Visuals: often"));
        let got = compose(&me(), "default", "x");
        assert!(got.contains("never changes what you may do"));
        // Old tone names still work.
        let old = Personalization {
            style: "warm".into(),
            ..Default::default()
        };
        assert!(compose(&old, "default", "x").contains("warm and conversational"));
    }
}
