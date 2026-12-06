use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use adw::prelude::*;
use gtk::glib;

use crate::api::client::{ApiError, OtpResponse, TwoFAuthClient};
use crate::api::runtime::{run, run_blocking};
use crate::i18n::{api_error_message, tr};
use crate::models::account::TwoFAccount;
use crate::models::group::TwoFGroup;
use crate::storage::config::load_config;
use crate::storage::keyring::load_token;
use crate::storage::ui_state::{UiState, load_ui_state, save_ui_state};
use crate::ui::clipboard::copy_secret;
use crate::ui::connection::with_details;
use crate::ui::icon_loader::load_account_icon;

/// Keyboard shortcuts (GTK accelerator syntax).
const SHORTCUT_SEARCH: &str = "<Control>f";
const SHORTCUT_REFRESH: &str = "F5";
const SHORTCUT_REFRESH_ALT: &str = "<Control>r";
const SHORTCUT_SHORTCUTS: &str = "<Control>question";
const SHORTCUT_COPY: &str = "<Control>c";
const SHORTCUT_CLOSE: &str = "Escape";

/// Wait time before retrying a failed automatic TOTP refresh.
const OTP_RETRY_DELAY: Duration = Duration::from_secs(5);

enum UiError {
    Api(ApiError),
    Internal(String),
}

impl UiError {
    fn message(&self) -> String {
        match self {
            Self::Api(error) => api_error_message(error),
            Self::Internal(error) => error.clone(),
        }
    }
}

struct LoadedData {
    client: Arc<TwoFAuthClient>,
    accounts: Vec<TwoFAccount>,
    groups: Vec<TwoFGroup>,
}

struct OtpSyncState {
    server_time: SystemTime,
    received_at: Instant,
    period_index: u64,
}

/// Pages of the main window's content stack.
const PAGE_LOADING: &str = "loading";
const PAGE_ERROR: &str = "error";
const PAGE_EMPTY: &str = "empty";
const PAGE_LIST: &str = "list";

/// Widgets and state of the main window that are needed to (re)load accounts.
#[derive(Clone)]
struct MainView {
    accounts: Rc<RefCell<Vec<TwoFAccount>>>,
    groups: Rc<RefCell<Vec<TwoFGroup>>>,
    ui_state: Rc<RefCell<UiState>>,
    /// Set once the connection is established; shared by all requests of this window.
    client: Rc<RefCell<Option<Arc<TwoFAuthClient>>>>,
    account_list: gtk::ListBox,
    search: gtk::SearchEntry,
    stack: gtk::Stack,
    error_page: adw::StatusPage,
    empty_page: adw::StatusPage,
    settings_button: gtk::Button,
    toast_overlay: adw::ToastOverlay,
    refresh_button: gtk::Button,
    loading: Rc<Cell<bool>>,
}

impl MainView {
    /// Loads the connection, accounts and groups from the server.
    ///
    /// Already displayed accounts stay visible while loading; a failed
    /// refresh is then reported with a toast instead of the error page.
    fn reload(&self) {
        if self.loading.replace(true) {
            return;
        }

        self.refresh_button.set_sensitive(false);

        let had_data = self.client.borrow().is_some();

        if !had_data {
            self.stack.set_visible_child_name(PAGE_LOADING);
        }

        let view = self.clone();

        glib::spawn_future_local(async move {
            match load_accounts().await {
                Ok(loaded) => {
                    *view.accounts.borrow_mut() = loaded.accounts;

                    *view.groups.borrow_mut() = loaded
                        .groups
                        .into_iter()
                        .filter(|group| group.id != 0)
                        .collect();

                    *view.client.borrow_mut() = Some(loaded.client);

                    view.rebuild();
                }

                Err(error) => view.show_load_error(error, had_data),
            }

            view.loading.set(false);
            view.refresh_button.set_sensitive(true);
        });
    }

    fn show_load_error(&self, error: Option<UiError>, had_data: bool) {
        // An invalid token or broken stored settings cannot be fixed by
        // retrying; offer the settings instead.
        let needs_settings = matches!(
            error,
            Some(UiError::Api(ApiError::AuthenticationFailed) | UiError::Internal(_))
        );

        if had_data {
            let toast = adw::Toast::new(&tr("Could not load accounts"));

            if needs_settings {
                toast.set_button_label(Some(&tr("Open settings")));
                toast.set_action_name(Some("app.settings"));
            } else {
                toast.set_button_label(Some(&tr("Try again")));
                toast.set_action_name(Some("win.refresh"));
            }

            self.toast_overlay.add_toast(toast);
            return;
        }

        let details = error.map(|error| error.message()).unwrap_or_default();

        self.error_page
            .set_description(Some(&glib::markup_escape_text(&details)));
        self.settings_button.set_visible(needs_settings);
        self.stack.set_visible_child_name(PAGE_ERROR);
    }

