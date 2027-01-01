//! A dialog key as text, for a question that names it in a sentence rather
//! than on a button. Buttons draw their keys as `Kbd`s in the parent module.

use super::{ConfirmAlternate, DIALOG_KEY_CONTEXT};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::{AsKeystroke as _, KeyContext, Window};

/// [`ConfirmAlternate`]'s key in a dialog as text (`⌘↵` on macOS by default),
/// for a question that names it in a sentence. Read from the live keymap like
/// the button's own key, so the two agree after a rebinding. `None` when the
/// user removed the key.
pub(crate) fn alternate_key_text(window: &Window) -> Option<String> {
    let context = KeyContext::parse(DIALOG_KEY_CONTEXT).ok()?;
    let binding =
        window.highest_precedence_binding_for_action_in_context(&ConfirmAlternate, context)?;
    let key = binding.keystrokes().first()?;
    Some(Kbd::format(key.as_keystroke()))
}
