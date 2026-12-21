use std::time::{Duration, Instant};

use robin_core::{Action, Session, Story};
use unicode_segmentation::UnicodeSegmentation;

const INTERVAL: Duration = Duration::from_millis(38);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Story(Action),
    ToggleUi,
}

/// Wall time and text animation belong to the player, never to the story graph.
pub struct Playback<'a> {
    pub session: Session<'a>,
    pub hidden: bool,
    visible: usize,
    deadline: Instant,
}

impl<'a> Playback<'a> {
    pub fn new(story: &'a Story, now: Instant) -> Self {
        Self {
            session: Session::new(story),
            hidden: false,
            visible: 0,
            deadline: now,
        }
    }

    pub fn text(&self) -> &'a str {
        &self.session.current().text[..self.visible]
    }

    pub fn complete(&self) -> bool {
        self.visible == self.session.current().text.len()
    }

    pub fn next_tick(&self) -> Option<Instant> {
        (!self.complete() && !self.hidden).then_some(self.deadline)
    }

    pub fn tick(&mut self, now: Instant) -> bool {
        let before = self.visible;
        let line = &self.session.current().text;
        if !self.hidden {
            for part in line[self.visible..].graphemes(true) {
                if self.deadline > now {
                    break;
                }
                self.visible += part.len();
                self.deadline += INTERVAL;
            }
        }
        before != self.visible
    }

    pub fn input(&mut self, input: Input, now: Instant) {
        if self.hidden || input == Input::ToggleUi {
            self.hidden = !self.hidden;
            self.deadline = now;
            return;
        }
        let Input::Story(action) = input else { return };
        match action {
            // A click first finishes the line. It must never choose a route.
            Action::Advance if !self.complete() => {
                self.visible = self.session.current().text.len();
                return;
            }
            Action::Choose(_) if !self.complete() => return,
            _ => {}
        }
        if self.session.apply(action) {
            self.visible = if action == Action::Back {
                self.session.current().text.len()
            } else {
                0
            };
            self.deadline = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Input::Story as Send;

    #[test]
    fn reveal_keeps_graphemes_and_click_never_advances_twice() {
        let story = Story::from_json(
            r#"{
            "title":"测试","start":"a","nodes":[
              {"id":"a","text":"é好","then":{"goto":"b"}},
              {"id":"b","text":"到了","then":"end"}
            ]
        }"#,
        )
        .unwrap();
        let now = Instant::now();
        let mut play = Playback::new(&story, now);
        assert!(play.tick(now));
        assert_eq!(play.text(), "e\u{301}");
        play.input(Send(Action::Advance), now);
        assert_eq!(play.text(), "e\u{301}好");
        assert!(play.next_tick().is_none());
        play.input(Send(Action::Advance), now);
        assert_eq!(play.session.current().id, "b");
        play.input(Send(Action::Back), now);
        assert!(play.complete());
    }

    #[test]
    fn hiding_pauses_the_timer_and_click_restores_without_advancing() {
        let story = Story::from_json(crate::DEMO).unwrap();
        let now = Instant::now();
        let later = now + Duration::from_secs(1);
        let mut play = Playback::new(&story, now);
        play.input(Input::ToggleUi, now);
        assert!(play.next_tick().is_none());
        assert!(!play.tick(later));
        play.input(Send(Action::Advance), later);
        assert!(!play.hidden);
        assert!(play.tick(later));
        assert_eq!(play.text(), "还");
        assert!(play.tick(later + Duration::from_secs(5)));
        assert!(play.complete());
    }
}
