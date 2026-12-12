//! macOS notifications through `UNUserNotificationCenter`
//! (`desktop-notifications` D4), so a click reaches the item it was for, and
//! a resolved item's notification can be withdrawn. Also where
//! `NSApplication.isActive` is read (D2), keeping `objc2` in one module.
//!
//! Threads:
//! - Main thread only, through a `MainThreadMarker`: the bundle check,
//!   setting the delegate, and `isActive`.
//! - The notification worker (any thread; the center is thread-safe): adding
//!   and removing requests, and asking for authorization.
//! - The delegate's callbacks and every completion handler run on queues of
//!   the system's choosing, so they touch only `Send` values: the click
//!   channel and an atomic.
//!
//! A process with no bundle identifier - `cargo run`, `cargo test` - never
//! reaches `UNUserNotificationCenter`, which raises an Objective-C exception
//! there; [`backend`] returns `None` and the caller falls back to `notify-rust`.

use super::{Backend, Clicks, Note, system};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, define_class, msg_send};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
    UNNotificationDefaultActionIdentifier, UNNotificationPresentationOptions,
    UNNotificationRequest, UNNotificationResponse, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

/// Whether Fernrohr is the active application; `None` off the main thread.
pub(super) fn app_is_active() -> Option<bool> {
    let main_thread = MainThreadMarker::new()?;
    Some(NSApplication::sharedApplication(main_thread).isActive())
}

/// The notification center's backend and the delegate it needs kept alive,
/// or `None` when this process can't use the center: not on the main thread,
/// or no bundle identifier.
pub(super) fn backend() -> Option<(Arc<dyn Backend>, Box<dyn std::any::Any>)> {
    MainThreadMarker::new()?;
    NSBundle::mainBundle().bundleIdentifier()?;
    let clicks = ClickSlot::default();
    let delegate = Delegate::new(clicks.clone());
    UNUserNotificationCenter::currentNotificationCenter()
        .setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    let backend = Center {
        fallback: system::System::default(),
        clicks,
    };
    Some((Arc::new(backend), Box::new(delegate)))
}

/// Where the delegate sends clicks: the registry's channel, which the first
/// post fills in, since the delegate is set before the registry exists.
type ClickSlot = Arc<parking_lot::Mutex<Option<Clicks>>>;

/// Posts through the notification center.
struct Center {
    /// For a session where authorization failed (not a user's denial).
    fallback: system::System,
    clicks: ClickSlot,
}

impl Backend for Center {
    fn post(&self, id: &str, note: &Note, clicks: &Clicks) -> Result<(), String> {
        match authorization() {
            Authorization::Granted => {}
            Authorization::Denied | Authorization::Pending => return Ok(()),
            Authorization::Failed => return self.fallback.post(id, note, clicks),
        }
        self.clicks.lock().get_or_insert_with(|| clicks.clone());
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&note.title));
        content.setBody(&NSString::from_str(&note.body));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(id),
            &content,
            None,
        );
        let title = note.title.clone();
        let added = RcBlock::new(move |error: *mut NSError| {
            // SAFETY: the center passes either null or a valid `NSError` that
            // lives for the duration of this call.
            if let Some(error) = unsafe { error.as_ref() } {
                log::warn!(
                    target: "fernrohr::notify",
                    "the notification {title:?} wasn't shown: {}",
                    error.localizedDescription()
                );
            }
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, Some(&added));
        Ok(())
    }

    fn withdraw(&self, id: &str) {
        let ids = NSArray::from_retained_slice(&[NSString::from_str(id)]);
        let center = UNUserNotificationCenter::currentNotificationCenter();
        center.removePendingNotificationRequestsWithIdentifiers(&ids);
        center.removeDeliveredNotificationsWithIdentifiers(&ids);
    }
}

/// What asking for permission to post came to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Authorization {
    Granted,
    /// The user said no: post nothing, silently.
    Denied,
    /// Asking failed (an unsigned build, say): use the fallback.
    Failed,
    /// The permission prompt is still up: skip this post.
    Pending,
}

