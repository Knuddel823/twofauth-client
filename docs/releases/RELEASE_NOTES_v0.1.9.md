# TwoFAuth Client v0.1.9

## English

Version 0.1.9 makes the account list easier to refresh and clearer about its state, adds keyboard shortcuts and improves the code dialog on mobile devices.

### What's new

- **Refreshing the account list**
  - The account list can be refreshed from the header bar, the menu, `F5` or `Ctrl+R`
  - Accounts that are already displayed stay visible while the list is refreshed
  - If a refresh fails, a short notification with a "Try again" button is shown instead of hiding the list

- **Clearer loading, error and empty states**
  - While the accounts are loading, a loading indicator is shown
  - If loading fails, an error page with the reason and a "Try again" button is shown
  - If the access token is invalid or the stored settings are broken, an "Open settings" button is offered instead, because retrying cannot fix this
  - If there are no accounts, a hint explains that accounts are managed in the 2FAuth web interface

- **Keyboard shortcuts**
  - `Ctrl+F` focuses the search
  - In the code dialog, `Ctrl+C` copies the code and `Esc` closes the dialog
  - `Ctrl+?` or the menu entry "Keyboard shortcuts" shows an overview of all shortcuts

- **Code dialog**
  - On narrow (mobile) screens the code dialog opens as a bottom sheet
  - The dialog content can be scrolled, so nothing is cut off on small screens, in landscape mode or with large fonts
  - While a new HOTP code is being generated, "Loading code..." is shown and the previous, already used code can no longer be copied

- **Development**
  - The token help and the insecure HTTP warning, which were duplicated in the setup and settings windows, are now shared
  - Translations for all new texts (German, English, Spanish, French, Portuguese)

### Packaging note

The immutable `v0.1.9` tag contains the application source for this release.

The Flatpak manifest and postmarketOS/Alpine packaging on the `main` branch are updated immediately after the release tag to reference the v0.1.9 source.

TwoFAuth Client is currently not available from Flathub or the official postmarketOS/Alpine repositories.

For detailed installation and build instructions, see:

[Installation Guide](https://github.com/Knuddel823/twofauth-client/blob/main/docs/INSTALL.md)

### About

TwoFAuth Client is an unofficial native Linux client for 2FAuth.

It connects to an existing self-hosted 2FAuth instance and stores the API token securely using the system keyring / Secret Service.

---

## Deutsch

Version 0.1.9 erleichtert das Aktualisieren der Kontoliste und zeigt ihren Zustand deutlicher an, ergänzt Tastenkürzel und verbessert den Code-Dialog auf Mobilgeräten.

### Neuerungen

- **Aktualisieren der Kontoliste**
  - Die Kontoliste lässt sich über die Kopfleiste, das Menü, `F5` oder `Ctrl+R` aktualisieren
  - Bereits angezeigte Konten bleiben während der Aktualisierung sichtbar
  - Schlägt eine Aktualisierung fehl, erscheint eine kurze Meldung mit „Erneut versuchen“, statt die Liste auszublenden

- **Deutlichere Lade-, Fehler- und Leerzustände**
  - Während die Konten geladen werden, wird eine Ladeanzeige eingeblendet
  - Schlägt das Laden fehl, erscheint eine Fehlerseite mit dem Grund und der Schaltfläche „Erneut versuchen“
  - Ist der Zugriffstoken ungültig oder sind die gespeicherten Einstellungen beschädigt, wird stattdessen „Einstellungen öffnen“ angeboten, da ein erneuter Versuch hier nicht hilft
  - Gibt es keine Konten, weist ein Hinweis darauf hin, dass Konten in der 2FAuth-Weboberfläche verwaltet werden

- **Tastenkürzel**
  - `Ctrl+F` springt in die Suche
  - Im Code-Dialog kopiert `Ctrl+C` den Code und `Esc` schließt den Dialog
  - `Ctrl+?` oder der Menüeintrag „Tastenkürzel“ zeigt eine Übersicht aller Tastenkürzel

- **Code-Dialog**
  - Auf schmalen (mobilen) Bildschirmen öffnet sich der Code-Dialog von unten
  - Der Inhalt des Dialogs lässt sich scrollen, sodass auf kleinen Bildschirmen, im Querformat oder mit großer Schrift nichts abgeschnitten wird
  - Während ein neuer HOTP-Code erzeugt wird, erscheint „Code wird geladen...“ und der vorherige, bereits verbrauchte Code kann nicht mehr kopiert werden

- **Entwicklung**
  - Die Token-Hilfe und die Warnung vor unsicherem HTTP, die im Einrichtungs- und im Einstellungsfenster doppelt vorhanden waren, werden jetzt gemeinsam genutzt
  - Übersetzungen für alle neuen Texte (Deutsch, Englisch, Spanisch, Französisch, Portugiesisch)

### Hinweis zur Paketierung

Der unveränderliche Tag `v0.1.9` enthält den eigentlichen Quellstand dieser Version.

Das Flatpak-Manifest sowie die postmarketOS-/Alpine-Paketierung auf dem `main`-Branch werden unmittelbar nach dem Release-Tag auf den v0.1.9-Quellstand aktualisiert.

TwoFAuth Client ist derzeit weder über Flathub noch über die offiziellen postmarketOS-/Alpine-Repositories verfügbar.

Ausführliche Installations- und Build-Hinweise befinden sich hier:

[Installationsanleitung](https://github.com/Knuddel823/twofauth-client/blob/main/docs/INSTALL.md)

### Über TwoFAuth Client

TwoFAuth Client ist ein inoffizieller nativer Linux-Client für 2FAuth.

Die Anwendung verbindet sich mit einer bestehenden selbst gehosteten 2FAuth-Instanz und speichert den API-Token sicher im System-Keyring beziehungsweise über Secret Service.