    /// Rebuilds the account list using the current search text.
    fn rebuild(&self) {
        let Some(client) = self.client.borrow().clone() else {
            return;
        };

        let search_text = self.search.text();

        let has_rows = rebuild_account_list(
            &self.account_list,
            &self.accounts.borrow(),
            &self.groups.borrow(),
            &search_text,
            &self.ui_state,
            &client,
        );

        if has_rows {
            self.stack.set_visible_child_name(PAGE_LIST);
            return;
        }

        let description = if search_text.trim().is_empty() {
            Some(tr("Accounts are managed in the 2FAuth web interface."))
        } else {
            None
        };

        self.empty_page.set_description(description.as_deref());
        self.stack.set_visible_child_name(PAGE_EMPTY);
    }
}

pub fn build_main_window(app: &adw::Application) -> adw::ApplicationWindow {
    let header = adw::HeaderBar::new();

    let title = gtk::Label::new(Some(&tr("TwoFAuth Client")));
    title.add_css_class("title");
    header.set_title_widget(Some(&title));

    let refresh_button = gtk::Button::from_icon_name("view-refresh-symbolic");
    refresh_button.set_tooltip_text(Some(&tr("Refresh")));
    refresh_button.set_action_name(Some("win.refresh"));
    header.pack_start(&refresh_button);

    let menu_button = gtk::MenuButton::new();
    menu_button.set_icon_name("open-menu-symbolic");

    let menu = gtk::gio::Menu::new();
    menu.append(Some(&tr("Refresh")), Some("win.refresh"));
    menu.append(Some(&tr("Settings")), Some("app.settings"));
    menu.append(Some(&tr("Keyboard shortcuts")), Some("win.shortcuts"));
    menu.append(Some(&tr("About TwoFAuth Client")), Some("win.about"));

    menu_button.set_menu_model(Some(&menu));
    header.pack_end(&menu_button);

    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some(&tr("Search accounts...")));
    search.set_hexpand(true);

    let account_list = gtk::ListBox::new();
    account_list.set_selection_mode(gtk::SelectionMode::Single);
    account_list.add_css_class("boxed-list");

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&account_list));

    let spinner = gtk::Spinner::new();
    spinner.set_spinning(true);
    spinner.set_size_request(32, 32);

    let loading_page = adw::StatusPage::builder()
        .title(tr("Loading accounts..."))
        .child(&spinner)
        .build();

    let retry_button = gtk::Button::with_label(&tr("Try again"));
    retry_button.set_action_name(Some("win.refresh"));
    retry_button.add_css_class("pill");
    retry_button.add_css_class("suggested-action");

    let settings_button = gtk::Button::with_label(&tr("Open settings"));
    settings_button.set_action_name(Some("app.settings"));
    settings_button.add_css_class("pill");
    settings_button.set_visible(false);

    let error_buttons = gtk::Box::new(gtk::Orientation::Vertical, 12);
    error_buttons.set_halign(gtk::Align::Center);
    error_buttons.append(&retry_button);
    error_buttons.append(&settings_button);

    let error_page = adw::StatusPage::builder()
        .icon_name("network-error-symbolic")
        .title(tr("Could not load accounts"))
        .child(&error_buttons)
        .build();

    let empty_page = adw::StatusPage::builder()
        .icon_name("system-search-symbolic")
        .title(tr("No accounts found"))
        .build();

    for page in [&loading_page, &error_page, &empty_page] {
        page.add_css_class("compact");
    }

    let stack = gtk::Stack::new();
    stack.set_vexpand(true);
    stack.add_named(&loading_page, Some(PAGE_LOADING));
    stack.add_named(&error_page, Some(PAGE_ERROR));
    stack.add_named(&empty_page, Some(PAGE_EMPTY));
    stack.add_named(&scrolled, Some(PAGE_LIST));
    stack.set_visible_child_name(PAGE_LOADING);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);

    content.append(&search);
    content.append(&stack);

    let toast_overlay = adw::ToastOverlay::new();
    toast_overlay.set_child(Some(&content));
    toast_overlay.set_vexpand(true);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&header);
    root.append(&toast_overlay);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(tr("TwoFAuth Client"))
        .default_width(420)
        .default_height(640)
        .content(&root)
        .build();

    let view = MainView {
        accounts: Rc::new(RefCell::new(Vec::new())),
        groups: Rc::new(RefCell::new(Vec::new())),
        ui_state: Rc::new(RefCell::new(load_ui_state().unwrap_or_default())),
        client: Rc::new(RefCell::new(None)),
        account_list: account_list.clone(),
        search: search.clone(),
        stack,
        error_page,
        empty_page,
        settings_button,
        toast_overlay,
        refresh_button,
        loading: Rc::new(Cell::new(false)),
    };

    let about_action = gtk::gio::SimpleAction::new("about", None);

    {
        let window = window.clone();

        about_action.connect_activate(move |_, _| {
            show_about_dialog(&window);
        });
    }

    window.add_action(&about_action);

    let shortcuts_action = gtk::gio::SimpleAction::new("shortcuts", None);

    {
        let window = window.clone();

        shortcuts_action.connect_activate(move |_, _| {
            show_shortcuts_dialog(&window);
        });
    }

    window.add_action(&shortcuts_action);

    let refresh_action = gtk::gio::SimpleAction::new("refresh", None);

    {
        let view = view.clone();

        refresh_action.connect_activate(move |_, _| {
            view.reload();
        });
    }

    window.add_action(&refresh_action);

    let search_action = gtk::gio::SimpleAction::new("search", None);

    {
        let search = search.clone();

        search_action.connect_activate(move |_, _| {
            search.grab_focus();
        });
    }

    window.add_action(&search_action);

    app.set_accels_for_action("win.refresh", &[SHORTCUT_REFRESH, SHORTCUT_REFRESH_ALT]);
    app.set_accels_for_action("win.search", &[SHORTCUT_SEARCH]);
    app.set_accels_for_action("win.shortcuts", &[SHORTCUT_SHORTCUTS]);

    {
        let view = view.clone();

        search.connect_search_changed(move |_| {
            view.rebuild();
        });
    }

    {
        let view = view.clone();
        let window = window.clone();

        account_list.connect_row_activated(move |_list, row| {
            let Ok(account_id) = row.widget_name().as_str().parse::<u64>() else {
                return;
            };

            let Some(client) = view.client.borrow().clone() else {
                return;
            };

            let account = view
                .accounts
                .borrow()
                .iter()
                .find(|account| account.id == account_id)
                .cloned();

            if let Some(account) = account {
                show_otp_dialog(&window, account, client, Rc::clone(&view.accounts));
            }
        });
    }

    view.reload();

    window
}

