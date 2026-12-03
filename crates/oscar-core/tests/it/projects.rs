//! Projects and chats: a project is a focus, not a separate brain.
use crate::common;
use common::*;
use oscar_core::action::HistoryQuery;

fn ids(rows: Vec<oscar_core::domain::Message>) -> Vec<i64> {
    rows.into_iter().map(|m| m.id).collect()
}

#[test]
fn each_chat_has_its_own_conversation_but_one_memory() {
    let (_d, s) = fresh();
    let home = user(&s, "My sister is called Ayesha");
    let fact = s.save_memory(&new("sister", "My sister is called Ayesha", home, "Ayesha")).unwrap();
    let (thesis, chat) = s.create_project("Thesis").unwrap();
    assert_eq!(s.chat(), chat);
    let a = user(&s, "Chapter 2 is about sampling");
    let b = reply(&s, "Noted, sampling.");
    // Context and the window read the open chat only.
    assert_eq!(ids(s.recent(10).unwrap()), vec![b, a]);
    let view = s.history(&HistoryQuery { visible: true, ..Default::default() }).unwrap();
    assert_eq!(ids(view), vec![a, b]);
    // History searches every chat; memory is one.
    let all = s.history(&HistoryQuery::default()).unwrap();
    assert_eq!(ids(all), vec![home, a, b]);
    // OSCAR recalls home's fact from inside the project.
    let context = s.context_with("what is my sister called?", 4000, None).unwrap();
    assert!(serde_json::to_string(&context).unwrap().contains("Ayesha"), "memory {fact}");
    // Clear and Reset are per chat: home is untouched.
    s.clear_display().unwrap();
    s.reset_context().unwrap();
    assert!(s.recent(10).unwrap().is_empty());
    s.open_chat(0).unwrap();
    assert_eq!(ids(s.recent(10).unwrap()), vec![home]);
    assert_eq!(ids(s.history(&HistoryQuery { visible: true, ..Default::default() }).unwrap()), vec![home]);
    // The project lists its chat and when it was last used.
    let p = s.projects(false).unwrap();
    assert_eq!((p[0].id, p[0].name.as_str(), p[0].chats), (thesis, "Thesis", 1));
    assert!(p[0].last.is_some());
}

#[test]
fn projects_are_renamed_archived_and_chats_move() {
    let (_d, s) = fresh();
    let (p1, c1) = s.create_project("Trip to Goa").unwrap();
    let (p2, _) = s.create_project("Thesis").unwrap();
    s.rename_project(p1, "Goa").unwrap();
    assert!(s.rename_project(p1, "  ").is_err());
    s.move_chat(c1, Some(p2)).unwrap();
    assert_eq!(s.chat_project(c1).unwrap(), Some(p2));
    assert_eq!(s.chats(Some(p2), false).unwrap().len(), 2);
    // Archiving the open chat's project goes home; it comes back intact.
    s.open_chat(c1).unwrap();
    s.archive_project(p2, true).unwrap();
    assert_eq!(s.chat(), 0);
    assert_eq!(s.projects(false).unwrap().len(), 1);
    s.archive_project(p2, false).unwrap();
    assert_eq!(s.projects(false).unwrap().len(), 2);
}

#[test]
fn home_talk_moves_into_a_project_and_unread_replies_show() {
    let (_d, s) = fresh();
    let early = user(&s, "Hello");
    let start = user(&s, "Let's plan the Goa trip");
    let r = reply(&s, "Beaches first?");
    let (goa, _) = s.create_project("Goa").unwrap();
    s.open_chat(0).unwrap();
    let chat = s.move_home_tail(start, goa).unwrap();
    assert_eq!(s.chat(), chat);
    assert_eq!(ids(s.recent(10).unwrap()), vec![r, start]);
    s.open_chat(0).unwrap();
    assert_eq!(ids(s.recent(10).unwrap()), vec![early]);
    // A reply in a chat that isn't open makes its project unread until it is opened.
    s.open_chat(chat).unwrap();
    s.open_chat(0).unwrap();
    assert!(!s.projects(false).unwrap()[0].unread);
    // A reply that lands while its chat is open was seen; leaving doesn't make it unread.
    s.open_chat(chat).unwrap();
    s.add(oscar_core::domain::Role::Assistant, "Seen", oscar_core::domain::MessageStatus::Complete).unwrap();
    s.open_chat(0).unwrap();
    assert!(!s.projects(false).unwrap()[0].unread);
    // One still being written when the owner leaves is new once it lands.
    s.open_chat(chat).unwrap();
    let id = s.add(oscar_core::domain::Role::Assistant, "Later", oscar_core::domain::MessageStatus::Pending).unwrap();
    s.open_chat(0).unwrap();
    s.set_status(id, oscar_core::domain::MessageStatus::Complete).unwrap();
    assert!(s.projects(false).unwrap()[0].unread, "reply {id}");
    s.open_chat(chat).unwrap();
    assert!(!s.projects(false).unwrap()[0].unread);
}
