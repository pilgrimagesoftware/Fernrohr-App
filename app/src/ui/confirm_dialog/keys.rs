//! A dialog key as text, for a question that names it in a sentence rather
//! than on a button. Buttons draw their keys as `Kbd`s in the parent module.

use super::{CONFIRM_ALTERNATE_KEY, ConfirmAlternate, DIALOG_KEY_CONTEXT};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::{AsKeystroke as _, KeyContext, Window};

/// [`ConfirmAlternate`]'s key in a dialog as text (`⌘↵` on macOS by default),
/// for a question that names it in a sentence. Read from the live keymap like
/// the button's own key, so the two agree after a rebinding.
pub(crate) fn alternate_key_text(window: &Window) -> String {
    KeyContext::parse(DIALOG_KEY_CONTEXT)
        .ok()
        .and_then(|context| {
            window.highest_precedence_binding_for_action_in_context(&ConfirmAlternate, context)
        })
        .and_then(|binding| {
            binding
                .keystrokes()
                .first()
                .map(|key| Kbd::format(key.as_keystroke()))
        })
        .unwrap_or_else(|| {
            let key = crate::util::keystroke::parse(CONFIRM_ALTERNATE_KEY)
                .expect("the registered default key parses");
            Kbd::format(&key)
        })
}
