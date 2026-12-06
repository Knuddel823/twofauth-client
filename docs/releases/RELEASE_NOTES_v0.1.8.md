# TwoFAuth Client v0.1.8

## English

Version 0.1.8 improves OTP handling, clipboard safety and responsiveness, and adds Steam Guard support.

### What's new

- **Steam Guard support**
  - Steam (`steamtotp`) accounts now show a countdown and refresh their codes automatically

- **Safer HOTP handling**
  - HOTP codes are only generated when you click "Generate code", because every generated code advances the counter on the server
  - The current HOTP counter is read from the server when the dialog opens and after each generated code, so it stays in sync with the 2FAuth web interface

- **Clipboard safety**
  - Copied codes are removed from the clipboard after 30 seconds, unless something else was copied in the meantime
  - Copied codes are marked as secret so clipboard managers such as KDE Klipper do not keep them in their history
  - A short notification confirms that a code was copied

- **Connection settings**
  - Resetting the connection now asks for confirmation
  - After saving the settings, the main window reloads with the new connection

- **Performance and reliability**
  - The connection settings and access token are loaded only once per window instead of for every request
  - Account icons are cached in memory, so searching no longer reloads them
  - A failed automatic TOTP refresh is retried after 5 seconds instead of every 250 ms
  - A failed initial code request is now retried automatically
  - Background work no longer polls the user interface

- **Packaging and development**
  - Flatpak, Debian package and install script now install all application icon sizes
  - The keyring test no longer requires a running Secret Service during package builds (e.g. postmarketOS `abuild`)
  - New CI workflow for formatting, Clippy, tests and translations

### Packaging note

The immutable `v0.1.8` tag contains the application source for this release.

The Flatpak manifest and postmarketOS/Alpine packaging on the `main` branch were updated immediately after the release tag to reference the v0.1.8 source.

TwoFAuth Client is currently not available from Flathub or the official postmarketOS/Alpine repositories.

For detailed installation and build instructions, see:

[Installation Guide](https://github.com/Knuddel823/twofauth-client/blob/main/docs/INSTALL.md)

### About

TwoFAuth Client is an unofficial native Linux client for 2FAuth.

It connects to an existing self-hosted 2FAuth instance and stores the API token securely using the system keyring / Secret Service.

---

## Deutsch

Version 0.1.8 verbessert den Umgang mit OTP-Codes, die Sicherheit der Zwischenablage und die Reaktionsgeschwindigkeit und ergänzt die Unterstützung für Steam Guard.

### Neuerungen

- **Steam-Guard-Unterstützung**
  - Steam-Konten (`steamtotp`) zeigen jetzt einen Countdown und erneuern ihre Codes automatisch

- **Sichererer Umgang mit HOTP**
  - HOTP-Codes werden nur noch nach Klick auf „Code erzeugen“ abgerufen, da jeder erzeugte Code den Zähler auf dem Server erhöht
  - Der aktuelle HOTP-Zählerstand wird beim Öffnen des Dialogs und nach jedem erzeugten Code vom Server gelesen und bleibt so mit der 2FAuth-Weboberfläche synchron

- **Sicherheit der Zwischenablage**
  - Kopierte Codes werden nach 30 Sekunden aus der Zwischenablage entfernt, sofern zwischenzeitlich nichts anderes kopiert wurde
  - Kopierte Codes werden als geheim markiert, damit Zwischenablage-Manager wie KDE Klipper sie nicht im Verlauf speichern
  - Eine kurze Meldung bestätigt das Kopieren

- **Verbindungseinstellungen**
  - Das Zurücksetzen der Verbindung muss jetzt bestätigt werden
  - Nach dem Speichern der Einstellungen wird das Hauptfenster mit der neuen Verbindung neu geladen

- **Leistung und Zuverlässigkeit**
  - Verbindungseinstellungen und Zugriffstoken werden nur noch einmal pro Fenster statt bei jeder Anfrage geladen
  - Kontosymbole werden im Speicher zwischengespeichert, sodass die Suche sie nicht mehr neu lädt
  - Eine fehlgeschlagene automatische TOTP-Aktualisierung wird nach 5 Sekunden statt alle 250 ms wiederholt
  - Eine fehlgeschlagene erste Code-Abfrage wird jetzt automatisch wiederholt
  - Hintergrundaufgaben fragen die Benutzeroberfläche nicht mehr in kurzen Abständen ab

- **Paketierung und Entwicklung**
  - Flatpak, Debian-Paket und Installationsskript installieren jetzt alle Größen des Anwendungssymbols
  - Der Keyring-Test benötigt beim Paketbau (z. B. postmarketOS `abuild`) keinen laufenden Secret Service mehr
  - Neuer CI-Workflow für Formatierung, Clippy, Tests und Übersetzungen

### Hinweis zur Paketierung

Der unveränderliche Tag `v0.1.8` enthält den eigentlichen Quellstand dieser Version.

Das Flatpak-Manifest sowie die postmarketOS-/Alpine-Paketierung auf dem `main`-Branch wurden unmittelbar nach dem Release-Tag auf den v0.1.8-Quellstand aktualisiert.

TwoFAuth Client ist derzeit weder über Flathub noch über die offiziellen postmarketOS-/Alpine-Repositories verfügbar.

Ausführliche Installations- und Build-Hinweise befinden sich hier:

[Installationsanleitung](https://github.com/Knuddel823/twofauth-client/blob/main/docs/INSTALL.md)

### Über TwoFAuth Client

TwoFAuth Client ist ein inoffizieller nativer Linux-Client für 2FAuth.

Die Anwendung verbindet sich mit einer bestehenden selbst gehosteten 2FAuth-Instanz und speichert den API-Token sicher im System-Keyring beziehungsweise über Secret Service.
