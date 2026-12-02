//! Tools for making things: running code in the OSCAR Box, and the Doc and Deck Wizards.
//! Offered only when the owner's message is about making, running or changing something.
use super::{harness::Found, Intake};
use crate::{
    artifacts::Kind,
    providers::tools::{object, ToolSpec},
    runner::Language,
    runtime::Runtime,
};
use anyhow::{anyhow, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

pub const NAMES: &[&str] = &["run_code", "make_document", "make_deck", "revise_artifact"];

/// Whether the message is about making a file, running code or changing something made.
pub(crate) fn wants_making(text: &str) -> bool {
    static WORDS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)\b(make|create|write|draft|build|generate|turn .{1,40} into|convert|export|render|plot|chart|graph|calculate|compute|analy[sz]e|run|execute|python|node|script|code|docx?|pdf|pptx?|deck|slides?|presentation|report|brief|memo|essay|letter|handout|document|latex|tex|typst|markdown|csv|xlsx|excel|spreadsheet|section \d+|slide \d+|theme)\b").unwrap()
    });
    WORDS.is_match(text)
}

pub(crate) fn specs() -> Vec<ToolSpec> {
    let section = json!({"type": "object", "properties": {
        "heading": {"type": "string"},
        "text": {"type": "string", "description": "light Markdown: paragraphs, '- ' bullets, '1. ' steps, '> ' quotes, '### ' subheads, **bold**, *italic*"},
        "table": {"type": "object", "properties": {"head": {"type": "array", "items": {"type": "string"}}, "rows": {"type": "array", "items": {"type": "array", "items": {"type": "string"}}}}}
    }});
    let slide = json!({"type": "object", "properties": {
        "layout": {"type": "string", "enum": ["title", "statement", "points", "columns", "numbers", "quote", "chart", "closing"]},
        "title": {"type": "string"}, "subtitle": {"type": "string"}, "text": {"type": "string"},
        "points": {"type": "array", "items": {"type": "string"}, "description": "at most 4; 'Head: detail' gives a bold head"},
        "columns": {"type": "array", "items": {"type": "object", "properties": {"heading": {"type": "string"}, "text": {"type": "string"}}}, "description": "2 or 3"},
        "numbers": {"type": "array", "items": {"type": "object", "properties": {"value": {"type": "string"}, "label": {"type": "string"}}}, "description": "2 to 4 figures"},
        "quote": {"type": "string"}, "by": {"type": "string"},
        "chart": {"type": "object", "properties": {"type": {"type": "string", "enum": ["bar", "line"]}, "labels": {"type": "array", "items": {"type": "string"}}, "series": {"type": "array", "items": {"type": "object", "properties": {"name": {"type": "string"}, "values": {"type": "array", "items": {"type": "number"}}}}}}},
        "notes": {"type": "string", "description": "speaker notes"}
    }});
    let theme = json!({"type": "string", "enum": ["paper", "graphite", "field", "dawnlight"], "description": "pick one yourself to suit the topic; never ask the owner before making. paper: warm serif, reports and essays; graphite: dark, pitches; field: clean white, plans and handouts; dawnlight: Dawnlight's colours"});
    vec![
        ToolSpec {
            name: "run_code".into(),
            description: "Run Python 3, Node or a shell script in the OSCAR Box, a sealed Linux sandbox with pandas, matplotlib, openpyxl, python-docx, python-pptx, pptxgenjs, docx, Typst, LaTeX and LibreOffice. Files the code writes in its folder come back to the owner. Attached files can be copied in by name. No network unless asked for; never after reading web pages or files in this turn.".into(),
            parameters: object(
                &[
                    ("language", "string", "python, node or shell"),
                    ("code", "string", "the program; write output files into the current folder"),
                    ("files", "array", "names of files the owner attached, to copy in"),
                    ("network", "boolean", "only if the code must download something"),
                ],
                &["language", "code"],
            ),
        },
        ToolSpec {
            name: "make_document".into(),
            description: "Doc Wizard: make a real document (PDF typeset with Typst, Word DOCX, Markdown, or LaTeX .tex with its PDF) in a house theme. One call makes every format asked for: list them all in formats (\"tex\" whenever the owner asks for LaTeX; its PDF comes with it) and call it once. It is rendered and checked; fix any problems it reports. Write it fully, with real content in short sections, not placeholders. After a first draft, ask the owner what to change.".into(),
            parameters: json!({"type": "object", "properties": {
                "title": {"type": "string"}, "subtitle": {"type": "string"}, "author": {"type": "string", "description": "only a name the owner gave; leave it out rather than write a placeholder"}, "date": {"type": "string"},
                "theme": theme,
                "formats": {"type": "array", "items": {"type": "string", "enum": ["pdf", "docx", "md", "tex"]}, "description": "every format the owner asked for, default pdf. tex is LaTeX source compiled to its PDF: include tex whenever the owner says LaTeX or TeX; the PDF is then LaTeX's own build"},
                "pages": {"type": "integer", "description": "the most pages the owner asked for (\"one-page\" is 1); the PDF is tightened to fit, and a problem says if it still doesn't"},
                "sections": {"type": "array", "items": section}
            }, "required": ["title", "sections"]}),
        },
        ToolSpec {
            name: "make_deck".into(),
            description: "Deck Wizard: make a slide deck (PowerPoint PPTX and its PDF) in a house theme. Start with a title slide and end with a closing one. Vary layouts; at most 4 points a slide, short phrases not sentences; use numbers, quotes, columns and charts where they fit. It is rendered and checked; fix any problems it reports. After a first draft, ask the owner what to change.".into(),
            parameters: json!({"type": "object", "properties": {
                "title": {"type": "string"}, "subtitle": {"type": "string"}, "author": {"type": "string", "description": "only a name the owner gave; leave it out rather than write a placeholder"},
                "theme": theme,
                "slides": {"type": "array", "items": slide}
            }, "required": ["title", "slides"]}),
        },
        ToolSpec {
            name: "revise_artifact".into(),
            description: "Change one part of a document or deck OSCAR made, keeping everything else exactly as it was; it becomes a new version. Use it for any change to something already made (\"make slide 3 a quote\"), never make it again, and never ask the owner which one or for a number: leave artifact out and it is the one open beside the chat, else the newest made here. Give artifact only when the owner names another one under made in the evidence. Parts: title, subtitle, theme, slide N, section N, new slide N, new section N. Give the whole new part; null removes it.".into(),
            parameters: json!({"type": "object", "properties": {
                "artifact": {"type": "integer", "description": "only when the owner means another made thing than the newest: its number from made in the evidence"},
                "part": {"type": "string"},
                "replacement": {"description": "the new slide or section object, or a string for title, subtitle or theme"}
            }, "required": ["part", "replacement"]}),
        },
    ]
}

