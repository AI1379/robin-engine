use std::collections::HashMap;

use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Script {
    title: String,
    start: String,
    nodes: Vec<Node>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub speaker: Option<String>,
    pub text: String,
    pub then: Exit,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Exit {
    Goto(String),
    Choices(Vec<Choice>),
    End,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub label: String,
    pub to: String,
}

#[derive(Debug, Error)]
pub enum StoryError {
    #[error("JSON 格式错误：{0}")]
    Json(#[from] serde_json::Error),
    #[error("节点 {0:?} 重复定义")]
    Duplicate(String),
    #[error("起始节点 {0:?} 不存在")]
    MissingStart(String),
    #[error("节点 {from:?} 指向不存在的节点 {to:?}")]
    MissingTarget { from: String, to: String },
    #[error("节点 {0:?} 无法从起点到达")]
    Unreachable(String),
    #[error("{0} 不能为空")]
    Empty(String),
}

/// A validated, immutable script. Node positions are local to this story.
#[derive(Debug)]
pub struct Story {
    title: String,
    start: usize,
    nodes: Vec<Node>,
    index: HashMap<String, usize>,
}

impl Story {
    pub fn from_json(source: &str) -> Result<Self, StoryError> {
        let Script {
            title,
            start,
            nodes,
        } = serde_json::from_str(source)?;
        if title.trim().is_empty() {
            return Err(StoryError::Empty("标题".into()));
        }
        let mut index = HashMap::with_capacity(nodes.len());
        for (i, node) in nodes.iter().enumerate() {
            if node.id.trim().is_empty() {
                return Err(StoryError::Empty(format!("第 {} 个节点的 id", i + 1)));
            }
            if index.insert(node.id.clone(), i).is_some() {
                return Err(StoryError::Duplicate(node.id.clone()));
            }
        }

        let &start = index.get(&start).ok_or(StoryError::MissingStart(start))?;
        let story = Self {
            title,
            start,
            nodes,
            index,
        };
        story.validate()?;
        Ok(story)
    }

    fn validate(&self) -> Result<(), StoryError> {
        // Walk iteratively so long stories and player-driven loops are safe.
        let mut seen = vec![false; self.nodes.len()];
        let mut pending = vec![self.start];
        while let Some(i) = pending.pop() {
            if seen[i] {
                continue;
            }
            seen[i] = true;
            let node = &self.nodes[i];
            let empty = |field: &str| StoryError::Empty(format!("节点 {:?} 的 {field}", node.id));
            if node.text.trim().is_empty() {
                return Err(empty("text"));
            }
            if node.speaker.as_ref().is_some_and(|s| s.trim().is_empty()) {
                return Err(empty("speaker"));
            }
            let target = |to: &str| {
                self.index
                    .get(to)
                    .copied()
                    .ok_or_else(|| StoryError::MissingTarget {
                        from: node.id.clone(),
                        to: to.into(),
                    })
            };
            match &node.then {
                Exit::Goto(to) => pending.push(target(to)?),
                Exit::Choices(choices) => {
                    if choices.is_empty() {
                        return Err(empty("choices"));
                    }
                    for choice in choices {
                        if choice.label.trim().is_empty() {
                            return Err(empty("label"));
                        }
                        pending.push(target(&choice.to)?);
                    }
                }
                Exit::End => {}
            }
        }
        if let Some(i) = seen.iter().position(|&reached| !reached) {
            return Err(StoryError::Unreachable(self.nodes[i].id.clone()));
        }
        Ok(())
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub(crate) fn start(&self) -> usize {
        self.start
    }

    pub(crate) fn position(&self, id: &str) -> usize {
        // Only used with edges from this story after validation.
        self.index[id]
    }
}
