use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::i18n::{server_url_error_message, tr};
use crate::storage::config::validate_server_url;
use crate::ui::connection::{ConnectionSettings, test_and_save_connection, with_details};
use crate::ui::dialogs::{show_insecure_http_warning, show_token_help};

pub fn build_setup_window(app: &adw::Application) -> adw::ApplicationWindow {
    let header = adw::HeaderBar::new();

    let title = gtk::Label::new(Some(&tr("TwoFAuth Client")));
    title.add_css_class("title");
    header.set_title_widget(Some(&title));

    let heading = gtk::Label::new(Some(&tr("Connect to 2FAuth")));
    heading.add_css_class("title-1");
    heading.set_halign(gtk::Align::Start);

    let description = gtk::Label::new(Some(&tr(
        "Enter the address of your 2FAuth server and a personal access token.",
    )));
    description.set_wrap(true);
    description.set_halign(gtk::Align::Start);
    description.add_css_class("dim-label");

    let server_label = gtk::Label::new(Some(&tr("Server")));
    server_label.set_halign(gtk::Align::Start);

    let server_entry = gtk::Entry::new();
    server_entry.set_placeholder_text(Some("https://2fauth.example.com"));
    server_entry.set_hexpand(true);

    let insecure_http_switch = gtk::Switch::new();
    insecure_http_switch.set_valign(gtk::Align::Center);

    let insecure_http_label = gtk::Label::new(Some(&tr("Allow insecure HTTP connections")));
    insecure_http_label.set_halign(gtk::Align::Start);
    insecure_http_label.set_hexpand(true);

    let insecure_http_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    insecure_http_row.append(&insecure_http_label);
    insecure_http_row.append(&insecure_http_switch);

    let insecure_http_hint = gtk::Label::new(Some(&tr(
        "Disabled by default. HTTPS is strongly recommended.",
    )));
    insecure_http_hint.set_halign(gtk::Align::Start);
    insecure_http_hint.set_wrap(true);
    insecure_http_hint.add_css_class("dim-label");

    let token_label = gtk::Label::new(Some(&tr("Personal access token")));
    token_label.set_halign(gtk::Align::Start);
    token_label.set_hexpand(true);

    let token_help_button = gtk::Button::from_icon_name("help-about-symbolic");
    token_help_button.set_tooltip_text(Some(&tr("What is a personal access token?")));
    token_help_button.set_has_frame(false);

    let token_header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    token_header.append(&token_label);
    token_header.append(&token_help_button);

    let token_entry = gtk::PasswordEntry::new();
    token_entry.set_show_peek_icon(true);
    token_entry.set_hexpand(true);

    let status = gtk::Label::new(None);
    status.set_wrap(true);
    status.set_halign(gtk::Align::Start);
    status.set_visible(false);

    let connect_button = gtk::Button::with_label(&tr("Connect"));
    connect_button.add_css_class("suggested-action");
    connect_button.add_css_class("pill");

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(24);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);

    content.append(&heading);
    content.append(&description);
    content.append(&server_label);
    content.append(&server_entry);
    content.append(&insecure_http_row);
    content.append(&insecure_http_hint);
    content.append(&token_header);
    content.append(&token_entry);
    content.append(&status);
    content.append(&connect_button);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&header);
    root.append(&content);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(tr("TwoFAuth Client"))
        .default_width(420)
        .default_height(500)
        .content(&root)
        .build();

    {
        let window = window.clone();

        token_help_button.connect_clicked(move |_| {
            show_token_help(&window);
        });
    }

    {
        let window = window.clone();
        let insecure_http_switch = insecure_http_switch.clone();

        let http_confirmation = Rc::new(Cell::new(false));

        insecure_http_switch.connect_active_notify(move |switch| {
            if !switch.is_active() {
                return;
            }

            if http_confirmation.replace(false) {
                return;
            }

            switch.set_active(false);

            show_insecure_http_warning(&window, switch, Rc::clone(&http_confirmation));
        });
    }

    {
        let app = app.clone();
        let window = window.clone();
        let server_entry = server_entry.clone();
        let token_entry = token_entry.clone();
        let insecure_http_switch = insecure_http_switch.clone();
        let status = status.clone();
        let connect_button_for_click = connect_button.clone();

        connect_button.connect_clicked(move |_| {
            let server_url = server_entry.text().trim().to_string();
            let token = token_entry.text().to_string();

            let allow_insecure_http = insecure_http_switch.is_active();

            if let Err(error) = validate_server_url(&server_url, allow_insecure_http) {
                status.set_text(&server_url_error_message(error));
                status.set_visible(true);
                return;
            }

            if token.is_empty() {
                status.set_text(&tr("Please enter a personal access token."));
                status.set_visible(true);
                return;
            }

            connect_button_for_click.set_sensitive(false);

            status.set_text(&tr("Testing connection..."));
            status.set_visible(true);

            let settings = ConnectionSettings {
                server_url,
                new_token: Some(token),
                language: "system".to_string(),
                allow_insecure_http,
            };

            let app = app.clone();
            let window = window.clone();
            let status = status.clone();
            let connect_button = connect_button_for_click.clone();

            glib::spawn_future_local(async move {
                match test_and_save_connection(settings).await {
                    Ok(()) => {
                        let main_window = crate::ui::main_window::build_main_window(&app);

                        main_window.present();
                        window.close();
                    }

                    Err(message) => {
                        status.set_text(&with_details(&tr("Connection failed"), &message));
                        connect_button.set_sensitive(true);
                    }
                }
            });
        });
    }

    window
}
