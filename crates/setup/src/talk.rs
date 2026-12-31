//! The few windows of the installer. Windows draws them, so they look, scale and read aloud like the
//! rest of the system.

use windows::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOG_COMMON_BUTTON_FLAGS, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TD_ERROR_ICON,
    TD_INFORMATION_ICON, TDCBF_CANCEL_BUTTON, TDCBF_CLOSE_BUTTON, TDF_ALLOW_DIALOG_CANCELLATION, TDF_SIZE_TO_CONTENT,
    TDF_USE_COMMAND_LINKS, TaskDialogIndirect,
};
use windows::core::{BOOL, HSTRING, PCWSTR};

const YES: i32 = 100;

pub struct Question<'a> {
    pub title: &'a str,
    pub words: &'a str,
    /// The main action, and what it means.
    pub action: &'a str,
    pub note: &'a str,
    /// Something to tick, and whether it is ticked at first.
    pub tick: Option<(&'a str, bool)>,
    /// Only a "Close" beside the action, because there is nothing to cancel any more.
    pub done: bool,
}

/// `None` when it was not agreed to. Otherwise whether the box was ticked.
pub fn ask(question: &Question) -> Option<bool> {
    let label = HSTRING::from(format!("{}\n{}", question.action, question.note));
    let button = TASKDIALOG_BUTTON { nButtonID: YES, pszButtonText: PCWSTR(label.as_ptr()) };
    let others = if question.done { TDCBF_CLOSE_BUTTON } else { TDCBF_CANCEL_BUTTON };
    let tick = question.tick.map(|(words, on)| (HSTRING::from(words), on));
    let (answer, ticked) =
        show(question.title, question.words, Some(&button), others, tick.as_ref(), TD_INFORMATION_ICON);
    (answer == YES).then_some(ticked)
}

pub fn tell(title: &str, words: &str, bad: bool) {
    show(title, words, None, TDCBF_CLOSE_BUTTON, None, if bad { TD_ERROR_ICON } else { TD_INFORMATION_ICON });
}

fn show(
    title: &str,
    words: &str,
    button: Option<&TASKDIALOG_BUTTON>,
    others: TASKDIALOG_COMMON_BUTTON_FLAGS,
    tick: Option<&(HSTRING, bool)>,
    icon: PCWSTR,
) -> (i32, bool) {
    use windows::Win32::UI::Controls::TDF_VERIFICATION_FLAG_CHECKED;
    let (name, title, words) = (HSTRING::from("RunApart Setup"), HSTRING::from(title), HSTRING::from(words));
    let mut flags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT;
    if button.is_some() {
        flags |= TDF_USE_COMMAND_LINKS;
    }
    if tick.is_some_and(|(_, on)| *on) {
        flags |= TDF_VERIFICATION_FLAG_CHECKED;
    }
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: flags,
        dwCommonButtons: others,
        pszWindowTitle: PCWSTR(name.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: icon },
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(words.as_ptr()),
        cButtons: u32::from(button.is_some()),
        pButtons: button.map_or(std::ptr::null(), std::ptr::from_ref),
        pszVerificationText: tick.map_or(PCWSTR::null(), |(t, _)| PCWSTR(t.as_ptr())),
        ..Default::default()
    };
    let (mut answer, mut ticked) = (0, BOOL(0));
    // SAFETY: the texts and the button live until the call returns, which is when it is answered.
    let _ = unsafe { TaskDialogIndirect(&config, Some(&raw mut answer), None, Some(&raw mut ticked)) };
    (answer, ticked.as_bool())
}
