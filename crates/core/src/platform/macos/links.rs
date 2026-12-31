//! Links from the browser, such as the one at the end of a sign-in. macOS gives them to one app for
//! each kind of link. While there are copies of an app, RunApart is that one and asks which copy a
//! link is for. It passes the link on unread and keeps nothing of it.

use std::path::{Path, PathBuf};
use std::sync::{OnceLock, mpsc};
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AnyThread, define_class, msg_send, sel};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSAppleEventSendOptions, NSError, NSString, NSURL,
};

use crate::error::{Error, Result};

/// "GURL", for the class of the message and for the message: open this address.
const OPEN_ADDRESS: u32 = u32::from_be_bytes(*b"GURL");
/// "----", what a message is about.
const DIRECT: u32 = u32::from_be_bytes(*b"----");
/// What macOS answers when the person did not allow it.
const NOT_ALLOWED: isize = -1743;

/// The app this program is in, if it lies where it stays.
fn own_app(program: &Path) -> Option<PathBuf> {
    super::steady_path(program).ok()?;
    program.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_owned)
}

fn file(path: &Path) -> Option<Retained<NSURL>> {
    Some(NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?)))
}

fn receiver(scheme: &str) -> Option<PathBuf> {
    let any = NSURL::URLWithString(&NSString::from_str(&format!("{scheme}://x")))?;
    let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&any)?;
    Some(PathBuf::from(app.path()?.to_string()))
}

pub fn takes_links(scheme: &str, program: &Path) -> super::super::Taken {
    use super::super::Taken;
    match (receiver(scheme), own_app(program)) {
        (Some(now), Some(own)) if crate::process::same_path(&now, &own) => Taken::Ours,
        _ => Taken::Others,
    }
}

fn give(scheme: &str, app: &Path) -> Result<()> {
    let url = file(app).ok_or_else(|| Error::invalid("The path contains unreadable characters."))?;
    let (send, receive) = mpsc::channel();
    let done = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: the system passes a live object or null.
        let _ = send.send(unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string()));
    });
    NSWorkspace::sharedWorkspace().setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
        &url,
        &NSString::from_str(scheme),
        Some(&done),
    );
    match receive.recv_timeout(Duration::from_secs(5)) {
        Ok(Some(why)) => Err(Error::launch(format!("macOS did not change who opens these links: {why}"))),
        _ => Ok(()),
    }
}

/// `_packaged` only matters on Windows.
pub fn take_links(scheme: &str, program: &Path, _packaged: bool) -> Result<()> {
    let own = own_app(program).ok_or_else(|| Error::blocked("RunApart is not in the Applications folder."))?;
    give(scheme, &own)
}

/// Back to the app they belong to.
pub fn return_links(scheme: &str, normal: Option<&Path>) -> Result<()> {
    normal.map_or(Ok(()), |app| give(scheme, app))
}

/// Gives a link to one running copy, like macOS itself would.
pub fn send_link(pid: u32, link: &str) -> Result<()> {
    let to = NSAppleEventDescriptor::descriptorWithProcessIdentifier(pid as libc::pid_t);
    let message = NSAppleEventDescriptor::appleEventWithEventClass_eventID_targetDescriptor_returnID_transactionID(
        OPEN_ADDRESS,
        OPEN_ADDRESS,
        Some(&to),
        -1,
        0,
    );
    let words = NSAppleEventDescriptor::descriptorWithString(&NSString::from_str(link));
    message.setParamDescriptor_forKeyword(&words, DIRECT);
    // The first time macOS may ask the person, so there is time for an answer.
    message.sendEventWithOptions_timeout_error(NSAppleEventSendOptions::WaitForReply, 60.0).map(drop).map_err(|e| {
        Error::launch(if e.code() == NOT_ALLOWED {
            "macOS did not let RunApart pass it on. Allow it in System Settings, Privacy & Security, Automation, and sign in once more.".to_owned()
        } else {
            format!("The app did not take the link: {}", e.localizedDescription())
        })
    })
}

type Receive = Box<dyn Fn(String) + Send + Sync>;
static RECEIVE: OnceLock<Receive> = OnceLock::new();

define_class!(
    // SAFETY: NSObject has no requirements for subclasses, and this one adds no state.
    #[unsafe(super(NSObject))]
    #[name = "RunApartLinks"]
    struct Links;

    impl Links {
        #[unsafe(method(open:reply:))]
        fn open(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            let link = event.paramDescriptorForKeyword(DIRECT).and_then(|d| d.stringValue());
            if let (Some(link), Some(receive)) = (link, RECEIVE.get()) {
                receive(link.to_string());
            }
        }
    }
);

/// Hears of links from now on. Called before the window is made, so that the link that started
/// RunApart is not missed.
pub fn on_links(receive: Receive) {
    if RECEIVE.set(receive).is_err() {
        return;
    }
    // SAFETY: a plain object without state of its own.
    let links: Retained<Links> = unsafe { msg_send![Links::alloc(), init] };
    let target: &AnyObject = &links;
    // SAFETY: the object has this method, with the two arguments that are passed to it.
    unsafe {
        NSAppleEventManager::sharedAppleEventManager().setEventHandler_andSelector_forEventClass_andEventID(
            target,
            sel!(open:reply:),
            OPEN_ADDRESS,
            OPEN_ADDRESS,
        );
    }
    // The manager does not keep it, and it is needed as long as the program runs.
    std::mem::forget(links);
}
