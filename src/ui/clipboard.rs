use adw::prelude::*;
use gtk::{gdk, glib};

/// Seconds after which a copied OTP code is removed from the clipboard.
///
/// Keep in sync with the "Copied – clears in 30 s" message in `main_window.rs`.
pub const CLEAR_AFTER_SECONDS: u32 = 30;

/// Mime type that tells clipboard managers (e.g. KDE Klipper) not to
/// keep the content in their history.
const PASSWORD_MANAGER_HINT: &str = "x-kde-passwordManagerHint";

/// Copies a secret to the clipboard and clears it again after
/// [`CLEAR_AFTER_SECONDS`], unless something else was copied meanwhile.
pub fn copy_secret(secret: &str) -> bool {
    let Some(display) = gdk::Display::default() else {
        return false;
    };

    let clipboard = display.clipboard();

    let provider = gdk::ContentProvider::new_union(&[
        gdk::ContentProvider::for_value(&secret.to_value()),
        gdk::ContentProvider::for_bytes(
            PASSWORD_MANAGER_HINT,
            &glib::Bytes::from_static(b"secret"),
        ),
    ]);

    if clipboard.set_content(Some(&provider)).is_err() {
        return false;
    }

    let secret = secret.to_string();

    glib::timeout_add_seconds_local_once(CLEAR_AFTER_SECONDS, move || {
        glib::spawn_future_local(async move {
            if let Ok(Some(current)) = clipboard.read_text_future().await
                && current == secret
            {
                clipboard.set_text("");
            }
        });
    });

    true
}