/// Builds a client from the stored configuration and keyring token.
///
/// This does blocking I/O and must not run on the GTK main thread.
fn connect_with_stored_settings() -> Result<TwoFAuthClient, UiError> {
    let config = load_config().map_err(|error| UiError::Internal(error.to_string()))?;

    let token = load_token().map_err(|error| UiError::Internal(error.to_string()))?;

    TwoFAuthClient::new(config.server_url, token, config.allow_insecure_http).map_err(UiError::Api)
}

/// Loads the connection, accounts and groups.
///
/// `Err(None)` means the background task failed unexpectedly.
async fn load_accounts() -> Result<LoadedData, Option<UiError>> {
    let client = run_blocking(connect_with_stored_settings)
        .await
        .ok_or(None)?
        .map_err(Some)?;

    let client = Arc::new(client);

    let (accounts, groups) = {
        let client = Arc::clone(&client);

        run(async move {
            let accounts = client.get_accounts().await?;

            let groups = client.get_groups().await.unwrap_or_default();

            Ok::<_, ApiError>((accounts, groups))
        })
        .await
        .ok_or(None)?
        .map_err(|error| Some(UiError::Api(error)))?
    };

    Ok(LoadedData {
        client,
        accounts,
        groups,
    })
}

fn rebuild_account_list(
    list: &gtk::ListBox,
    accounts: &[TwoFAccount],
    groups: &[TwoFGroup],
    search_text: &str,
    ui_state: &Rc<RefCell<UiState>>,
    client: &Arc<TwoFAuthClient>,
) -> bool {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }

    let search_text = search_text.trim().to_lowercase();
    let searching = !search_text.is_empty();

    let filtered_accounts: Vec<&TwoFAccount> = accounts
        .iter()
        .filter(|account| {
            search_text.is_empty()
                || account.service.to_lowercase().contains(&search_text)
                || account.account.to_lowercase().contains(&search_text)
        })
        .collect();

    if filtered_accounts.is_empty() {
        return false;
    }

    if groups.is_empty() {
        for account in filtered_accounts {
            let row = build_account_row(account, client);
            list.append(&row);
        }

        return true;
    }

    for group in groups {
        let grouped_accounts: Vec<&TwoFAccount> = filtered_accounts
            .iter()
            .copied()
            .filter(|account| account.group_id == Some(group.id))
            .collect();

        if grouped_accounts.is_empty() {
            continue;
        }

        let visible_count = grouped_accounts.len() as u64;

        let count = if searching {
            visible_count
        } else {
            group.twofaccounts_count
        };

        append_collapsible_group(
            list,
            &group.name,
            count,
            build_account_rows(&grouped_accounts, client),
            Some(group.id),
            ui_state,
            !searching,
        );
    }

    let known_group_ids: Vec<u64> = groups.iter().map(|group| group.id).collect();

    let ungrouped_accounts: Vec<&TwoFAccount> = filtered_accounts
        .iter()
        .copied()
        .filter(|account| match account.group_id {
            None => true,

            Some(group_id) => !known_group_ids.contains(&group_id),
        })
        .collect();

    if !ungrouped_accounts.is_empty() {
        append_collapsible_group(
            list,
            &tr("Without group"),
            ungrouped_accounts.len() as u64,
            build_account_rows(&ungrouped_accounts, client),
            None,
            ui_state,
            !searching,
        );
    }

    true
}

