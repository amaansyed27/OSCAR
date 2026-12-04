//! The nouns OSCAR works with. Storage, turns and surfaces share these types.
use serde::{Deserialize, Serialize};

/// A closed set of words stored as text in SQLite and sent as text to surfaces.
macro_rules! words {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name { $(#[serde(rename = $text)] $variant),+ }
        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
        }
        impl std::str::FromStr for $name {
            type Err = anyhow::Error;
            fn from_str(text: &str) -> anyhow::Result<Self> {
                match text {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(anyhow::anyhow!("Unknown {}: {text}", stringify!($name))),
                }
            }
        }
        impl rusqlite::ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
                Ok(self.as_str().into())
            }
        }
        impl rusqlite::types::FromSql for $name {
            fn column_result(
                value: rusqlite::types::ValueRef<'_>,
            ) -> rusqlite::types::FromSqlResult<Self> {
                value
                    .as_str()?
                    .parse()
                    .map_err(|_| rusqlite::types::FromSqlError::InvalidType)
            }
        }
    };
}

words!(Role {
    User = "user",
    Assistant = "assistant"
});
words!(MessageStatus {
    Pending = "pending",
    Complete = "complete",
    Failed = "failed",
    Interrupted = "interrupted",
});
words!(MemoryState {
    Active = "active",
    Superseded = "superseded",
    Forgotten = "forgotten",
});
words!(
    /// Cleared means the owner reset working context; the source message remains.
    WorkState { Open = "open", Closed = "closed", Cleared = "cleared" }
);
words!(SearchMode {
    Auto = "auto",
    On = "on",
    Off = "off"
});
words!(Theme {
    System = "system",
    Light = "light",
    Dark = "dark"
});

#[derive(Clone, Debug, Serialize)]
pub struct Message {
    pub id: i64,
    pub role: Role,
    pub content: String,
    pub created: String,
    pub status: MessageStatus,
    /// Search rank, present only in ranked history results.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elapsed_ms: Option<f64>,
    /// Set on items OSCAR posted on its own, such as "automation:3:17".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    pub attachments: Vec<AttachmentRef>,
    /// The message that set this one aside (an edit, a regeneration or a branch).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<i64>,
    /// "edit" (an edit or a regeneration) or "branch".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded_kind: Option<String>,
    /// The chat it belongs to: 0 is home, others sit in a project.
    #[serde(default)]
    pub chat: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AttachmentRef {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub bytes: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Memory {
    pub id: i64,
    pub key: String,
    pub text: String,
    pub source: i64,
    pub quote: String,
    pub value: String,
    pub aliases: String,
    pub state: MemoryState,
    pub replaces: Option<i64>,
    pub created: String,
    pub updated: Option<String>,
    pub statement: String,
    pub occurred: Option<String>,
}

/// Something the owner has not finished, or recently did.
#[derive(Clone, Debug, Serialize)]
pub struct Task {
    pub id: i64,
    pub text: String,
    pub source: i64,
    pub state: WorkState,
    pub resolved_source: Option<i64>,
}

/// How the owner asked OSCAR to speak. Preferences never override grounding or safety.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Personalization {
    pub name: String,
    pub background: String,
    pub projects: String,
    pub profile: String,
    pub instructions: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub style: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub length: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub warmth: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub enthusiasm: String,
    /// OSCAR's humour dial, "0" (none) to "4" (playful); empty is the default, dry ("2").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub humor: String,
    /// How bluntly OSCAR says hard things, "0" (gentle) to "4" (blunt); empty is "2".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub bluntness: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub expressiveness: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub emoji: String,
    /// more, less, or default (empty).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub headers: String,
    /// more, less, off, or default (empty).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub visuals: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    /// simple, expert, or default (empty).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub reading_level: String,
    /// Instructions for one area of life or work, used when a message names it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<Area>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Area {
    pub name: String,
    pub instructions: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fallback {
    pub model: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Waterfall {
    pub id: String,
    pub name: String,
    pub models: Vec<Fallback>,
}

fn yes() -> bool {
    true
}
