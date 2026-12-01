//! Which MCP tools a request carries. Every tool's schema costs prompt tokens on every step,
//! so connectors load lazily: each is one short line under `more_tools`, and its tools go out
//! only when picked, named with `@name`, named in the message, or picked in the last few turns.
//! Blocked tools are left out and long descriptions are cut.

use crate::mcp::McpTool;
use crate::providers::tools::ToolSpec;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Estimated tokens of tool schemas one request may carry before servers are held back.
pub const BUDGET: usize = 4000;
/// A description longer than this is cut; the inputs schema says the rest.
pub const DESCRIPTION_CAP: usize = 400;
pub const MORE_TOOLS: &str = "more_tools";
#[derive(Default)]
pub struct Offer {
    pub specs: Vec<ToolSpec>,
    /// Servers left out this turn, with their tools, loadable through `more_tools`.
    pub held: BTreeMap<String, Vec<ToolSpec>>,
    /// Estimated schema tokens of every enabled tool as the server gave it.
    pub before: usize,
    /// Estimated schema tokens actually sent.
    pub after: usize,
}

/// Roughly what a tool's schema costs, at four characters a token.
pub fn tokens(spec: &ToolSpec) -> usize {
    let wire = json!({"type": "function", "function": {
        "name": spec.name, "description": spec.description, "parameters": spec.parameters}});
    wire.to_string().len() / 4
}