fn append_collapsible_group(
    list: &gtk::ListBox,
    name: &str,
    count: u64,
    account_rows: Vec<gtk::ListBoxRow>,
    group_id: Option<u64>,
    ui_state: &Rc<RefCell<UiState>>,
    remember_state: bool,
) {
    let initially_collapsed = if remember_state {
        let state = ui_state.borrow();

        match group_id {
            Some(id) => state.is_group_collapsed(id),
            None => state.ungrouped_collapsed,
        }
    } else {
        false
    };

    let expanded = Rc::new(Cell::new(!initially_collapsed));

    let arrow = gtk::Image::from_icon_name(if initially_collapsed {
        "pan-end-symbolic"
    } else {
        "pan-down-symbolic"
    });

    arrow.set_pixel_size(16);

    let title = gtk::Label::new(Some(&format!("{} ({})", name, count)));

    title.set_xalign(0.0);
    title.add_css_class("heading");
    title.set_hexpand(true);

    let header_content = gtk::Box::new(gtk::Orientation::Horizontal, 8);

    header_content.set_margin_top(8);
    header_content.set_margin_bottom(8);
    header_content.set_margin_start(12);
    header_content.set_margin_end(12);

    header_content.append(&arrow);
    header_content.append(&title);

    let group_button = gtk::Button::new();
    group_button.set_child(Some(&header_content));
    group_button.set_has_frame(false);
    group_button.set_hexpand(true);

    let header_row = gtk::ListBoxRow::new();
    header_row.set_activatable(false);
    header_row.set_selectable(false);
    header_row.set_child(Some(&group_button));

    list.append(&header_row);

    for row in &account_rows {
        row.set_visible(!initially_collapsed);
        list.append(row);
    }

    {
        let expanded = Rc::clone(&expanded);
        let arrow = arrow.clone();
        let ui_state = Rc::clone(ui_state);

        group_button.connect_clicked(move |_| {
            let new_state = !expanded.get();
            expanded.set(new_state);

            for row in &account_rows {
                row.set_visible(new_state);
            }

            if new_state {
                arrow.set_icon_name(Some("pan-down-symbolic"));
            } else {
                arrow.set_icon_name(Some("pan-end-symbolic"));
            }

            if remember_state {
                {
                    let mut state = ui_state.borrow_mut();

                    match group_id {
                        Some(id) => {
                            state.set_group_collapsed(id, !new_state);
                        }

                        None => {
                            state.set_ungrouped_collapsed(!new_state);
                        }
                    }
                }

                if let Err(error) = save_ui_state(&ui_state.borrow()) {
                    eprintln!("Could not save UI state: {}", error);
                }
            }
        });
    }
}

