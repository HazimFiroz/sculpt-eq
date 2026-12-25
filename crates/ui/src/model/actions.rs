//! What the header's and dock's controls do to the session.

use super::js;
use super::state::{Edit, Slot, State};

/// The gains shown in the header, dock and status bar, in dB.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    /// The EQ's largest boost.
    pub boost: f64,
    /// The preamp slider: Auto's value or the user's own.
    pub preamp: f64,
    /// Added while slot B plays.
    pub compare: f64,
    /// Everything together, as written to the file.
    pub total: f64,
}

impl Slot {
    pub fn other(self) -> Slot {
        match self {
            Slot::A => Slot::B,
            Slot::B => Slot::A,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Slot::A => "A",
            Slot::B => "B",
        }
    }
}

impl State {
    pub fn levels(&self) -> Levels {
        let (boost, compare) = (self.eq.peak_boost(), self.compare_gain());
        let preamp = if self.auto_pre { -boost } else { self.eq.trim };
        Levels { boost, preamp, compare, total: preamp + self.vol + compare }
    }
    /// The user's own preamp takes over from Auto.
    pub fn set_preamp(&mut self, db: f64) {
        self.auto_pre = false;
        self.eq.trim = db;
    }
    /// Turning Auto off keeps its last value.
    pub fn toggle_auto(&mut self) {
        if self.auto_pre {
            self.eq.trim = js::round_to(self.levels().preamp, 1);
        }
        self.auto_pre = !self.auto_pre;
    }

    /// The edit target a freshly loaded EQ starts with.
    fn default_edit(&self) -> Edit {
        match (self.eq.ms, self.eq.sides_match()) {
            (true, _) => Edit::M,
            (false, true) => Edit::Linked,
            (false, false) => Edit::L,
        }
    }
    /// Linking replaces the right channel's EQ with the left one's.
    pub fn linking_changes_right(&self, to: Edit) -> bool {
        to == Edit::Linked && !self.eq.sides_match()
    }
    pub fn set_edit(&mut self, to: Edit) {
        if self.linking_changes_right(to) {
            self.eq.r = self.eq.l.clone();
        }
        self.edit = to;
        self.select(None);
    }
    pub fn toggle_mid_side(&mut self) {
        self.eq.ms = !self.eq.ms;
        self.edit = self.default_edit();
        self.select(None);
    }

    /// Show and play the other slot. The current EQ is kept in its slot, except the empty one of "B: EQ off".
    pub fn set_slot(&mut self, to: Slot) {
        if !(self.live.slot == Slot::B && self.cmp.flat) {
            self.live.slots[self.live.slot as usize] = Some(self.eq.clone());
        }
        self.live.slot = to;
        let eq = if to == Slot::B && self.cmp.flat { Some(self.eq.cleared()) } else { self.live.slots[to as usize].clone() };
        if let Some(eq) = eq {
            self.eq = eq;
        }
        self.edit = self.default_edit();
        self.select(None);
    }
    pub fn copy_slot(&mut self) {
        self.live.slots[self.live.slot.other() as usize] = Some(self.eq.clone());
    }
    /// What B is: a second EQ, or the EQ switched off. While B plays, this goes through A and back, so that B's own EQ
    /// is kept (or brought back) and the change is heard at once.
    pub fn set_compare_flat(&mut self, flat: bool) {
        if flat == self.cmp.flat {
            return;
        }
        let on_b = self.live.slot == Slot::B;
        if on_b {
            self.set_slot(Slot::A);
        }
        self.cmp.flat = flat;
        if on_b {
            self.set_slot(Slot::B);
        }
    }

    pub fn delete_selected(&mut self) {
        let gone = std::mem::take(&mut self.live.selected);
        let mut i = 0;
        self.bands_mut().retain(|_| {
            i += 1;
            !gone.contains(&(i - 1))
        });
    }
}
