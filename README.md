# Oha GUI

A small local web interface for running [oha](https://github.com/hatoo/oha) HTTP load tests and viewing their results. Saved APIs and test settings are stored in the browser's local storage.

## Requirements

- Rust (edition 2024)
- [`oha`](https://github.com/hatoo/oha) installed and available on `PATH`

## Run

```sh
cargo run
```

Open <http://127.0.0.1:5555> in your browser. The server binds to localhost and only accepts requests addressed to that local origin.

Use **Add API** to add or edit an API manually, or import an OpenAPI 3.x / Swagger 2.0 JSON or YAML file; importing replaces all saved APIs. Imported operations are grouped by their first OpenAPI tag; select a group in the sidebar to filter the API list. Untagged and manually added APIs appear under **Other**. **Settings** opens the test presets and request, concurrency, and rate controls.

Each run's result (including failures) is saved in browser local storage and linked to its API. Open an API's **History** button to browse its runs, or use **All history** to browse every API's runs. **Clear all history** removes saved run results without deleting APIs.
