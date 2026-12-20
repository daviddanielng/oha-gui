# Oha GUI

A local web interface for running [oha](https://github.com/hatoo/oha) HTTP load tests and reviewing their results.

## Requirements

- Linux for the applications-menu launcher; the prebuilt release targets x86_64.
- [`oha`](https://github.com/hatoo/oha) installed and available on `PATH`.
- Rust and Cargo (edition 2024) only when building or running from source.
- `curl` for the desktop launcher. Chromium or Chrome opens the launcher in an app-style window; `xdg-open` is used as a fallback. A supported desktop notification tool (`zenity`, `kdialog`, or `xmessage`) is optional and is used to report launch errors.
- A StatusNotifierItem system tray host (such as KDE Plasma) for the tray icon; without one, the server runs normally without a tray icon.

## Install a release

1. Download `oha-gui-linux-x86_64.tar.gz` and its `.sha256` file from [GitHub Releases](https://github.com/daviddanielng/oha-gui/releases/latest).
2. Verify and extract the archive:

   ```sh
   sha256sum -c oha-gui-linux-x86_64.tar.gz.sha256
   tar -xzf oha-gui-linux-x86_64.tar.gz
   cd oha-gui-linux-x86_64
   ```

3. Start the app:

   ```sh
   ./launch-desktop.sh
   ```

   The launcher opens the existing app if it is already running; otherwise it starts it and opens an app-style browser window when Chromium or Chrome is available. The app window opens maximized to the full width and height of the screen when X11 is available. The app listens at <http://127.0.0.1:56603>. The launcher is associated with the app window's `WM_CLASS`, so KDE shows it in the panel as **Oha GUI** with its own icon instead of grouping it with Chrome. While the server is running it also shows a system tray icon: left click or **Open Oha GUI** opens the app window, and **Quit Oha GUI** stops the server.
4. To add or update the launcher in your applications menu, click **Add to applications** in the app. Its context menu provides **Show Oha GUI** and **Quit Oha GUI** actions; Quit stops listeners on port 56603. Installation checks the installed binary with `--version` and replaces it if the version differs or the option is unsupported.

## Install as a PWA

Oha GUI includes a web app manifest, install icons, and a service worker that caches the app shell. Install it through your browser's built-in install option when available. The Linux launcher uses Chromium/Chrome app mode for a standalone window and falls back to the default browser if neither is installed.

The app remains a local service: its server must be running to execute tests. The cached shell may open offline, but load tests and any uncached remote resources still require a connection.

## Build and install from source

Install Rust/Cargo and `oha`, then run the app from the repository:

```sh
cargo run
```

Then open <http://127.0.0.1:56603> in your browser.

Run `oha-gui --version` to print the current version and exit.

To build a release binary and add the launcher to your applications menu instead:

```sh
./install-desktop.sh
```

The installer adds or updates the launcher in `$XDG_DATA_HOME/applications` (or `$HOME/.local/share/applications` when `XDG_DATA_HOME` is unset). It compares the installed binary's `--version` with the newly built version, replacing the binary only when the versions differ or the installed binary does not support `--version`.

## Using the app

- **APIs:** Add or edit endpoints manually, or import an OpenAPI 3.x / Swagger 2.0 JSON or YAML file. Importing replaces all saved APIs. Imported endpoints are grouped by their first tag; untagged and manually added endpoints go under **Other**. The selected group and API are reflected in the URL so reloads restore both. Select an API to see its run history and edit or delete it.
- **Cookies:** Set shared `name=value` pairs in the header’s **Cookies** dialog. They are sent with every API test, so only use cookies appropriate for all saved endpoints. Previously saved API-specific cookie values are no longer used; add any needed values to the shared setting.
- **Test settings:** Choose a preset or set request count, concurrency, and maximum requests per second. Settings are saved automatically and shown as badges above the API groups.
- **Runs:** Tests execute one at a time in a queue. Use **Stop test** to cancel the active run; queued tests continue. The active API shows an indeterminate progress indicator because oha reports progress only when a run completes. Results include run configuration, latency percentiles, and a comparison with the previous successful run when available. The browser asks for notification permission on the first test; when allowed, it sends a notification after a test completes only while the app is not focused.
- **History:** Each result, including failures, is saved in browser local storage and linked to its API. Select an API to browse and open its runs, or use **History** to review every result. **Clear history** removes results without deleting APIs.

API definitions, shared cookies, test settings, and run history are stored in the browser’s local storage for this browser profile.

## Continuous integration

The CI workflow runs on pushes and pull requests. It checks formatting, runs Clippy with warnings treated as errors, and runs the Rust test suite.

## License

Oha GUI is licensed under the [MIT License](LICENSE).

## Releases

The GitHub Actions release workflow runs when a `v*` tag is pushed. The tag must match the package version in `Cargo.toml` (for example, `v0.1.0`). The workflow checks formatting, runs Clippy and tests, builds the Linux x86_64 release, and publishes the archive and SHA-256 checksum to GitHub Releases.
