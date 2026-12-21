use robin_core::{Action::*, Exit, Session, Story, StoryError};

const DEMO: &str = include_str!("../../../assets/last-frame.json");

#[test]
fn both_demo_routes_reach_the_expected_endings() {
    let story = Story::from_json(DEMO).unwrap();
    for (index, ending) in [(0, "print"), (1, "album")] {
        let mut session = Session::new(&story);
        for action in [Advance, Advance, Choose(index), Advance, Advance] {
            assert!(session.apply(action));
        }
        assert_eq!(session.current().id, ending);
        assert!(matches!(session.current().then, Exit::End));
        assert!(!session.apply(Advance));
        assert!(session.apply(Restart));
        assert_eq!(session.current().id, "platform");
        assert!(!session.can_go_back());
    }
}

#[test]
fn invalid_actions_dont_change_history_and_back_reopens_the_choice() {
    let story = Story::from_json(DEMO).unwrap();
    let mut session = Session::new(&story);
    assert!(!session.apply(Choose(0)));
    assert!(!session.apply(Back));
    assert!(session.apply(Advance));
    assert!(session.apply(Advance));
    assert!(!session.apply(Advance));
    assert!(!session.apply(Choose(usize::MAX)));
    assert!(session.apply(Choose(0)));
    assert_eq!(session.current().id, "portrait");
    assert!(session.apply(Back));
    assert!(session.apply(Choose(1)));
    assert_eq!(session.current().id, "timer");
    assert!(session.apply(Back));
    assert!(session.apply(Back));
    assert_eq!(session.current().id, "camera");
}

#[test]
fn manual_loops_consume_exactly_one_action_per_transition() {
    let story = Story::from_json(
        r#"{
        "title":"循环","start":"a",
        "nodes":[{"id":"a","text":"再来一次","then":{"goto":"a"}}]
    }"#,
    )
    .unwrap();
    let mut session = Session::new(&story);
    assert!(session.apply(Advance));
    assert!(session.apply(Back));
    assert!(!session.apply(Back));
}

#[test]
fn rejects_missing_and_duplicate_ids() {
    let parse = |s: &str| Story::from_json(s).unwrap_err();
    assert!(matches!(
        parse(&DEMO.replace(r#""start": "platform""#, r#""start": "404""#)),
        StoryError::MissingStart(_)
    ));
    assert!(matches!(
        parse(&DEMO.replace("portrait", "timer")),
        StoryError::Duplicate(_)
    ));
    for edge in [r#""goto": "camera""#, r#""to": "timer""#] {
        let bad = DEMO.replace(edge, &edge.replace("camera", "404").replace("timer", "404"));
        assert!(matches!(parse(&bad),StoryError::MissingTarget{to,..} if to == "404"));
    }
}

#[test]
fn rejects_unreachable_nodes_typos_and_empty_choices() {
    let bad = DEMO.replace(r#""goto": "camera""#, r#""goto": "last""#);
    assert!(matches!(Story::from_json(&bad),Err(StoryError::Unreachable(id)) if id == "camera"));
    let bad = DEMO.replace("speaker", "speker");
    assert!(matches!(Story::from_json(&bad), Err(StoryError::Json(_))));
    let bad = DEMO.replace(r#""goto": "last""#, r#""choices": []"#);
    assert!(matches!(Story::from_json(&bad), Err(StoryError::Empty(_))));
}
