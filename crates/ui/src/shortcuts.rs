//! Keyboard shortcuts that work anywhere on the page, and the tray menu's commands.

use crate::overlay::{in_a_field, Overlay};
use crate::{session::Session, tauri};
use leptos::{ev, prelude::*};

pub fn start(session: Session, overlay: Overlay) {
    let _ = window_event_listener(ev::keydown, move |e| {
        // not while typing, nor behind an open dialog
        if in_a_field(&e) || overlay.dialog_open() {
            return;
        }
        match (e.ctrl_key(), e.key().to_lowercase().as_str()) {
            (true, "z") => {
                e.prevent_default();
                session.undo();
            }
            (true, "y") => {
                e.prevent_default();
                session.redo();
            }
            (true, "a") => {
                e.prevent_default();
                session.change(|s| s.live.selected = (0..s.bands().len()).collect());
            }
            (_, "delete") if session.state.with_untracked(|s| !s.live.selected.is_empty() && !s.live.locked) => {
                session.edit(|s| s.delete_selected());
            }
            (_, "escape") => session.change(|s| {
                s.select(None);
                s.live.placing = None;
                s.live.sweep = false;
            }),
            _ => {}
        }
    });
    tauri::listen("tray-cmd", move |cmd| {
        session.change(|s| match cmd.as_str() {
            Some("bypass") => s.bypass = !s.bypass,
            Some("mute") => s.mute = !s.mute,
            _ => {}
        });
    });
}
