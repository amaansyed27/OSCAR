//! Made things are named and filed: the migration from the old layout, and rename.
use crate::common;
use common::*;
use oscar_core::{action::Action, artifacts::Kind};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

fn sha(p: &Path) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(std::fs::read(p).unwrap()))
}

/// A thing as the old layout kept it: slug files in its kept version, a copy in
/// `Creations/<title>/`, and no name.
fn legacy(rt: &oscar_core::runtime::Runtime, insides: &Path, kind: Kind, title: &str, files: &[(&str, &[u8])], spec: Value) -> i64 {
    let s = rt.store.lock().unwrap();
    let id = s.artifact_new(kind, title, None).unwrap();
    let kept = insides.join(format!("artifacts/{id}/v1"));
    std::fs::create_dir_all(&kept).unwrap();
    let creations = rt.homes().creations().unwrap().join(oscar_core::home::safe_name(title));
    std::fs::create_dir_all(&creations).unwrap();
    let mut written = BTreeMap::new();
    for (f, bytes) in files {
        std::fs::write(kept.join(f), bytes).unwrap();
        let copy = oscar_core::home::free_name(&creations, f);
        std::fs::write(&copy, bytes).unwrap();
        written.insert(f.to_string(), sha(&copy));
    }
    let names: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
    s.artifact_add(id, 1, &spec.to_string(), "", &kept.display().to_string(), &names, &[], 1, &written).unwrap();
    drop(s);
    // Made before names existed.
    let db = rusqlite::Connection::open(insides.join("oscar.sqlite")).unwrap();
    db.execute("UPDATE artifacts SET name=NULL WHERE id=?1", [id]).unwrap();
    id
}

#[tokio::test]
async fn the_old_layout_is_filed_by_kind_with_human_names() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    let deck = json!({"title": "Sleep Better", "slides": [{"layout": "title", "title": "Sleep Better"}]});
    let a = legacy(&rt, d.path(), Kind::Deck, "Sleep Better", &[("Sleep-Better.pptx", b"one"), ("Sleep-Better.pdf", b"1")], deck.clone());
    // The same title again shared the old folder and got "(2)" copies.
    let b = legacy(&rt, d.path(), Kind::Deck, "Sleep Better", &[("Sleep-Better.pptx", b"two"), ("Sleep-Better.pdf", b"2")], deck);
    let doc = legacy(&rt, d.path(), Kind::Doc, "Pythagoras: a note", &[("Note.latex.pdf", b"tex")], json!({}));
    let run = legacy(&rt, d.path(), Kind::Run, "Run 2026-12-01 10.00", &[("sales_by_month.png", b"png")], json!(null));
    let creations = rt.homes().creations().unwrap();
    // The owner edited the first deck's PDF in the old folder.
    std::fs::write(creations.join("Sleep Better/Sleep-Better.pdf"), b"mine").unwrap();

    let made = rt.act(Action::decode("made", Value::Null).unwrap()).await.unwrap();
    let names: BTreeMap<i64, String> = made.as_array().unwrap().iter().map(|m| (m["id"].as_i64().unwrap(), m["name"].as_str().unwrap().to_owned())).collect();
    assert_eq!(names[&a], "Sleep Better");
    assert!(names[&b].starts_with("Sleep Better, "), "{}", names[&b]);
    assert!(!names[&b].contains('('));
    assert_eq!(names[&doc], "Pythagoras - a note");
    assert_eq!(names[&run], "Sales by month");

    let decks = creations.join("Decks");
    assert_eq!(std::fs::read(decks.join("Sleep Better/Sleep Better.pptx")).unwrap(), b"one");
    assert_eq!(std::fs::read(decks.join(format!("{0}/{0}.pptx", names[&b]))).unwrap(), b"two");
    // The owner's edit moved along; OSCAR's copies (and the "(2)" ones) are gone with the old folder.
    assert_eq!(std::fs::read(decks.join("Sleep Better/Sleep-Better.pdf")).unwrap(), b"mine");
    assert!(!creations.join("Sleep Better").exists());
    assert!(creations.join("Documents/Pythagoras - a note/Pythagoras - a note (LaTeX).pdf").is_file());
    assert!(creations.join("From code/Sales by month/sales_by_month.png").is_file());
    // The kept files carry the name too.
    let kept = &made.as_array().unwrap().iter().find(|m| m["id"] == a).unwrap()["versions"][0];
    assert_eq!(kept["files"], json!(["Sleep Better.pptx", "Sleep Better.pdf"]));
    assert!(Path::new(kept["folder"].as_str().unwrap()).join("Sleep Better.pptx").is_file());

    // Filing again changes nothing.
    let again = rt.act(Action::decode("made", Value::Null).unwrap()).await.unwrap();
    assert_eq!(again, made);
}

#[tokio::test]
async fn a_rename_moves_the_files_and_keeps_versions_linked() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    let spec = json!({"title": "Plan", "slides": [{"layout": "title", "title": "Plan"}]});
    let id = legacy(&rt, d.path(), Kind::Deck, "Plan", &[("Plan.pptx", b"v1")], spec.clone());
    rt.act(Action::decode("made", Value::Null).unwrap()).await.unwrap();
    // A second version, kept and filed as OSCAR keeps it.
    let kept = d.path().join(format!("artifacts/{id}/v2"));
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::write(kept.join("Plan.pptx"), b"v2").unwrap();
    rt.store.lock().unwrap().artifact_add(id, 2, &spec.to_string(), "Shorter", &kept.display().to_string(), &["Plan.pptx".into()], &[], 1, &BTreeMap::new()).unwrap();
    let folder = rt.homes().creations().unwrap().join("Decks/Plan");
    std::fs::create_dir_all(folder.join("Earlier versions/v1")).unwrap();
    std::fs::write(folder.join("Earlier versions/v1/Plan.pptx"), b"v1").unwrap();
    std::fs::write(folder.join("Plan.pptx"), b"v2").unwrap();

    // Taken names are refused, kindly.
    let other = legacy(&rt, d.path(), Kind::Deck, "Exam Week", &[("Exam-Week.pptx", b"x")], json!({}));
    rt.act(Action::decode("made", Value::Null).unwrap()).await.unwrap();
    let taken = rt.act(Action::decode("renameArtifact", json!({"artifact": id, "name": "exam week"})).unwrap()).await;
    assert!(taken.unwrap_err().to_string().contains("already called"));
    let _ = other;

    let renamed = rt.act(Action::decode("renameArtifact", json!({"artifact": id, "name": "Sleep: the plan"})).unwrap()).await.unwrap();
    assert_eq!(renamed["name"], "Sleep - the plan");
    assert_eq!(renamed["versions"].as_array().unwrap().len(), 2);
    for v in renamed["versions"].as_array().unwrap() {
        assert_eq!(v["files"], json!(["Sleep - the plan.pptx"]));
        assert!(Path::new(v["folder"].as_str().unwrap()).join("Sleep - the plan.pptx").is_file());
    }
    let to = rt.homes().creations().unwrap().join("Decks/Sleep - the plan");
    assert!(!folder.exists());
    assert_eq!(std::fs::read(to.join("Sleep - the plan.pptx")).unwrap(), b"v2");
    assert_eq!(std::fs::read(to.join("Earlier versions/v1/Sleep - the plan.pptx")).unwrap(), b"v1");
    // The panel still reads every version by number.
    let file = rt.act(Action::decode("artifactFile", json!({"artifact": id, "version": 1, "file": "Sleep - the plan.pptx"})).unwrap()).await.unwrap();
    assert_eq!(file["bytes"], 2);
}
