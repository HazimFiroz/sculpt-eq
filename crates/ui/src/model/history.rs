//! Undo and redo: the EQ and the volume, as they were before each edit.

use super::eq::Eq;
use super::state::State;

const LIMIT: usize = 150;

#[derive(Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
}
#[derive(Clone, PartialEq)]
struct Step {
    eq: Eq,
    vol: f64,
}
impl Step {
    fn of(s: &State) -> Self {
        Step { eq: s.eq.clone(), vol: s.vol }
    }
    fn restore(self, s: &mut State) {
        s.eq = self.eq;
        s.vol = self.vol;
        s.fix_edit();
        s.select(None);
    }
}

impl History {
    /// Call before an edit. Several calls without a change in between make one step.
    pub fn push(&mut self, s: &State) {
        let step = Step::of(s);
        if self.undo.last() == Some(&step) {
            return;
        }
        self.undo.push(step);
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    /// False if there was nothing to undo.
    pub fn undo(&mut self, s: &mut State) -> bool {
        let Some(step) = self.undo.pop() else { return false };
        self.redo.push(Step::of(s));
        step.restore(s);
        true
    }
    pub fn redo(&mut self, s: &mut State) -> bool {
        let Some(step) = self.redo.pop() else { return false };
        self.undo.push(Step::of(s));
        step.restore(s);
        true
    }
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }
}