fn build_account_rows(
    accounts: &[&TwoFAccount],
    client: &Arc<TwoFAuthClient>,
) -> Vec<gtk::ListBoxRow> {
    accounts
        .iter()
        .map(|account| build_account_row(account, client))
        .collect()
}

fn build_account_row(account: &TwoFAccount, client: &Arc<TwoFAuthClient>) -> gtk::ListBoxRow {
    let icon = gtk::Image::from_icon_name("dialog-password-symbolic");

    icon.set_pixel_size(32);
    icon.set_size_request(40, 40);
    icon.set_halign(gtk::Align::Center);
    icon.set_valign(gtk::Align::Center);

    load_account_icon(&icon, account.icon.as_deref(), client);

    let service = gtk::Label::new(Some(&account.service));

    service.set_xalign(0.0);
    service.add_css_class("heading");

    service.set_ellipsize(gtk::pango::EllipsizeMode::End);

    let account_name = gtk::Label::new(Some(&account.account));

    account_name.set_xalign(0.0);
    account_name.add_css_class("dim-label");

    account_name.set_ellipsize(gtk::pango::EllipsizeMode::End);

    let labels = gtk::Box::new(gtk::Orientation::Vertical, 2);

    labels.set_hexpand(true);
    labels.append(&service);
    labels.append(&account_name);

    let arrow = gtk::Image::from_icon_name("go-next-symbolic");

    let row_content = gtk::Box::new(gtk::Orientation::Horizontal, 12);

    row_content.set_margin_top(10);
    row_content.set_margin_bottom(10);
    row_content.set_margin_start(12);
    row_content.set_margin_end(12);

    row_content.append(&icon);
    row_content.append(&labels);
    row_content.append(&arrow);

    let row = gtk::ListBoxRow::new();

    row.set_widget_name(&account.id.to_string());

    row.set_activatable(true);
    row.set_child(Some(&row_content));

    row
}

/// Widgets and state of an open OTP dialog.
#[derive(Clone)]
struct OtpView {
    client: Arc<TwoFAuthClient>,
    account_id: u64,
    digits: u32,
    period: u32,
    code_label: gtk::Label,
    copy_button: gtk::Button,
    generate_button: gtk::Button,
    counter_label: gtk::Label,
    is_hotp: bool,
    accounts: Rc<RefCell<Vec<TwoFAccount>>>,
    raw_code: Rc<RefCell<String>>,
    sync_state: Rc<RefCell<Option<OtpSyncState>>>,
    request_in_progress: Rc<Cell<bool>>,
    retry_after: Rc<Cell<Option<Instant>>>,
}

impl OtpView {
    fn request_otp(&self) {
        if self.request_in_progress.replace(true) {
            return;
        }

        self.generate_button.set_sensitive(false);

        // A HOTP code is fetched on demand, which can take a while on slow
        // networks. Show that something is happening and do not let the
        // previous (already used) code be copied in the meantime.
        if self.is_hotp {
            self.code_label.set_text(&tr("Loading code..."));
            self.raw_code.borrow_mut().clear();
            self.copy_button.set_sensitive(false);
        }

        let view = self.clone();

        glib::spawn_future_local(async move {
            let client = Arc::clone(&view.client);
            let account_id = view.account_id;

            let result = run(async move { client.get_otp(account_id).await }).await;

            let generated = matches!(result, Some(Ok(_)));

            match result {
                Some(Ok(response)) => view.show_code(response),
                Some(Err(error)) => view.show_error(&api_error_message(&error)),
                None => view.show_error(""),
            }

            view.request_in_progress.set(false);
            view.generate_button.set_sensitive(true);

            if generated && view.is_hotp {
                view.refresh_counter();
            }
        });
    }

    /// Reads the current HOTP counter from the server without advancing it.
    ///
    /// The counter can change outside this client, e.g. when a code is
    /// generated in the 2FAuth web interface.
    fn refresh_counter(&self) {
        let view = self.clone();

        glib::spawn_future_local(async move {
            let client = Arc::clone(&view.client);
            let account_id = view.account_id;

            let result = run(async move { client.get_account(account_id).await }).await;

            if let Some(Ok(account)) = result {
                view.set_counter(account.counter);
            }
        });
    }

    fn set_counter(&self, counter: Option<u64>) {
        let Some(counter) = counter else {
            return;
        };

        self.counter_label
            .set_text(&format!("{}: {}", tr("Counter"), counter));

        if let Some(account) = self
            .accounts
            .borrow_mut()
            .iter_mut()
            .find(|account| account.id == self.account_id)
        {
            account.counter = Some(counter);
        }
    }

