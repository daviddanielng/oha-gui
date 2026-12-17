# Oha GUI

A local web interface for running [oha](https://github.com/hatoo/oha) HTTP load tests and reviewing their results.

## Requirements

- Linux for the applications-menu launcher; the prebuilt release targets x86_64.
- [`oha`](https://github.com/hatoo/oha) installed and available on `PATH`.
- Rust and Cargo (edition 2024) only when building or running from source.
- `curl` and `xdg-open` for the desktop launcher. A supported desktop notification tool (`zenity`, `kdialog`, or `xmessage`) is optional and is used to report launch errors.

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

   The launcher opens the existing app if it is already running; otherwise it starts it and opens the browser. The app listens at <http://127.0.0.1:56603>.
4. To add or update the launcher in your applications menu, click **Add to applications** in the app.

## Build and install from source

Install Rust/Cargo and `oha`, then run the app from the repository:

```sh
cargo run
```

Then open <http://127.0.0.1:56603> in your browser.

To build a release binary and add the launcher to your applications menu instead:

```sh
./install-desktop.sh
```

The installer adds or overwrites the launcher in `$XDG_DATA_HOME/applications` (or `$HOME/.local/share/applications` when `XDG_DATA_HOME` is unset) and copies the app into the matching `oha-gui` data directory.

## Using the app

- **APIs:** Add or edit endpoints manually, or import an OpenAPI 3.x / Swagger 2.0 JSON or YAML file. Importing replaces all saved APIs. Imported endpoints are grouped by their first tag; untagged and manually added endpoints go under **Other**. Filter by group and sort by HTTP method.
- **Cookies:** Set shared `name=value` pairs in the header’s **Cookies** dialog. They are sent with every API test, so only use cookies appropriate for all saved endpoints. Previously saved API-specific cookie values are no longer used; add any needed values to the shared setting.
- **Test settings:** Choose a preset or set request count, concurrency, and maximum requests per second. Settings are saved automatically and shown above the API list.
- **Runs:** Tests execute one at a time in a queue. The active API shows an indeterminate progress indicator because oha reports progress only when a run completes. Results include run configuration, latency percentiles, and a comparison with the previous successful run when available. The browser asks for notification permission on the first test; when allowed, it sends a notification after each test completes.
- **History:** Each result, including failures, is saved in browser local storage and linked to its API. Open an API’s **History** or **All history** to review runs. **Clear all history** removes results without deleting APIs.

API definitions, shared cookies, test settings, and run history are stored in the browser’s local storage for this browser profile.

## Continuous integration

The CI workflow runs on pushes and pull requests. It checks formatting, runs Clippy with warnings treated as errors, and runs the Rust test suite.

## Releases

The GitHub Actions release workflow runs when a `v*` tag is pushed. The tag must match the package version in `Cargo.toml` (for example, `v0.1.0`). The workflow checks formatting, runs Clippy and tests, builds the Linux x86_64 release, and publishes the archive and SHA-256 checksum to GitHub Releases.
