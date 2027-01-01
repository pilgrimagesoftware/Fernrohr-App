//! Dialogs whose buttons ignore a key that was already down when they opened.
//!
//! A focused button is pressed by letting go of an Enter or Space that went
//! down on it, and GPUI counts an auto-repeat as going down. So the Enter that
//! opened a dialog - from the palette, say - would press the dialog's first
//! button when let go, if held long enough to repeat. [`OpenGuardedDialog`]
//! opens a dialog that ignores those repeats, wherever in it a button is; a
//! fresh press works as usual. The app opens every dialog through it:
//! `clippy.toml` refuses gpui-kit's own `open_dialog` anywhere else.
//!
//! Not covered: the dialog's own close control, which gpui-kit draws outside
//! the parts a caller fills in, and which only turns the dialog down.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::{Dialog, DialogContent, DialogId};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// Opens dialogs guarded against held keys.
pub(crate) trait OpenGuardedDialog {
    /// gpui-kit's `open_dialog`, guarded.
    fn open_guarded_dialog(
        &mut self,
        cx: &mut App,
        build: impl Fn(GuardedDialog, &mut Window, &mut App) -> GuardedDialog + 'static,
    ) -> DialogId;
}

impl OpenGuardedDialog for Window {
    fn open_guarded_dialog(
        &mut self,
        cx: &mut App,
        build: impl Fn(GuardedDialog, &mut Window, &mut App) -> GuardedDialog + 'static,
    ) -> DialogId {
        #[allow(clippy::disallowed_methods)] // The one guarded call.
        self.open_dialog(cx, move |dialog, window, cx| {
            build(GuardedDialog(dialog), window, cx).0
        })
    }
}

/// gpui-kit's `Dialog`, each part a caller fills in guarded against held keys.
pub(crate) struct GuardedDialog(Dialog);

impl FluentBuilder for GuardedDialog {}

impl GuardedDialog {
    pub(crate) fn title(self, title: impl IntoElement + 'static) -> Self {
        Self(self.0.title(title))
    }

    pub(crate) fn w(self, width: impl Into<Pixels>) -> Self {
        Self(self.0.w(width))
    }

    pub(crate) fn overlay_closable(self, closable: bool) -> Self {
        Self(self.0.overlay_closable(closable))
    }

    pub(crate) fn on_ok(
        self,
        on_ok: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        Self(self.0.on_ok(on_ok))
    }

    pub(crate) fn on_cancel(
        self,
        on_cancel: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        Self(self.0.on_cancel(on_cancel))
    }

    pub(crate) fn child(self, child: impl IntoElement) -> Self {
        Self(self.0.child(IgnoreRepeats::around(child)))
    }

    pub(crate) fn content(
        self,
        build: impl Fn(GuardedContent, &mut Window, &mut App) -> GuardedContent + 'static,
    ) -> Self {
        Self(
            self.0
                .content(move |content, window, cx| build(GuardedContent(content), window, cx).0),
        )
    }

    pub(crate) fn footer(self, footer: impl IntoElement) -> Self {
        Self(self.0.footer(IgnoreRepeats::around(footer)))
    }
}

/// gpui-kit's `DialogContent`, its children guarded against held keys.
pub(crate) struct GuardedContent(DialogContent);

impl GuardedContent {
    pub(crate) fn child(self, child: impl IntoElement) -> Self {
        Self(self.0.child(IgnoreRepeats::around(child)))
    }
}

impl Styled for GuardedContent {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

/// Keeps a repeating Enter or Space from pressing any button in its child, and
/// is otherwise not there: it takes its child's place in the layout. Typing is
/// unaffected: a text field's repeats don't go through the default this
/// prevents.
struct IgnoreRepeats(AnyElement);

impl IgnoreRepeats {
    fn around(child: impl IntoElement) -> Self {
        Self(child.into_any_element())
    }
}

impl Element for IgnoreRepeats {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.on_key_event(|event: &KeyDownEvent, phase, window, _| {
            if phase.capture()
                && event.is_held
                && matches!(event.keystroke.key.as_str(), "enter" | "space")
            {
                window.prevent_default();
            }
        });
        self.0.paint(window, cx);
    }
}

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
