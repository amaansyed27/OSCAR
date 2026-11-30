//! Which MCP tools a request carries. Every tool's schema costs prompt tokens on every step,
//! so blocked tools are left out, long descriptions are cut, and above a budget only the
//! servers that look relevant to the message go out, with `more_tools` to load another.

use crate::mcp::McpTool;
use crate::providers::tools::ToolSpec;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

/// Estimated tokens of tool schemas one request may carry before servers are held back.
pub const BUDGET: usize = 4000;
/// A description longer than this is cut; the inputs schema says the rest.
pub const DESCRIPTION_CAP: usize = 400;
pub const MORE_TOOLS: &str = "more_tools";
/// Everyday words and the word tool descriptions tend to use instead (matched as stems).
const SYNONYMS: &[(&str, &str)] = &[
    ("folder", "direc"),
    ("document", "file"),
    ("note", "file"),
    ("website", "fetch"),
    ("page", "fetch"),
    ("link", "url"),
    ("remember", "memor"),
];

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

/// `rules` is the owner's (scope, rule) list: a tool's own rule wins over its server's.
pub fn offer(tools: Vec<McpTool>, rules: &[(String, String)], ask: &str) -> Offer {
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
    let mut words: HashMap<String, String> = HashMap::new();
    for t in tools {
        before += tokens(&ToolSpec {
            name: t.name.clone(),
            description: t.description.clone(),
            parameters: t.parameters.clone(),
        });
        if blocked(&t) {
            continue;
        }
        let text = words.entry(t.server.clone()).or_default();
        text.push_str(&format!(" {} {} {}", t.server, t.tool, t.description).to_lowercase());
        by_server
            .entry(t.server.clone())
            .or_default()
            .push(ToolSpec {
                name: t.name,
                description: cut(&t.description),
                parameters: t.parameters,
            });
    }
    let cost = |list: &[ToolSpec]| list.iter().map(tokens).sum::<usize>();
    // `@name` pins a server's tools into the turn, past the budget and ahead of the rest.
    let mut pinned: Vec<ToolSpec> = vec![];
    for name in mentions(ask) {
        if let Some(list) = by_server.remove(&name) {
            pinned.extend(list);
        }
    }
    let budget = BUDGET.saturating_sub(cost(&pinned));
    let total: usize = by_server.values().map(|l| cost(l)).sum();
    if total <= budget {
        let after = total + cost(&pinned);
        let mut specs = pinned;
        specs.extend(by_server.into_values().flatten());
        return Offer {
            after,
            specs,
            before,
            ..Default::default()
        };
    }
    // Over budget: the servers the message mentions most go first, then by name.
    // Words match on their first five letters, plus a few everyday names for the same thing.
    let mut asked: Vec<String> = Vec::new();
    for w in ask
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 4)
    {
        asked.push(w.chars().take(5).collect());
        for (plain, theirs) in SYNONYMS {
            if w.starts_with(plain) {
                asked.push((*theirs).into());
            }
        }
    }
    let score = |server: &str| {
        let text = &words[server];
        let name = server.to_lowercase();
        asked.iter().filter(|w| text.contains(w.as_str())).count()
            + 10 * usize::from(asked.iter().any(|w| name.contains(w.as_str())))
    };
    let mut order: Vec<(usize, String)> = by_server.keys().map(|s| (score(s), s.clone())).collect();
    order.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut offer = Offer {
        before,
        after: cost(&pinned),
        specs: pinned,
        ..Default::default()
    };
    let reserve = BUDGET / 10; // room for `more_tools` itself
    for (_, server) in order {
        let list = by_server.remove(&server).unwrap_or_default();
        if offer.after + cost(&list) + reserve <= BUDGET {
            offer.after += cost(&list);
            offer.specs.extend(list);
        } else {
            offer.held.insert(server, list);
        }
    }
    let more = more_tools(&offer.held);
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

fn more_tools(held: &BTreeMap<String, Vec<ToolSpec>>) -> ToolSpec {
    let names: Vec<&String> = held.keys().collect();
    let list = held
        .iter()
        .map(|(s, l)| format!("{s} ({} tools)", l.len()))
        .collect::<Vec<_>>()
        .join(", ");
    ToolSpec {
        name: MORE_TOOLS.into(),
        description: format!(
            "Some connected servers' tools are not loaded, to save space: {list}. Call this with a server's name to load its tools; you can use them from your next step."
        ),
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

    #[test]
    fn a_small_set_goes_out_whole_less_blocked_tools_and_with_long_descriptions_cut() {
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
        let o = offer(tools, &rules, "anything");
        let names: Vec<&str> = o.specs.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["mcp__notes__read", "mcp__web__fetch"]);
        assert!(o.held.is_empty());
        assert_eq!(o.specs[1].description.chars().count(), DESCRIPTION_CAP);
        assert!(o.after < o.before, "{} < {}", o.after, o.before);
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
            "",
        );
        assert_eq!(o.specs.len(), 1);
        assert_eq!(o.specs[0].name, "mcp__notes__read");
    }

    #[test]
    fn over_budget_the_servers_the_message_names_go_out_and_the_rest_load_on_request() {
        let mut tools = many("calendar", 20, "meetings and events");
        tools.extend(many("github", 20, "issues and pull requests"));
        tools.extend(many("files", 20, "documents in a folder"));
        let o = offer(
            tools,
            &[],
            "Which pull requests are waiting on me in github?",
        );
        assert!(o.after <= BUDGET, "{}", o.after);
        assert!(o.specs.iter().any(|s| s.name.starts_with("mcp__github__")));
        assert!(o.held.contains_key("calendar") && o.held.contains_key("files"));
        let more = o.specs.last().unwrap();
        assert_eq!(more.name, MORE_TOOLS);
        assert!(more.description.contains("calendar (20 tools)"));

        let (mut held, mut offered) = (o.held, o.specs);
        let (ok, said) = load(&mut held, &mut offered, r#"{"server":"calendar"}"#);
        assert!(
            ok && said.contains("Loaded 20 tools from calendar"),
            "{said}"
        );
        assert!(offered.iter().any(|s| s.name == "mcp__calendar__t0"));
        let (ok, said) = load(&mut held, &mut offered, r#"{"server":"nope"}"#);
        assert!(!ok && said.contains("files"), "{said}");
    }

    #[test]
    fn an_at_name_pins_its_server_past_the_budget() {
        let mut tools = many("calendar", 20, "meetings and events");
        tools.extend(many("github", 20, "issues and pull requests"));
        tools.extend(many("files", 20, "documents in a folder"));
        tools.extend(many("notes", 20, "notes"));
        let o = offer(tools, &[], "@files @notes what changed in github?");
        let has = |s: &str| o.specs.iter().any(|t| t.name.starts_with(&format!("mcp__{s}__")));
        assert!(has("files") && has("notes"), "pinned servers go out whatever the budget");
        assert!(o.specs[0].name.starts_with("mcp__files__"), "pinned first");
        assert!(o.held.contains_key("calendar"));
    }
}
