//! The Connections window against real windows and the real keymap: what it
//! lists (`list`), the selection and the three actions by real keystrokes
//! (`keys`), the icon buttons by clicks and hovers (`buttons`), and the
//! commands' registration (`commands`), and how long a client-scoped
//! allowance has been held (`held_for`).
//!
//! Named imports, not `use super::*`: see `util/shell.rs` on the macro-expansion
//! budget.

mod agents;
mod buttons;
mod commands;
mod ended;
mod held_for;
mod keys;
mod list;
mod manual_tunnel;
mod support;