    fn show_code(&self, response: OtpResponse) {
        self.code_label
            .set_text(&format_otp(&response.password, self.digits));

        *self.raw_code.borrow_mut() = response.password;

        self.copy_button.set_sensitive(true);
        self.retry_after.set(None);

        let server_time = response.server_time.unwrap_or_else(SystemTime::now);

        let period_index = server_time
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs() / u64::from(self.period))
            .unwrap_or(0);

        *self.sync_state.borrow_mut() = Some(OtpSyncState {
            server_time,
            received_at: Instant::now(),
            period_index,
        });
    }

    fn show_error(&self, details: &str) {
        self.code_label
            .set_text(&with_details(&tr("Could not load code"), details));

        self.raw_code.borrow_mut().clear();
        self.copy_button.set_sensitive(false);
        self.retry_after.set(Some(Instant::now() + OTP_RETRY_DELAY));
    }
}

fn show_otp_dialog(
    parent: &adw::ApplicationWindow,
    account: TwoFAccount,
    client: Arc<TwoFAuthClient>,
    accounts: Rc<RefCell<Vec<TwoFAccount>>>,
) {
    let otp_type = account.otp_type.to_lowercase();

    let is_totp = is_time_based(&otp_type);

    let digits = account.digits.max(1);

    let period = account.period.unwrap_or(30).max(1);

    // An adaptive dialog: a regular dialog on the desktop and a bottom
    // sheet on narrow (mobile) screens. Escape closes it.
    let dialog = adw::Dialog::builder()
        .title(&account.service)
        .content_width(360)
        .build();

    let header = adw::HeaderBar::new();

    let account_icon = gtk::Image::from_icon_name("dialog-password-symbolic");

    account_icon.set_pixel_size(48);
    account_icon.set_size_request(56, 56);

    load_account_icon(&account_icon, account.icon.as_deref(), &client);

    let account_name = gtk::Label::new(Some(&account.account));

    account_name.add_css_class("dim-label");

    let details = gtk::Label::new(Some(&format!(
        "{} · {} · {} {}",
        account.otp_type.to_uppercase(),
        account.algorithm.to_uppercase(),
        digits,
        tr("digits")
    )));

    details.add_css_class("dim-label");

    // HOTP codes are only generated on request, because every generated
    // code advances the counter on the server.
    let initial_code_text = if is_totp {
        tr("Loading code...")
    } else {
        "–".to_string()
    };

    let code_label = gtk::Label::new(Some(&initial_code_text));

    code_label.add_css_class("title-1");
    code_label.set_selectable(true);
    code_label.set_wrap(true);
    code_label.set_justify(gtk::Justification::Center);

    let progress = gtk::ProgressBar::new();

    progress.set_fraction(0.0);
    progress.set_hexpand(true);
    progress.set_visible(is_totp);

    let countdown_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);

    countdown_box.set_halign(gtk::Align::Center);
    countdown_box.set_visible(is_totp);

    let countdown_prefix = gtk::Label::new(Some(&tr("Valid for")));
    countdown_prefix.add_css_class("dim-label");

    let countdown_value = gtk::Label::new(None);
    countdown_value.add_css_class("dim-label");
    countdown_value.set_width_chars(2);
    countdown_value.set_xalign(0.5);

    let countdown_suffix = gtk::Label::new(Some(&tr("seconds")));
    countdown_suffix.add_css_class("dim-label");

    countdown_box.append(&countdown_prefix);
    countdown_box.append(&countdown_value);
    countdown_box.append(&countdown_suffix);

    let counter_label = gtk::Label::new(None);

    counter_label.add_css_class("dim-label");
    counter_label.set_visible(!is_totp);

    if !is_totp {
        if let Some(counter) = account.counter {
            counter_label.set_text(&format!("{}: {}", tr("Counter"), counter));
        } else {
            counter_label.set_text("HOTP");
        }
    }

    let hotp_hint = gtk::Label::new(Some(&tr(
        "Generating a code advances the HOTP counter on the server.",
    )));

    hotp_hint.add_css_class("dim-label");
    hotp_hint.add_css_class("caption");
    hotp_hint.set_wrap(true);
    hotp_hint.set_justify(gtk::Justification::Center);
    hotp_hint.set_visible(!is_totp);

    let generate_button = gtk::Button::with_label(&tr("Generate code"));

    generate_button.add_css_class("suggested-action");
    generate_button.set_visible(!is_totp);

    let copy_button = gtk::Button::with_label(&tr("Copy"));

    copy_button.set_sensitive(false);

    if is_totp {
        copy_button.add_css_class("suggested-action");
    }

    let content = gtk::Box::new(gtk::Orientation::Vertical, 14);

    content.set_margin_top(24);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);

    content.append(&account_icon);
    content.append(&account_name);
    content.append(&details);
    content.append(&code_label);
    content.append(&progress);
    content.append(&countdown_box);
    content.append(&counter_label);
    content.append(&hotp_hint);
    content.append(&generate_button);
    content.append(&copy_button);

    // Scrollable, so nothing is cut off on small screens, in landscape
    // mode or with large fonts.
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_hscrollbar_policy(gtk::PolicyType::Never);
    scrolled.set_propagate_natural_height(true);
    scrolled.set_child(Some(&content));

    let toast_overlay = adw::ToastOverlay::new();
    toast_overlay.set_child(Some(&scrolled));

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header);
    toolbar_view.set_content(Some(&toast_overlay));

    dialog.set_child(Some(&toolbar_view));

    let view = OtpView {
        client,
        account_id: account.id,
        digits,
        period,
        code_label,
        copy_button: copy_button.clone(),
        generate_button: generate_button.clone(),
        counter_label,
        is_hotp: !is_totp,
        accounts,
        raw_code: Rc::new(RefCell::new(String::new())),
        sync_state: Rc::new(RefCell::new(None)),
        request_in_progress: Rc::new(Cell::new(false)),
        retry_after: Rc::new(Cell::new(None)),
    };

    {
        let raw_code = Rc::clone(&view.raw_code);

        copy_button.connect_clicked(move |_| {
            let code = raw_code.borrow();

            if !code.is_empty() && copy_secret(&code) {
                toast_overlay.add_toast(adw::Toast::new(&tr("Copied – clears in 30 s")));
            }
        });
    }

    {
        let view = view.clone();

        generate_button.connect_clicked(move |button| {
            view.request_otp();
            button.set_label(&tr("Generate new code"));
        });
    }

    add_otp_dialog_shortcuts(&dialog, &copy_button);

    if !is_totp {
        view.refresh_counter();
    }

    let closed = Rc::new(Cell::new(false));

    {
        let closed = Rc::clone(&closed);

        dialog.connect_closed(move |_| closed.set(true));
    }

    if is_totp {
        view.request_otp();

        let progress = progress.clone();
        let countdown_value = countdown_value.clone();

        glib::timeout_add_local(Duration::from_millis(250), move || {
            if closed.get() {
                return glib::ControlFlow::Break;
            }

            let mut should_refresh = false;

            if let Some(state) = view.sync_state.borrow().as_ref() {
                let elapsed = state.received_at.elapsed();

                let current_server_time = state
                    .server_time
                    .checked_add(elapsed)
                    .unwrap_or(state.server_time);

                if let Ok(since_epoch) = current_server_time.duration_since(UNIX_EPOCH) {
                    let server_seconds = since_epoch.as_secs_f64();

                    let period_f64 = f64::from(period);

                    let position = server_seconds % period_f64;

                    let remaining = period_f64 - position;

                    let fraction = (remaining / period_f64).clamp(0.0, 1.0);

                    progress.set_fraction(fraction);

                    let seconds_left = remaining.ceil() as u64;

                    countdown_value.set_text(&seconds_left.to_string());

                    let current_period_index = (server_seconds / period_f64).floor() as u64;

                    if current_period_index > state.period_index {
                        should_refresh = true;
                    }
                }
            }

            // The initial request failed: keep retrying until a code arrives.
            if view.sync_state.borrow().is_none() && view.retry_after.get().is_some() {
                should_refresh = true;
            }

            let retry_allowed = view
                .retry_after
                .get()
                .is_none_or(|retry_after| Instant::now() >= retry_after);

            if should_refresh && retry_allowed {
                view.request_otp();
            }

            glib::ControlFlow::Continue
        });
    }

    dialog.present(Some(parent));
}

