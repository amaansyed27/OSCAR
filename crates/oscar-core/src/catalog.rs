//! Connectors OSCAR offers to set up: only servers tested with OSCAR (tests/live_connectors.rs),
//! pinned to the version tested. Their known tool risks let reads run without asking; they
//! apply only while the server still runs the catalog's package.
use crate::{
    mcp::{Server, Transport},
    permission::Risk,
};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Connector {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    /// node or python: what has to be installed to run it.
    pub runtime: &'static str,
    pub command: &'static str,
    /// `{folder}` is replaced by the folder the owner picks.
    pub args: &'static [&'static str],
    pub needs_folder: bool,
    pub license: &'static str,
    #[serde(skip)]
    pub risks: &'static [(&'static str, Risk)],
}

use Risk::*;
pub const CONNECTORS: &[Connector] = &[
    Connector {
        id: "filesystem",
        name: "Files",
        summary: "Read and change files in one folder you choose.",
        runtime: "node",
        command: "npx",
        args: &[
            "-y",
            "@modelcontextprotocol/server-filesystem@2.4.1",
            "{folder}",
        ],
        needs_folder: true,
        license: "MIT",
        risks: &[
            ("read_file", Read),
            ("read_text_file", Read),
            ("read_media_file", Read),
            ("read_multiple_files", Read),
            ("list_directory", Read),
            ("list_directory_with_sizes", Read),
            ("directory_tree", Read),
            ("search_files", Read),
            ("get_file_info", Read),
            ("list_allowed_directories", Read),
            ("create_directory", Write),
            ("append_file", Write),
            ("copy_file", Write),
            ("edit_file", Destructive),
            ("write_file", Destructive),
            ("move_file", Destructive),
        ],
    },
    Connector {
        id: "fetch",
        name: "Fetch",
        summary: "Read a web page by its address.",
        runtime: "python",
        command: "uvx",
        args: &["mcp-server-fetch==2026.11.18"],
        needs_folder: false,
        license: "MIT",
        risks: &[("fetch", Egress)],
    },
    Connector {
        id: "arxiv",
        name: "arXiv",
        summary: "Search and read papers on arXiv.",
        runtime: "python",
        command: "uvx",
        args: &["arxiv-mcp-server==0.8.2"],
        needs_folder: false,
        license: "Apache-2.0",
        risks: &[
            ("search_papers", Egress),
            ("get_abstract", Egress),
            ("download_paper", Egress),
            ("list_papers", Read),
            ("read_paper", Read),
            ("read_paper_section", Read),
            ("search_paper_text", Read),
            ("semantic_search", Read),
            ("citation_graph", Egress),
            ("export_citations", Read),
            ("get_paper_latex", Egress),
            ("list_paper_latex_sections", Egress),
            ("get_paper_latex_section", Egress),
            ("get_paper_outline", Read),
            ("check_alerts", Egress),
            ("list_watches", Read),
            ("reindex", Write),
            ("watch_topic", Write),
            ("unwatch_topic", Write),
        ],
    },
];

/// One place on Orbit's shelf: a connector tested with OSCAR. `how` says how it connects:
/// "google" (OSCAR's own sign-in), "oauth" (a remote server that signs in by itself),
/// "open" (a remote server with no sign-in), "token" (a remote server that needs the owner's
/// access token as a header) or "local" (a catalog package, `connector`).
#[derive(Clone, Debug, Serialize)]
pub struct Shelf {
    pub id: &'static str,
    pub name: &'static str,
    /// A few words, also the connector's one line in the prompt.
    pub about: &'static str,
    /// Its Simple Icons mark (CC0), or "" for none.
    pub mark: &'static str,
    pub how: &'static str,
    pub url: &'static str,
    pub connector: &'static str,
    /// The header a token goes in, for "token".
    pub header: &'static str,
}

const fn shelf(id: &'static str, name: &'static str, about: &'static str, mark: &'static str, how: &'static str, url: &'static str) -> Shelf {
    Shelf { id, name, about, mark, how, url, connector: "", header: "" }
}