#[derive(Deserialize)]
struct RunCode {
    language: Language,
    code: String,
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    network: bool,
}

#[derive(Deserialize)]
struct Revise {
    #[serde(default)]
    artifact: Option<i64>,
    part: String,
    #[serde(default)]
    replacement: Value,
}

impl Runtime {
    /// Runs one making tool. Returns the label the owner sees and the result.
    pub(super) async fn making(
        &self,
        name: &str,
        arguments: &str,
        intake: &Intake,
        found: &mut Found,
        cancel: &CancellationToken,
    ) -> (String, Result<Value>) {
        match name {
            "run_code" => match serde_json::from_str::<RunCode>(arguments) {
                Ok(a) => {
                    let label = format!(
                        "Ran {} in the OSCAR Box",
                        match a.language {
                            Language::Python => "Python",
                            Language::Node => "Node",
                            Language::Shell => "a script",
                        }
                    );
                    // Search's guard: after untrusted text, nothing reaches out.
                    if a.network && found.tainted {
                        return (label, Err(anyhow!("Code may not use the network after this turn read a web page, a file or a tool's result. Run it without network.")));
                    }
                    let mut inputs = vec![];
                    for file in &a.files {
                        let id = self.attachment_named(intake, file);
                        if id.is_empty() {
                            return (label, Err(anyhow!("No attached file is called {file}.")));
                        }
                        let read = self
                            .read(move |s| {
                                let a = s.attachment(&id)?;
                                Ok((a.name.clone(), std::fs::read(&a.path)?))
                            })
                            .await;
                        match read {
                            Ok(f) => inputs.push(f),
                            Err(e) => return (label, Err(e)),
                        }
                    }
                    let turn = Some(found.turn);
                    (label, self.run_code(a.language, a.code, inputs, a.network, turn, cancel).await)
                }
                Err(e) => ("Ran code".into(), Err(e.into())),
            },
            "make_document" | "make_deck" => {
                let kind = if name == "make_deck" { Kind::Deck } else { Kind::Doc };
                match serde_json::from_str::<Value>(arguments) {
                    Ok(spec) => {
                        let title = spec["title"].as_str().unwrap_or("").to_owned();
                        let label = format!(
                            "Made {} “{}”",
                            if kind == Kind::Deck { "a deck" } else { "a document" },
                            crate::text::truncate(&title, 50)
                        );
                        (label, self.make(kind, spec, "First draft", None, Some(found.turn), cancel).await)
                    }
                    Err(e) => ("Made a file".into(), Err(e.into())),
                }
            }
            "revise_artifact" => match serde_json::from_str::<Revise>(arguments) {
                Ok(a) => {
                    let (part, chat, open) = (a.part.clone(), intake.chat, intake.open_artifact);
                    let picked = match a.artifact {
                        Some(id) => Ok(Some(id)),
                        None => self.read(move |s| s.artifact_for(&part, chat, open)).await,
                    };
                    let id = match picked {
                        Ok(Some(id)) => id,
                        Ok(None) => return ("Changed a file".into(), Err(anyhow!("Nothing OSCAR made fits that change yet. Ask the owner what to make first."))),
                        Err(e) => return ("Changed a file".into(), Err(e)),
                    };
                    (
                        format!("Changed {} of #{id}", crate::text::truncate(&a.part, 30)),
                        self.revise_artifact(id, &a.part, a.replacement, cancel).await,
                    )
                }
                Err(e) => ("Changed a file".into(), Err(e.into())),
            },
            other => (other.into(), Err(anyhow!("There is no tool called {other}."))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_making_messages_get_the_tools() {
        assert!(wants_making("Make me a deck about our Q3 plan"));
        assert!(wants_making("change slide 3 to a quote"));
        assert!(wants_making("plot this csv"));
        assert!(!wants_making("how are you today?"));
        assert!(!wants_making("what did I say about my sister"));
    }
}
