//! Dialogs shared by the setup and settings windows.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;

use crate::i18n::tr;

/// Explains how to create a 2FAuth personal access token.
pub fn show_token_help(parent: &adw::ApplicationWindow) {
    let dialog = adw::Window::builder()
        .transient_for(parent)
        .modal(true)
        .title(tr("Personal access token"))
        .default_width(420)
        .default_height(340)
        .build();

    let header = adw::HeaderBar::new();

    let title = gtk::Label::new(Some(&tr("Personal access token")));
    title.add_css_class("title");
    header.set_title_widget(Some(&title));

    let heading = gtk::Label::new(Some(&tr("How do I get a token?")));
    heading.add_css_class("title-2");
    heading.set_halign(gtk::Align::Start);

    let explanation = gtk::Label::new(Some(&tr(
        "The TwoFAuth Client needs a personal access token to securely access your accounts through the 2FAuth API.",
    )));
    explanation.set_wrap(true);
    explanation.set_halign(gtk::Align::Start);
    explanation.set_xalign(0.0);

    let steps = gtk::Label::new(Some(&tr(
        "Open your 2FAuth web interface, go to the settings and create a new personal access token. Copy the generated token and paste it into this field.",
    )));
    steps.set_wrap(true);
    steps.set_halign(gtk::Align::Start);
    steps.set_xalign(0.0);

    let storage = gtk::Label::new(Some(&tr(
        "The token is stored securely in your system keyring and is not written to the TwoFAuth Client configuration file.",
    )));
    storage.set_wrap(true);
    storage.set_halign(gtk::Align::Start);
    storage.set_xalign(0.0);
    storage.add_css_class("dim-label");

    let content = gtk::Box::new(gtk::Orientation::Vertical, 16);
    content.set_margin_top(24);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);

    content.append(&heading);
    content.append(&explanation);
    content.append(&steps);
    content.append(&storage);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&header);
    root.append(&content);

    dialog.set_content(Some(&root));
    dialog.present();
}

/// Asks the user to confirm enabling plain HTTP connections.
///
/// On confirmation `confirmation` is set and the switch is turned on.
pub fn show_insecure_http_warning(
    parent: &adw::ApplicationWindow,
    insecure_http_switch: &gtk::Switch,
    confirmation: Rc<Cell<bool>>,
) {
    let dialog = adw::Window::builder()
        .transient_for(parent)
        .modal(true)
        .title(tr("Allow insecure HTTP connections?"))
        .default_width(440)
        .default_height(360)
        .build();

    let header = adw::HeaderBar::new();

    let title = gtk::Label::new(Some(&tr("Security warning")));
    title.add_css_class("title");
    header.set_title_widget(Some(&title));

    let heading = gtk::Label::new(Some(&tr("Allow insecure HTTP connections?")));
    heading.add_css_class("title-2");
    heading.set_halign(gtk::Align::Start);

    let warning = gtk::Label::new(Some(&tr(
        "HTTP does not encrypt the connection to your 2FAuth server. Your Personal Access Token, account information and OTP codes may be exposed to other devices or attackers on the network.",
    )));
    warning.set_wrap(true);
    warning.set_halign(gtk::Align::Start);
    warning.set_xalign(0.0);

    let recommendation = gtk::Label::new(Some(&tr(
        "HTTPS is strongly recommended. Only enable HTTP if you understand and accept these risks.",
    )));
    recommendation.set_wrap(true);
    recommendation.set_halign(gtk::Align::Start);
    recommendation.set_xalign(0.0);
    recommendation.add_css_class("dim-label");

    let cancel_button = gtk::Button::with_label(&tr("Cancel"));

    let allow_button = gtk::Button::with_label(&tr("Allow HTTP anyway"));
    allow_button.add_css_class("destructive-action");

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.append(&cancel_button);
    buttons.append(&allow_button);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 16);
    content.set_margin_top(24);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);

    content.append(&heading);
    content.append(&warning);
    content.append(&recommendation);
    content.append(&buttons);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&header);
    root.append(&content);

    dialog.set_content(Some(&root));

    {
        let dialog = dialog.clone();

        cancel_button.connect_clicked(move |_| {
            dialog.close();
        });
    }

    {
        let dialog = dialog.clone();
        let insecure_http_switch = insecure_http_switch.clone();

        allow_button.connect_clicked(move |_| {
            confirmation.set(true);
            insecure_http_switch.set_active(true);
            dialog.close();
        });
    }

    dialog.present();
}