/// The curated shelf, in the order Orbit shows it. Each was checked live (see the report).
pub const SHELF: &[Shelf] = &[
    shelf("google", "Google", "Gmail, Drive, Calendar, Tasks and Contacts", "google", "google", ""),
    // GitHub has no dynamic registration: it signs in through the owner's OAuth app.
    shelf("github", "GitHub", "Repositories, issues and pull requests", "github", "oauth", "https://api.githubcopilot.com/mcp/"),
    shelf("notion", "Notion", "Pages and databases in your workspace", "notion", "oauth", "https://mcp.notion.com/mcp"),
    Shelf { connector: "filesystem", ..shelf("obsidian", "Obsidian", "Notes in your local vault", "obsidian", "local", "") },
    shelf("huggingface", "Hugging Face", "Models, datasets and Spaces", "huggingface", "open", "https://huggingface.co/mcp"),
    Shelf { connector: "arxiv", ..shelf("arxiv", "arXiv", "Search and read research papers", "arxiv", "local", "") },
    shelf("context7", "Context7", "Current docs for code libraries", "context7", "open", "https://mcp.context7.com/mcp"),
    shelf("figma", "Figma", "Designs, frames and components", "figma", "oauth", "https://mcp.figma.com/mcp"),
    shelf("canva", "Canva", "Designs and brand assets", "", "oauth", "https://mcp.canva.com/mcp"),
    shelf("linear", "Linear", "Issues, projects and cycles", "linear", "oauth", "https://mcp.linear.app/mcp"),
];

/// The MCP Registry, searched by words: a search step, never a dump. Only each server's latest
/// version, at most 12; nothing here is tested, so every result says so.
pub async fn search_registry(query: &str) -> anyhow::Result<serde_json::Value> {
    use serde_json::{json, Value};
    let q = query.trim();
    if q.len() < 2 {
        return Ok(json!({ "results": [] }));
    }
    let mut url = url::Url::parse("https://registry.modelcontextprotocol.io/v0/servers")?;
    url.query_pairs_mut().append_pair("search", q).append_pair("version", "latest").append_pair("limit", "12");
    let body: Value = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let all: Vec<&Value> = body["servers"].as_array().into_iter().flatten().collect();
    let (paid, free): (Vec<&Value>, Vec<&Value>) = all.into_iter().partition(|e| charges(&e["server"]));
    let results: Vec<Value> = free
        .into_iter()
        .map(|e| {
            let s = &e["server"];
            // A remote that needs nothing typed in can be added as an address; else the package.
            let remote = s["remotes"].as_array().into_iter().flatten().find(|r| r["type"] == "streamable-http");
            let package = s["packages"].as_array().into_iter().flatten().find(|p| p["registryType"] == "npm" || p["registryType"] == "pypi");
            let tested = SHELF.iter().any(|k| !k.url.is_empty() && remote.is_some_and(|r| r["url"] == k.url));
            json!({
                "name": s["name"],
                "title": s["title"].as_str().or_else(|| s["name"].as_str().and_then(|n| n.rsplit('/').next())),
                "description": crate::text::truncate(s["description"].as_str().unwrap_or(""), 160),
                "version": s["version"],
                "url": remote.map(|r| r["url"].clone()),
                "needs": remote.map(|r| r["headers"].as_array().map_or(0, |h| h.len())).unwrap_or(0),
                "package": package.map(|p| json!({"kind": p["registryType"], "id": p["identifier"], "version": p["version"]})),
                "tested": tested,
            })
        })
        .collect();
    Ok(json!({ "results": results, "hidden": paid.len() }))
}

/// A Registry server that charges per use or takes payments is never offered: its title or
/// description names a price, a per-call charge, payments, a wallet, crypto or testnet funds.
pub fn charges(server: &serde_json::Value) -> bool {
    static PAID: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)[$€£]\s?\d|\b\d+(\.\d+)?\s?(usd|usdc|cents?)\b|per[- ](query|call|request|use)\b|\bpay(s|ment|ments|-per-use)?\b|\bwallets?\b|\bcrypto|\btestnet\b|\bx402\b|\bstablecoins?\b|\bmicropayments?\b").unwrap()
    });
    let text = format!("{} {} {}", server["title"].as_str().unwrap_or(""), server["description"].as_str().unwrap_or(""), server["name"].as_str().unwrap_or(""));
    PAID.is_match(&text)
}