const UNKNOWN: u8 = 0;
const GRANTED: u8 = 1;
const DENIED: u8 = 2;
const FAILED: u8 = 3;
/// Asked, and the user hasn't answered the permission prompt yet.
const ASKED: u8 = 4;

/// The answer, set by the authorization completion handler.
static AUTHORIZATION: AtomicU8 = AtomicU8::new(UNKNOWN);

fn stored() -> Option<Authorization> {
    match AUTHORIZATION.load(Ordering::Acquire) {
        GRANTED => Some(Authorization::Granted),
        DENIED => Some(Authorization::Denied),
        FAILED => Some(Authorization::Failed),
        ASKED => Some(Authorization::Pending),
        _ => None,
    }
}

/// Permission to post alerts: asked once, at the first post. The worker
/// waits for the answer only up to
/// [`crate::consts::NOTIFY_AUTHORIZATION_WAIT`] - enough for a stored answer,
/// which comes back at once - so a user still reading the permission prompt
/// doesn't hold up the posts and withdrawals queued behind it (`Backend` must
/// not wait for the user). Until the answer comes, posts are skipped.
fn authorization() -> Authorization {
    if let Some(known) = stored() {
        return known;
    }
    if AUTHORIZATION
        .compare_exchange(UNKNOWN, ASKED, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return stored().unwrap_or(Authorization::Pending);
    }
    let (answered, answer) = std::sync::mpsc::channel::<()>();
    let completion = RcBlock::new(move |granted: Bool, error: *mut NSError| {
        let value = if !error.is_null() {
            FAILED
        } else if granted.as_bool() {
            GRANTED
        } else {
            DENIED
        };
        AUTHORIZATION.store(value, Ordering::Release);
        log_answer(value);
        let _ = answered.send(());
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert,
            &completion,
        );
    // The center holds its own copy of the block. Dropping ours leaves that
    // copy the sender's only owner, so a handler released without running
    // ends the wait at once.
    drop(completion);
    match answer.recv_timeout(crate::consts::NOTIFY_AUTHORIZATION_WAIT) {
        Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            // Released without an answer: asking failed.
            if AUTHORIZATION
                .compare_exchange(ASKED, FAILED, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                log_answer(FAILED);
            }
        }
    }
    stored().unwrap_or(Authorization::Pending)
}

/// Logs a final answer once, from wherever it was settled.
fn log_answer(value: u8) {
    match value {
        DENIED => {
            log::info!(target: "fernrohr::notify", "notifications are turned off for Fernrohr")
        }
        FAILED => log::info!(
            target: "fernrohr::notify",
            "notification permission couldn't be requested; using the older notification center"
        ),
        _ => {}
    }
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements, and `Delegate`
    // doesn't implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "FernrohrNotificationDelegate"]
    #[ivars = ClickSlot]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: each method's signature matches the protocol's declaration.
    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// A click on the notification's body sends its identifier; a
        /// dismissal sends nothing.
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion: &block2::DynBlock<dyn Fn()>,
        ) {
            // SAFETY: a constant `NSString` the framework defines, read only.
            let default = unsafe { UNNotificationDefaultActionIdentifier };
            if response.actionIdentifier().isEqualToString(default) {
                let id = response.notification().request().identifier().to_string();
                if let Some(clicks) = self.ivars().lock().as_ref() {
                    let _ = clicks.send(id);
                }
            }
            completion.call(());
        }

        /// Nothing while Fernrohr is in front: its own prompt is showing.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            completion.call((UNNotificationPresentationOptions::empty(),));
        }
    }
);

impl Delegate {
    fn new(clicks: ClickSlot) -> Retained<Self> {
        let this = Self::alloc().set_ivars(clicks);
        // SAFETY: `NSObject`'s `init` on a freshly allocated instance.
        unsafe { msg_send![super(this), init] }
    }
}