/// Ctrl+C copies the current code. (Escape is handled by `adw::Dialog`.)
///
/// Ctrl+C is only handled here if no focused widget (e.g. a text selection
/// in the code label) handles it first.
fn add_otp_dialog_shortcuts(dialog: &adw::Dialog, copy_button: &gtk::Button) {
    let controller = gtk::ShortcutController::new();

    let copy_button = copy_button.clone();

    controller.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string(SHORTCUT_COPY),
        Some(gtk::CallbackAction::new(move |_, _| {
            if !copy_button.is_sensitive() {
                return glib::Propagation::Proceed;
            }

            copy_button.emit_clicked();
            glib::Propagation::Stop
        })),
    ));

    dialog.add_controller(controller);
}

/// Lists the keyboard shortcuts. Key names are localized by GTK.
fn show_shortcuts_dialog(parent: &adw::ApplicationWindow) {
    let main_group = adw::PreferencesGroup::builder()
        .title(tr("Main window"))
        .build();

    main_group.add(&shortcut_row(&tr("Search accounts"), &[SHORTCUT_SEARCH]));
    main_group.add(&shortcut_row(
        &tr("Refresh the account list"),
        &[SHORTCUT_REFRESH, SHORTCUT_REFRESH_ALT],
    ));
    main_group.add(&shortcut_row(
        &tr("Show keyboard shortcuts"),
        &[SHORTCUT_SHORTCUTS],
    ));

    let code_group = adw::PreferencesGroup::builder()
        .title(tr("Code dialog"))
        .build();

    code_group.add(&shortcut_row(&tr("Copy the code"), &[SHORTCUT_COPY]));
    code_group.add(&shortcut_row(&tr("Close the dialog"), &[SHORTCUT_CLOSE]));

    let page = adw::PreferencesPage::new();
    page.add(&main_group);
    page.add(&code_group);

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&adw::HeaderBar::new());
    toolbar_view.set_content(Some(&page));

    let dialog = adw::Dialog::builder()
        .title(tr("Keyboard shortcuts"))
        .content_width(420)
        .content_height(460)
        .child(&toolbar_view)
        .build();

    dialog.present(Some(parent));
}

