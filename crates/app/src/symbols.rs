//! The symbols RunApart uses. Only these are in its font, which is a small part of Phosphor. After a
//! change here, `cargo run -p runapart-tools -- symbols` makes the font again.

macro_rules! symbols {
    ($($name:ident),* $(,)?) => {
        pub use egui_phosphor::regular::{$($name),*};
        #[allow(dead_code, reason = "only read where the font is made and checked")]
        pub const ALL: &[&str] = &[$($name),*];
    };
}

symbols! { APP_WINDOW, ARCHIVE, ARROWS_CLOCKWISE, ARROW_SQUARE_OUT, BRIEFCASE, CAMERA, CARET_DOWN, CARET_RIGHT, CHECK, CHECK_CIRCLE, CIRCLE_DASHED, CLOCK, CODE, DOTS_THREE, DOWNLOAD_SIMPLE, FLASK, FOLDER_OPEN, FOLDER_SIMPLE, GEAR_SIX, GLOBE, HANDSHAKE, HEART, HOUSE, INFO, MAGNIFYING_GLASS, MINUS, MONITOR, MOON, PENCIL_SIMPLE, PLAY, PLAY_CIRCLE, PLUS, QUESTION, SORT_ASCENDING, SQUARES_FOUR, STACK, STAR, STOREFRONT, STUDENT, SUN, TEXT_AA, TRASH, USER, USER_CHECK, USER_SWITCH, WARNING, WARNING_OCTAGON, X, X_CIRCLE }