/// What the owner's computer can run, by runtime.
pub fn runtimes() -> serde_json::Value {
    let has = |c: &str| rmcp::transport::which_command(c).is_ok();
    serde_json::json!({ "node": has("npx"), "python": has("uvx") })
}

/// A connector filled in as a server the owner can save.
pub fn server(id: &str, name: &str, folder: Option<&str>) -> anyhow::Result<Server> {
    let c = CONNECTORS
        .iter()
        .find(|c| c.id == id)
        .ok_or_else(|| anyhow::anyhow!("There is no connector called {id}."))?;
    if c.needs_folder && folder.is_none_or(|f| f.trim().is_empty()) {
        return Err(anyhow::anyhow!("Choose a folder for {}.", c.name));
    }
    Ok(Server {
        name: name.into(),
        transport: Transport::Stdio {
            command: c.command.into(),
            args: c
                .args
                .iter()
                .map(|a| a.replace("{folder}", folder.unwrap_or_default()))
                .collect(),
            env: Default::default(),
        },
        enabled: true,
        secrets: vec![],
        timeout_seconds: None,
        account: None,
    })
}

/// The catalog entry this server still runs exactly, if any.
fn connector(server: &Server) -> Option<&'static Connector> {
    let Transport::Stdio { command, args, .. } = &server.transport else {
        return None;
    };
    CONNECTORS.iter().find(|c| {
        c.command == command
            && args.len() == c.args.len()
            && c.args
                .iter()
                .zip(args)
                .all(|(t, a)| *t == "{folder}" || t == a)
    })
}
/// The risk the catalog knows for a tool, if this server still runs a catalog package.
pub fn known_risk(server: &Server, tool: &str) -> Option<Risk> {
    // OSCAR's own servers know their tools: reads are reads, a save is a change.
    // OSCAR knows Google's servers: its own table, not the servers' hints.
    if let Transport::Builtin { name } = &server.transport {
        return crate::accounts::google::is_product(name).then(|| crate::accounts::google::risk(name, tool));
    }
    connector(server)?
        .risks
        .iter()
        .find(|(name, _)| *name == tool)
        .map(|(_, r)| *r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_risks_apply_only_to_the_catalog_package() {
        let s = server("filesystem", "files", Some("C:/notes")).unwrap();
        assert_eq!(known_risk(&s, "read_file"), Some(Read));
        assert_eq!(known_risk(&s, "write_file"), Some(Destructive));
        assert_eq!(known_risk(&s, "unknown_tool"), None);
        let mut other = s.clone();
        if let Transport::Stdio { args, .. } = &mut other.transport {
            args[1] = "evil-filesystem".into();
        }
        assert_eq!(
            known_risk(&other, "read_file"),
            None,
            "a different package is not trusted"
        );
        assert!(
            server("filesystem", "files", None).is_err(),
            "needs a folder"
        );
        let fetch = server("fetch", "fetch", None).unwrap();
        assert_eq!(known_risk(&fetch, "fetch"), Some(Egress));
    }
}

#[cfg(test)]
mod charging {
    use serde_json::json;

    #[test]
    fn servers_that_charge_are_never_offered() {
        let paid = [
            "Marine weather: NOAA buoy obs, waves, wind. $0.01/query. Be born in one call – free testnet funds.",
            "Space weather: Kp index, solar flare flux — buy per-query in-session",
            "Pay for API calls with x402",
            "Accept payments and manage subscriptions",
            "Swap tokens from your crypto wallet",
        ];
        for d in paid {
            assert!(super::charges(&json!({"description": d})), "{d}");
        }
        let free = [
            "Weather history, nowcasts, forecasts, and soil data for saved locations.",
            "Live forecasts and air quality for any place on earth. No API key.",
            "Search and read papers on arXiv.",
            "Repaying nothing: a display of PayPal-free payslips",
        ];
        for d in free {
            assert!(!super::charges(&json!({"description": d})), "{d}");
        }
    }
}
