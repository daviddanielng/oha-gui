# Oha GUI

A small local web interface for running [oha](https://github.com/hatoo/oha) HTTP load tests and viewing their results. Saved APIs and test settings are stored in the browser's local storage.

## Requirements

- Rust (edition 2024)
- [`oha`](https://github.com/hatoo/oha) installed and available on `PATH`
- Linux desktop installation additionally uses `xdg-open`, `curl`, and one of `zenity`, `kdialog`, or `xmessage` for startup errors

## Run

```sh
cargo run
```

Open <http://127.0.0.1:56603> in your browser. The server binds to localhost and only accepts requests addressed to that local origin.

## Linux applications menu

On Linux, click **Add to applications** in the running app to install or overwrite its launcher in the applications menu. The app copies its current executable into the user data directory. Alternatively, run `./install-desktop.sh` from the project directory to build the release binary and add the launcher. Launching checks the app's health endpoint on port `56603`: it opens the existing instance in a browser or starts the app first. Startup failures are shown in a desktop error dialog when a supported dialog utility is installed.

Use **Add API** to add or edit an API manually, or import an OpenAPI 3.x / Swagger 2.0 JSON or YAML file; importing replaces all saved APIs. **Cookies** in the header edits shared `name=value` pairs that are sent with every API test. Imported operations are grouped by their first OpenAPI tag; select a group in the sidebar to filter the API list. Untagged and manually added APIs appear under **Other**. **Settings** opens the test presets and request, concurrency, and rate controls.

Each run's result (including failures) is saved in browser local storage and linked to its API. Open an API's **History** button to browse its runs, or use **All history** to browse every API's runs. **Clear all history** removes saved run results without deleting APIs.

Runs are queued and executed one at a time. The active API shows an indeterminate progress bar; Oha returns results only when a run finishes, so percentage progress is not available. Results open after the queue drains, and each completed run is added to history immediately.
