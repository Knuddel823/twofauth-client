use crate::api::client::TwoFAuthClient;
use crate::api::runtime::{run, run_blocking};
use crate::i18n::api_error_message;
use crate::storage::config::{AppConfig, save_config};
use crate::storage::keyring::{load_token, save_token};

/// Connection settings entered by the user.
pub struct ConnectionSettings {
    pub server_url: String,
    /// `None` keeps the token that is already stored in the keyring.
    pub new_token: Option<String>,
    pub language: String,
    pub allow_insecure_http: bool,
}

/// Tests the connection and, if it works, stores the configuration and token.
///
/// Must be awaited from the GTK main loop. Returns a localized error message
/// on failure.
pub async fn test_and_save_connection(settings: ConnectionSettings) -> Result<(), String> {
    let ConnectionSettings {
        server_url,
        new_token,
        language,
        allow_insecure_http,
    } = settings;

    let token = match new_token.clone() {
        Some(token) => token,
        None => run_blocking(load_token)
            .await
            .ok_or_else(String::new)?
            .map_err(|error| error.to_string())?,
    };

    let client = TwoFAuthClient::new(&server_url, token, allow_insecure_http)
        .map_err(|error| api_error_message(&error))?;

    run(async move { client.get_accounts().await })
        .await
        .ok_or_else(String::new)?
        .map_err(|error| api_error_message(&error))?;

    run_blocking(move || {
        save_config(&AppConfig::with_settings(
            server_url,
            language,
            allow_insecure_http,
        ))?;

        if let Some(token) = new_token {
            save_token(&token)?;
        }

        Ok::<_, anyhow::Error>(())
    })
    .await
    .ok_or_else(String::new)?
    .map_err(|error| error.to_string())
}

/// Joins a headline with optional details on a second line.
pub fn with_details(headline: &str, details: &str) -> String {
    if details.is_empty() {
        headline.to_string()
    } else {
        format!("{headline}\n{details}")
    }
}
