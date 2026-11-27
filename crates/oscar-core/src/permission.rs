//! What a tool call may do without asking. A pure decision over the owner's mode and rules:
//! the model, the router and tool output have no input here, so none of them can grant anything.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Known reads run; every other call asks, every time.
    Ask,
    /// Known reads run; writes ask unless allowed for this session; destructive calls always ask.
    #[default]
    Secure,
    /// Everything runs, and is still logged.
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    /// Reads only what the owner already has.
    Read,
    /// Reads from outside; what it sends (a URL, a query) can carry data out.
    Egress,
    /// Changes something, or OSCAR cannot tell.
    Write,
    Destructive,
}
impl Risk {
    pub fn as_str(self) -> &'static str {
        match self {
            Risk::Read => "read",
            Risk::Egress => "egress",
            Risk::Write => "write",
            Risk::Destructive => "destructive",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    Allow,
    Ask,
    Block,
}
impl Rule {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "allow" => Some(Rule::Allow),
            "ask" => Some(Rule::Ask),
            "block" => Some(Rule::Block),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Run,
    Ask,
    Refuse,
}

/// Everything the decision may look at.
#[derive(Clone, Copy, Debug)]
pub struct Situation {
    pub mode: Mode,
    pub risk: Risk,
    /// The tool's own rule, else its server's.
    pub rule: Option<Rule>,
    /// The owner allowed this tool for the rest of this session.
    pub session_allowed: bool,
    /// Untrusted content (a tool result, a web page) is already in this turn.
    pub tainted: bool,
}

pub fn decide(s: Situation) -> Verdict {
    if s.rule == Some(Rule::Block) {
        return Verdict::Refuse;
    }
    if s.mode == Mode::Full {
        return Verdict::Run;
    }
    if s.risk == Risk::Read {
        return if s.rule == Some(Rule::Ask) {
            Verdict::Ask
        } else {
            Verdict::Run
        };
    }
    // After untrusted content, nothing that sends or changes runs on standing permission:
    // the content may be steering the call.
    if s.tainted || s.rule == Some(Rule::Ask) {
        return Verdict::Ask;
    }
    if s.rule == Some(Rule::Allow) {
        return Verdict::Run;
    }
    match (s.mode, s.risk) {
        (_, Risk::Egress) => Verdict::Run,
        (Mode::Secure, Risk::Write) if s.session_allowed => Verdict::Run,
        _ => Verdict::Ask,
    }
}

/// A server's hints can only raise risk. Its read-only claim is never enough to treat a
/// tool as a read; only the owner's catalog knowledge or the owner can say so.
pub fn mcp_risk(known: Option<Risk>, claims_destructive: bool) -> Risk {
    let base = known.unwrap_or(Risk::Write);
    if claims_destructive {
        base.max(Risk::Destructive)
    } else {
        base
    }
}

/// Arguments made safe to show and store: secret-looking fields and values are hidden.
pub fn redact_arguments(arguments: &str, secrets: &[String]) -> String {
    let mut value: serde_json::Value =
        serde_json::from_str(arguments).unwrap_or(serde_json::Value::String(arguments.into()));
    hide(&mut value, secrets);
    crate::text::truncate(&value.to_string(), 600)
}
fn hide(v: &mut serde_json::Value, secrets: &[String]) {
    use serde_json::Value;
    match v {
        Value::Object(map) => {
            for (k, item) in map.iter_mut() {
                let key = k.to_lowercase();
                let named = [
                    "key",
                    "token",
                    "secret",
                    "password",
                    "passwd",
                    "auth",
                    "cookie",
                    "bearer",
                    "credential",
                ]
                .iter()
                .any(|w| key.contains(w));
                if named && !item.is_null() {
                    *item = Value::String("[redacted]".into());
                } else {
                    hide(item, secrets);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|i| hide(i, secrets)),
        Value::String(s) => *s = redact_text(s, secrets),
        _ => {}
    }
}
/// Hides known secret values and anything shaped like an API key.
pub fn redact_text(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_owned();
    for s in secrets.iter().filter(|s| s.len() >= 6) {
        out = out.replace(s.as_str(), "[redacted]");
    }
    let keyish = regex::Regex::new(
        r"(?i)\b(?:sk|gsk|tvly|nvapi|xai|ghp|gho|github_pat|glpat|hf|pk|rk)[-_][A-Za-z0-9_\-]{12,}|\bAIza[0-9A-Za-z_\-]{20,}|\bBearer\s+[A-Za-z0-9._\-]{12,}|\b[A-Fa-f0-9]{40,}\b|\b[A-Za-z0-9+/]{48,}={0,2}",
    )
    .unwrap();
    keyish.replace_all(&out, "[redacted]").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(mode: Mode, risk: Risk) -> Situation {
        Situation {
            mode,
            risk,
            rule: None,
            session_allowed: false,
            tainted: false,
        }
    }

    #[test]
    fn modes_differ_where_the_owner_expects() {
        use Verdict::*;
        for mode in [Mode::Ask, Mode::Secure, Mode::Full] {
            assert_eq!(decide(at(mode, Risk::Read)), Run);
        }
        assert_eq!(decide(at(Mode::Ask, Risk::Write)), Ask);
        assert_eq!(decide(at(Mode::Secure, Risk::Write)), Ask);
        assert_eq!(decide(at(Mode::Full, Risk::Destructive)), Run);
        let session = Situation {
            session_allowed: true,
            ..at(Mode::Secure, Risk::Write)
        };
        assert_eq!(decide(session), Run);
        assert_eq!(
            decide(Situation {
                session_allowed: true,
                ..at(Mode::Ask, Risk::Write)
            }),
            Ask,
            "Ask mode asks every time"
        );
        assert_eq!(
            decide(Situation {
                session_allowed: true,
                ..at(Mode::Secure, Risk::Destructive)
            }),
            Ask,
            "a session allowance never covers destructive calls"
        );
    }

    #[test]
    fn untrusted_content_removes_standing_permission() {
        for risk in [Risk::Egress, Risk::Write, Risk::Destructive] {
            let s = Situation {
                rule: Some(Rule::Allow),
                session_allowed: true,
                tainted: true,
                ..at(Mode::Secure, risk)
            };
            assert_eq!(decide(s), Verdict::Ask, "{risk:?}");
        }
        assert_eq!(
            decide(Situation {
                tainted: true,
                ..at(Mode::Secure, Risk::Read)
            }),
            Verdict::Run
        );
    }

    #[test]
    fn block_wins_everywhere_and_hints_only_raise_risk() {
        for mode in [Mode::Ask, Mode::Secure, Mode::Full] {
            let s = Situation {
                rule: Some(Rule::Block),
                ..at(mode, Risk::Read)
            };
            assert_eq!(decide(s), Verdict::Refuse);
        }
        assert_eq!(
            mcp_risk(None, false),
            Risk::Write,
            "a read-only claim is not trusted"
        );
        assert_eq!(mcp_risk(Some(Risk::Read), true), Risk::Destructive);
        assert_eq!(mcp_risk(Some(Risk::Read), false), Risk::Read);
    }

    #[test]
    fn arguments_never_keep_secrets() {
        let shown = redact_arguments(
            r#"{"path":"C:/notes.txt","api_key":"abc","nested":{"Authorization":"x"},"text":"use gsk_ABCDEFGHIJKLMNOPQRSTUV and hunter2hunter2"}"#,
            &["hunter2hunter2".into()],
        );
        assert!(shown.contains("C:/notes.txt"));
        for secret in ["abc\"", "\"x\"", "gsk_ABCDEF", "hunter2"] {
            assert!(!shown.contains(secret), "{secret} leaked in {shown}");
        }
    }
}
