use cmdgui_shared::{PaneId, SplitDirection};

/// Recursive binary split-pane layout tree inside a single workspace tab.
#[derive(Clone, Debug, PartialEq)]
pub enum PaneNode {
    Leaf(PaneId),
    Split {
        direction: SplitDirection,
        ratio: f32,
        first: Box<PaneNode>,
        second: Box<PaneNode>,
    },
}

impl PaneNode {
    pub fn leaf(id: PaneId) -> Self {
        Self::Leaf(id)
    }

    pub fn pane_ids(&self) -> Vec<PaneId> {
        let mut out = Vec::new();
        self.collect_ids(&mut out);
        out
    }

    fn collect_ids(&self, out: &mut Vec<PaneId>) {
        match self {
            Self::Leaf(id) => out.push(id.clone()),
            Self::Split { first, second, .. } => {
                first.collect_ids(out);
                second.collect_ids(out);
            }
        }
    }

    /// Replaces the target leaf with a split containing `[target, new_id]`.
    pub fn split_pane(
        &mut self,
        target: &PaneId,
        direction: SplitDirection,
        new_id: PaneId,
    ) -> bool {
        match self {
            Self::Leaf(id) if id == target => {
                let existing = Self::Leaf(id.clone());
                *self = Self::Split {
                    direction,
                    ratio: 0.5,
                    first: Box::new(existing),
                    second: Box::new(Self::Leaf(new_id)),
                };
                true
            }
            Self::Leaf(_) => false,
            Self::Split { first, second, .. } => {
                first.split_pane(target, direction, new_id.clone())
                    || second.split_pane(target, direction, new_id)
            }
        }
    }

    /// Removes `target` leaf and collapses its parent split to the surviving sibling.
    pub fn close_pane(self, target: &PaneId) -> Option<Self> {
        match self {
            Self::Leaf(id) => {
                if &id == target {
                    None
                } else {
                    Some(Self::Leaf(id))
                }
            }
            Self::Split {
                direction,
                ratio,
                first,
                second,
            } => match (first.close_pane(target), second.close_pane(target)) {
                (None, None) => None,
                (Some(surviving), None) | (None, Some(surviving)) => Some(surviving),
                (Some(f), Some(s)) => Some(Self::Split {
                    direction,
                    ratio,
                    first: Box::new(f),
                    second: Box::new(s),
                }),
            },
        }
    }

    /// Updates the split ratio at `path` (`false` = first child, `true` = second child), clamped to `0.15..=0.85`.
    pub fn set_split_ratio(&mut self, path: &[bool], next_ratio: f32) -> bool {
        match self {
            Self::Leaf(_) => false,
            Self::Split {
                ratio,
                first,
                second,
                ..
            } => {
                if let Some((&branch, rest)) = path.split_first() {
                    if branch {
                        second.set_split_ratio(rest, next_ratio)
                    } else {
                        first.set_split_ratio(rest, next_ratio)
                    }
                } else {
                    *ratio = next_ratio.clamp(0.15, 0.85);
                    true
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_closes_leaves_cleanly() {
        let p1 = PaneId::new("pane-1");
        let p2 = PaneId::new("pane-2");
        let p3 = PaneId::new("pane-3");

        let mut tree = PaneNode::leaf(p1.clone());
        assert!(tree.split_pane(&p1, SplitDirection::Horizontal, p2.clone()));
        assert!(tree.split_pane(&p2, SplitDirection::Vertical, p3.clone()));
        assert_eq!(tree.pane_ids(), vec![p1.clone(), p2.clone(), p3.clone()]);

        let collapsed = tree.close_pane(&p2).expect("tree remains");
        assert_eq!(collapsed.pane_ids(), vec![p1.clone(), p3]);

        let collapsed = collapsed.close_pane(&p1).expect("p3 remains");
        assert_eq!(collapsed.pane_ids().len(), 1);
    }

    #[test]
    fn set_split_ratio_clamps_and_updates_nested_splits() {
        let p1 = PaneId::new("pane-1");
        let p2 = PaneId::new("pane-2");
        let p3 = PaneId::new("pane-3");

        let mut tree = PaneNode::leaf(p1.clone());
        assert!(tree.split_pane(&p1, SplitDirection::Horizontal, p2.clone()));
        assert!(tree.split_pane(&p2, SplitDirection::Vertical, p3));

        assert!(tree.set_split_ratio(&[], 0.99));
        assert!(matches!(tree, PaneNode::Split { ratio, .. } if (ratio - 0.85).abs() < f32::EPSILON));

        assert!(tree.set_split_ratio(&[true], 0.05));
        if let PaneNode::Split { second, .. } = &tree {
            assert!(matches!(**second, PaneNode::Split { ratio, .. } if (ratio - 0.15).abs() < f32::EPSILON));
        } else {
            panic!("expected root split");
        }
    }
}