fn cut(text: &str) -> String {
    if text.chars().count() <= DESCRIPTION_CAP {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(DESCRIPTION_CAP - 1).collect();
    out.push('…');
    out
}

/// What the model is told about connectors beyond the tools it already has.
#[derive(Default)]
pub struct Reach {
    /// Servers picked in the last few turns: their tools go out again without a pick.
    pub kept: Vec<String>,
    /// One plain line per connected server (its catalog summary), for the pick list.
    pub about: BTreeMap<String, String>,
    /// Connected servers whose program hasn't started yet: picking one starts it.
    pub idle: Vec<String>,
    /// Shelf entries that aren't connected: picking one asks the owner to connect it.
    pub unconnected: BTreeMap<String, String>,
}

/// How many turns a picked connector's tools stay loaded.
pub const KEEP_TURNS: u32 = 3;

/// Lazy by default: a server's tools go out only when this turn needs them (named with
/// `@name`, picked in the last few turns, or named in the message); every other connector is
/// one short line under `more_tools`, and its tools load when the model picks it.
/// `rules` is the owner's (scope, rule) list: a tool's own rule wins over its server's.
pub fn offer(tools: Vec<McpTool>, rules: &[(String, String)], ask: &str, reach: &Reach) -> Offer {
    let rule = |scope: &str| {
        rules
            .iter()
            .find(|(s, _)| s == scope)
            .map(|(_, r)| r.as_str())
    };
    let blocked = |t: &McpTool| {
        rule(&t.name).or_else(|| rule(&format!("server:{}", t.server))) == Some("block")
    };
    let mut before = 0;
    let mut by_server: BTreeMap<String, Vec<ToolSpec>> = BTreeMap::new();
    for t in tools {
        before += tokens(&ToolSpec {
            name: t.name.clone(),
            description: t.description.clone(),
            parameters: t.parameters.clone(),
        });
        if blocked(&t) {
            continue;
        }
        by_server
            .entry(t.server.clone())
            .or_default()
            .push(ToolSpec {
                name: t.name,
                description: cut(&t.description),
                parameters: t.parameters,
            });
    }
    for name in &reach.idle {
        if rule(&format!("server:{name}")) != Some("block") {
            by_server.entry(name.clone()).or_default();
        }
    }
    let cost = |list: &[ToolSpec]| list.iter().map(tokens).sum::<usize>();
    // `@name` pins a server's tools into the turn, past the budget and ahead of the rest.
    let mut offer = Offer { before, ..Default::default() };
    for name in mentions(ask) {
        if let Some(list) = by_server.remove(&name) {
            offer.after += cost(&list);
            offer.specs.extend(list);
        }
    }
    // Then what was picked lately and what the message names, while the budget lasts.
    let lower = ask.to_lowercase();
    let named = |server: &str| {
        server
            .split(['-', '_'])
            .filter(|w| w.len() >= 4)
            .any(|w| lower.contains(w))
    };
    // What this message names comes before what was picked lately.
    let mut wanted: Vec<String> = by_server.keys().filter(|s| named(s)).cloned().collect();
    wanted.extend(by_server.keys().filter(|s| reach.kept.contains(s) && !named(s)).cloned());
    let reserve = BUDGET / 10; // room for `more_tools` itself
    for server in wanted {
        let list = &by_server[&server];
        if list.is_empty() {
            continue; // not started yet: it loads through a pick
        }
        if offer.after + cost(list) + reserve <= BUDGET {
            let list = by_server.remove(&server).unwrap_or_default();
            offer.after += cost(&list);
            offer.specs.extend(list);
        }
    }
    offer.held = by_server;
    if offer.held.is_empty() && reach.unconnected.is_empty() {
        return offer;
    }
    let more = more_tools(&offer.held, reach);
    offer.after += tokens(&more);
    offer.specs.push(more);
    offer
}

/// The `@name`s in a message: connections, servers or skills the owner pinned for this turn.
pub fn mentions(ask: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (i, _) in ask.match_indices('@') {
        // An address (ana@example.com) is not a mention.
        if ask[..i].chars().last().is_some_and(|c| c.is_alphanumeric()) {
            continue;
        }
        let name: String = ask[i + 1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(64)
            .collect::<String>()
            .to_lowercase();
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The pick list: one short line per connector (about 15 tokens each).
fn more_tools(held: &BTreeMap<String, Vec<ToolSpec>>, reach: &Reach) -> ToolSpec {
    let line = |name: &String, about: Option<&String>| match about {
        Some(a) if !a.is_empty() => format!("- {name}: {}", crate::text::truncate(a, 60)),
        _ => format!("- {name}"),
    };
    let mut text = String::from(
        "Load a connector's tools when this ask needs it; you can use them from your next step.",
    );
    if !held.is_empty() {
        text.push_str("
Connected:
");
        text.push_str(&held.keys().map(|n| line(n, reach.about.get(n))).collect::<Vec<_>>().join("
"));
    }
    if !reach.unconnected.is_empty() {
        text.push_str("
Not connected (picking one asks the owner to connect it):
");
        text.push_str(&reach.unconnected.iter().map(|(n, a)| line(n, Some(a))).collect::<Vec<_>>().join("
"));
    }
    let names: Vec<&String> = held.keys().chain(reach.unconnected.keys()).collect();
    ToolSpec {
        name: MORE_TOOLS.into(),
        description: text,
        parameters: json!({"type": "object", "properties": {"server": {"type": "string", "enum": names}},
                           "required": ["server"]}),
    }
}

/// Loads a held server's tools into this turn's offer; the result tells the model what it got.
pub fn load(
    held: &mut BTreeMap<String, Vec<ToolSpec>>,
    offered: &mut Vec<ToolSpec>,
    args: &str,
) -> (bool, String) {
    let server = serde_json::from_str::<Value>(args)
        .ok()
        .and_then(|v| v["server"].as_str().map(str::to_owned))
        .unwrap_or_default();
    match held.remove(&server) {
        Some(list) => {
            let names: Vec<String> = list.iter().map(|t| t.name.clone()).collect();
            offered.extend(list);
            (
                true,
                format!(
                    "Loaded {} tools from {server}: {}.",
                    names.len(),
                    names.join(", ")
                ),
            )
        }
        None => (
            false,
            format!(
                "No held server called {server:?}. Held: {}.",
                held.keys().cloned().collect::<Vec<_>>().join(", ")
            ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_are_names_after_an_at_sign_not_addresses() {
        assert_eq!(mentions("@google what's due? mail ana@example.com, @Notes"), ["google", "notes"]);
        assert!(mentions("no pins here").is_empty());
    }

    fn tool(server: &str, name: &str, description: &str) -> McpTool {
        McpTool {
            name: format!("mcp__{server}__{name}"),
            server: server.into(),
            tool: name.into(),
            description: description.into(),
            parameters: json!({"type": "object", "properties": {"path": {"type": "string", "description": "A path inside the folder the owner chose."}}}),
            claims_read_only: false,
            claims_destructive: false,
            ui: None,
            for_model: true,
            for_app: true,
        }
    }
    fn many(server: &str, n: usize, topic: &str) -> Vec<McpTool> {
        (0..n)
            .map(|i| {
                tool(
                    server,
                    &format!("t{i}"),
                    &format!("Works with {topic}. {}", "Detail. ".repeat(30)),
                )
            })
            .collect()
    }

    fn reach(about: &[(&str, &str)]) -> Reach {
        Reach {
            about: about.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn nothing_loads_unasked_blocked_tools_are_left_out_and_long_descriptions_cut() {
        let tools = vec![
            tool("notes", "read", "Reads a note."),
            tool("notes", "delete", "Deletes a note."),
            tool("web", "fetch", &"Fetches a page. ".repeat(100)),
            tool("shell", "run", "Runs a command."),
        ];
        let rules = vec![
            ("mcp__notes__delete".into(), "block".into()),
            ("server:shell".into(), "block".into()),
            ("mcp__notes__read".into(), "allow".into()),
        ];
        let o = offer(tools.clone(), &rules, "anything", &Reach::default());
        let names: Vec<&str> = o.specs.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, [MORE_TOOLS], "only the pick list goes out");
        assert_eq!(o.held.keys().collect::<Vec<_>>(), ["notes", "web"]);
        assert!(o.after < o.before, "{} < {}", o.after, o.before);

        let o = offer(tools, &rules, "@notes @web read it", &Reach::default());
        let names: Vec<&str> = o.specs.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["mcp__notes__read", "mcp__web__fetch"]);
        assert!(o.held.is_empty());
        assert_eq!(o.specs[1].description.chars().count(), DESCRIPTION_CAP);
    }

    #[test]
    fn a_tool_rule_wins_over_its_servers_block() {
        let rules = vec![
            ("server:notes".into(), "block".into()),
            ("mcp__notes__read".into(), "ask".into()),
        ];
        let o = offer(
            vec![tool("notes", "read", "r"), tool("notes", "write", "w")],
            &rules,
            "@notes",
            &Reach::default(),
        );
        assert_eq!(o.specs.len(), 1);
        assert_eq!(o.specs[0].name, "mcp__notes__read");
    }

    #[test]
    fn named_or_kept_servers_go_out_and_the_rest_load_when_picked() {
        let mut tools = many("calendar", 20, "meetings and events");
        tools.extend(many("github", 20, "issues and pull requests"));
        tools.extend(many("files", 20, "documents in a folder"));
        let r = Reach { kept: vec!["files".into()], ..reach(&[("calendar", "The owner's Google Calendar"), ("github", ""), ("files", "")]) };
        let o = offer(tools, &[], "Which pull requests are waiting on me in github?", &r);
        assert!(o.after <= BUDGET, "{}", o.after);
        let has = |s: &str| o.specs.iter().any(|t| t.name.starts_with(&format!("mcp__{s}__")));
        assert!(has("github"), "named in the message");
        assert!(o.held.contains_key("calendar") && o.held.contains_key("files"), "files is kept but over budget");
        let more = o.specs.last().unwrap();
        assert_eq!(more.name, MORE_TOOLS);
        assert!(more.description.contains("- calendar: The owner's Google Calendar"), "{}", more.description);

        let (mut held, mut offered) = (o.held, o.specs);
        let (ok, said) = load(&mut held, &mut offered, r#"{"server":"calendar"}"#);
        assert!(ok && said.contains("Loaded 20 tools from calendar"), "{said}");
        assert!(offered.iter().any(|s| s.name == "mcp__calendar__t0"));
        let (ok, said) = load(&mut held, &mut offered, r#"{"server":"nope"}"#);
        assert!(!ok && said.contains("files"), "{said}");
    }

    #[test]
    fn a_kept_server_goes_out_without_a_pick() {
        let tools = vec![tool("notes", "read", "Reads a note.")];
        let r = Reach { kept: vec!["notes".into()], ..Default::default() };
        let o = offer(tools, &[], "and the next one?", &r);
        assert_eq!(o.specs[0].name, "mcp__notes__read");
        assert!(o.held.is_empty());
    }

    #[test]
    fn idle_and_unconnected_connectors_are_lines_to_pick() {
        let mut r = reach(&[("arxiv", "Search and read research papers")]);
        r.idle = vec!["arxiv".into()];
        r.unconnected.insert("notion".into(), "Pages and databases in your workspace".into());
        let o = offer(vec![], &[], "find papers on diffusion", &r);
        assert_eq!(o.specs.len(), 1);
        let d = &o.specs[0].description;
        assert!(d.contains("- arxiv: Search and read research papers"), "{d}");
        assert!(d.contains("Not connected") && d.contains("- notion:"), "{d}");
        assert_eq!(o.specs[0].parameters["properties"]["server"]["enum"], json!(["arxiv", "notion"]));
        assert!(o.held["arxiv"].is_empty(), "not started: no tools yet");
    }

    #[test]
    fn an_at_name_pins_its_server_past_the_budget() {
        let mut tools = many("calendar", 20, "meetings and events");
        tools.extend(many("github", 20, "issues and pull requests"));
        tools.extend(many("files", 20, "documents in a folder"));
        tools.extend(many("notes", 20, "notes"));
        let o = offer(tools, &[], "@files @notes what changed?", &Reach::default());
        let has = |s: &str| o.specs.iter().any(|t| t.name.starts_with(&format!("mcp__{s}__")));
        assert!(has("files") && has("notes"), "pinned servers go out whatever the budget");
        assert!(o.specs[0].name.starts_with("mcp__files__"), "pinned first");
        assert!(o.held.contains_key("calendar") && o.held.contains_key("github"));
    }

    /// What connectors cost a turn that names none of them, at 0, 3 and 10 connected, each
    /// with a realistic 12 tools. Printed for the report: `cargo test -p oscar-core tokens_at -- --nocapture`.
    #[test]
    fn tokens_at_0_3_and_10_connectors() {
        let names = ["gmail", "drive", "calendar", "tasks", "contacts", "github", "notion", "huggingface", "arxiv", "files"];
        let mut lines = vec![];
        for n in [0usize, 3, 10] {
            let tools: Vec<McpTool> = names[..n].iter().flat_map(|s| many(s, 12, "things")).collect();
            let r = reach(&names[..n].iter().map(|s| (*s, "Search and read the owner's things")).collect::<Vec<_>>());
            let o = offer(tools, &[], "what's the capital of France?", &r);
            lines.push(format!("{n} connectors: {} tokens eager, {} lazy", o.before, o.after));
            if n > 0 {
                let per = (o.after - tokens(&more_tools(&BTreeMap::new(), &Reach::default()))) / n;
                assert!(per <= 25, "about 15 tokens a connector, got {per}");
            } else {
                assert_eq!(o.after, 0);
            }
        }
        println!("{}", lines.join("
"));
    }
}
