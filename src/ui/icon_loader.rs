use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use adw::prelude::*;
use gdk_pixbuf::{Pixbuf, PixbufLoader};
use gtk::glib;

use crate::api::client::TwoFAuthClient;
use crate::api::runtime::{run, run_blocking};

const CACHE_DIR_NAME: &str = "twofauth-client";
const ICON_CACHE_DIR_NAME: &str = "icons";

/// In-memory state of an icon for the lifetime of the process.
enum IconState {
    /// The icon is decoded and ready to use.
    Loaded(Pixbuf),
    /// Loading failed; don't try again until the app restarts.
    Failed,
    /// A load is in flight; these images get the result once it finishes.
    Pending(Vec<glib::WeakRef<gtk::Image>>),
}

thread_local! {
    // Only accessed from the GTK main thread.
    static ICONS: RefCell<HashMap<String, IconState>> = RefCell::new(HashMap::new());
}

pub fn load_account_icon(
    image: &gtk::Image,
    icon_name: Option<&str>,
    client: &Arc<TwoFAuthClient>,
) {
    let Some(icon_name) = icon_name.map(str::trim).filter(|name| !name.is_empty()) else {
        set_fallback_icon(image);
        return;
    };

    let start_load = ICONS.with_borrow_mut(|icons| match icons.get_mut(icon_name) {
        Some(IconState::Loaded(pixbuf)) => {
            image.set_from_pixbuf(Some(pixbuf));
            false
        }
        Some(IconState::Failed) => {
            set_fallback_icon(image);
            false
        }
        Some(IconState::Pending(waiting)) => {
            waiting.push(image.downgrade());
            false
        }
        None => {
            icons.insert(
                icon_name.to_string(),
                IconState::Pending(vec![image.downgrade()]),
            );
            true
        }
    });

    if start_load {
        let icon_name = icon_name.to_string();
        let client = Arc::clone(client);

        glib::spawn_future_local(async move {
            let pixbuf = fetch_icon_bytes(icon_name.clone(), client)
                .await
                .and_then(|bytes| decode_icon(&bytes));

            let waiting = ICONS.with_borrow_mut(|icons| {
                let state = match &pixbuf {
                    Some(pixbuf) => IconState::Loaded(pixbuf.clone()),
                    None => IconState::Failed,
                };

                match icons.insert(icon_name, state) {
                    Some(IconState::Pending(waiting)) => waiting,
                    _ => Vec::new(),
                }
            });

            for image in waiting.iter().filter_map(glib::WeakRef::upgrade) {
                match &pixbuf {
                    Some(pixbuf) => image.set_from_pixbuf(Some(pixbuf)),
                    None => set_fallback_icon(&image),
                }
            }
        });
    }
}

/// Returns the icon bytes from the disk cache, or downloads and caches them.
async fn fetch_icon_bytes(icon_name: String, client: Arc<TwoFAuthClient>) -> Option<Vec<u8>> {
    let cache_path = icon_cache_path(&icon_name)?;

    let cached = {
        let cache_path = cache_path.clone();
        run_blocking(move || fs::read(cache_path).ok().filter(|bytes| !bytes.is_empty()))
            .await
            .flatten()
    };

    if cached.is_some() {
        return cached;
    }

    let bytes = run(async move { client.get_icon(&icon_name).await.ok() })
        .await
        .flatten()
        .filter(|bytes| !bytes.is_empty())?;

    let bytes_for_cache = bytes.clone();

    run_blocking(move || {
        if let Err(error) = save_icon_to_cache(&cache_path, &bytes_for_cache) {
            eprintln!(
                "Could not write icon cache {}: {}",
                cache_path.display(),
                error
            );
        }
    })
    .await;

    Some(bytes)
}

fn icon_cache_path(icon_name: &str) -> Option<PathBuf> {
    let cache_dir = dirs::cache_dir()?
        .join(CACHE_DIR_NAME)
        .join(ICON_CACHE_DIR_NAME);

    Some(cache_dir.join(safe_icon_filename(icon_name)))
}

fn safe_icon_filename(icon_name: &str) -> String {
    Path::new(icon_name)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("icon")
        .to_string()
}

fn save_icon_to_cache(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    fs::write(path, bytes)
}

fn decode_icon(bytes: &[u8]) -> Option<Pixbuf> {
    let loader = PixbufLoader::new();

    if loader.write(bytes).is_err() {
        return None;
    }

    if loader.close().is_err() {
        return None;
    }

    let pixbuf = loader.pixbuf()?;

    pixbuf
        .scale_simple(32, 32, gdk_pixbuf::InterpType::Bilinear)
        .or(Some(pixbuf))
}

fn set_fallback_icon(image: &gtk::Image) {
    image.set_icon_name(Some("dialog-password-symbolic"));
    image.set_pixel_size(32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_icon_filename_keeps_normal_filename() {
        assert_eq!(safe_icon_filename("amazon.png"), "amazon.png");
    }

    #[test]
    fn safe_icon_filename_removes_parent_path_components() {
        assert_eq!(safe_icon_filename("../amazon.png"), "amazon.png");
    }

    #[test]
    fn safe_icon_filename_removes_absolute_path_components() {
        assert_eq!(safe_icon_filename("/tmp/icons/amazon.png"), "amazon.png");
    }

    #[test]
    fn safe_icon_filename_handles_nested_relative_paths() {
        assert_eq!(
            safe_icon_filename("icons/services/amazon.png"),
            "amazon.png"
        );
    }

    #[test]
    fn safe_icon_filename_falls_back_for_empty_name() {
        assert_eq!(safe_icon_filename(""), "icon");
    }

    #[test]
    fn safe_icon_filename_preserves_spaces_and_unicode() {
        assert_eq!(safe_icon_filename("Mein Dienst ü.png"), "Mein Dienst ü.png");
    }
}
