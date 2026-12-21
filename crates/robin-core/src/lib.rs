//! Window-independent visual novel runtime.

mod story;

pub use story::{Choice, Exit, Node, Story, StoryError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Advance,
    /// Zero-based option index.
    Choose(usize),
    Back,
    Restart,
}

/// A single playthrough. Several sessions can share the same loaded story.
pub struct Session<'a> {
    story: &'a Story,
    current: usize,
    history: Vec<usize>,
}

impl<'a> Session<'a> {
    pub fn new(story: &'a Story) -> Self {
        Self {
            story,
            current: story.start(),
            history: Vec::new(),
        }
    }

    pub fn current(&self) -> &'a Node {
        &self.story.nodes()[self.current]
    }

    pub fn can_go_back(&self) -> bool {
        !self.history.is_empty()
    }

    /// Returns false on an inapplicable action, without changing history.
    pub fn apply(&mut self, action: Action) -> bool {
        let target = match (action, &self.current().then) {
            (Action::Advance, Exit::Goto(to)) => to,
            (Action::Choose(i), Exit::Choices(choices)) => {
                let Some(choice) = choices.get(i) else {
                    return false;
                };
                &choice.to
            }
            (Action::Back, _) => {
                let Some(previous) = self.history.pop() else {
                    return false;
                };
                self.current = previous;
                return true;
            }
            (Action::Restart, _) => {
                self.history.clear();
                self.current = self.story.start();
                return true;
            }
            _ => return false,
        };

        self.history.push(self.current);
        self.current = self.story.position(target);
        true
    }
}
