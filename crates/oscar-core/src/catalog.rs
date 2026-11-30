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
        id: "memory",
        name: "Knowledge graph",
        summary: "A separate note graph kept in a file; OSCAR's own memory stays apart.",
        runtime: "node",
        command: "npx",
        args: &["-y", "@modelcontextprotocol/server-memory@2.2.2"],
        needs_folder: false,
        license: "MIT",
        risks: &[
            ("read_graph", Read),
            ("search_nodes", Read),
            ("open_nodes", Read),
            ("create_entities", Write),
            ("create_relations", Write),
            ("add_observations", Write),
            ("delete_entities", Destructive),
            ("delete_observations", Destructive),
            ("delete_relations", Destructive),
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
];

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
    if let Transport::Builtin { name } = &server.transport {
        if name == crate::accounts::google::SERVER {
            return crate::accounts::google::tools()
                .into_iter()
                .find(|t| t.0 == tool)
                .map(|t| if t.3 { Risk::Read } else { Risk::Write });
        }
        return None;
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