fn shortcut_row(title: &str, accelerators: &[&str]) -> adw::ActionRow {
    let keys = accelerators
        .iter()
        .filter_map(|accelerator| gtk::accelerator_parse(*accelerator))
        .map(|(key, modifiers)| gtk::accelerator_get_label(key, modifiers).to_string())
        .collect::<Vec<_>>()
        .join(" / ");

    let label = gtk::Label::new(Some(&keys));
    label.add_css_class("dim-label");

    let row = adw::ActionRow::builder().title(title).build();
    row.add_suffix(&label);

    row
}

fn is_time_based(otp_type: &str) -> bool {
    matches!(otp_type, "totp" | "steamtotp")
}

fn format_otp(code: &str, digits: u32) -> String {
    if !code.chars().all(|character| character.is_ascii_digit()) {
        return code.to_string();
    }

    if code.len() != digits as usize {
        return code.to_string();
    }

    match code.len() {
        6 => {
            format!("{} {}", &code[..3], &code[3..])
        }

        8 => {
            format!("{} {}", &code[..4], &code[4..])
        }

        length if length > 4 => {
            let split = length / 2;

            format!("{} {}", &code[..split], &code[split..])
        }

        _ => code.to_string(),
    }
}

fn show_about_dialog(parent: &adw::ApplicationWindow) {
    let dialog = adw::AboutDialog::builder()
        .application_name("TwoFAuth Client")
        .application_icon("io.github.knuddel823.twofauth-client")
        .version(env!("CARGO_PKG_VERSION"))
        .developer_name("Knuddel823")
        .comments(tr("An unofficial native Linux desktop client for 2FAuth."))
        .copyright("© 2026 Knuddel823")
        .license_type(gtk::License::Gpl30)
        .website("https://github.com/Knuddel823/twofauth-client")
        .issue_url("https://github.com/Knuddel823/twofauth-client/issues")
        .build();

    dialog.set_developers(&["Knuddel823"]);

    dialog.add_link(
        &tr("Source code"),
        "https://github.com/Knuddel823/twofauth-client",
    );

    dialog.add_link(
        &tr("Support the project ☕"),
        "https://buymeacoffee.com/knuddel823",
    );

    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totp_and_steam_totp_are_time_based() {
        assert!(is_time_based("totp"));
        assert!(is_time_based("steamtotp"));
    }

    #[test]
    fn hotp_is_not_time_based() {
        assert!(!is_time_based("hotp"));
    }
}
