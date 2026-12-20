use axum::{
    Json, Router,
    http::{
        HeaderMap, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, HOST, ORIGIN},
    },
    response::{Html, IntoResponse},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    process::Command,
    sync::{Mutex, Semaphore, oneshot},
};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

#[cfg(target_os = "linux")]
mod tray;

const ADDR: &str = "127.0.0.1:56603";
const STOPPED_MESSAGE: &str = "Test stopped by user";

#[derive(Deserialize)]
struct Run {
    url: String,
    method: String,
    headers: String,
    #[serde(default)]
    cookies: String,
    body: String,
    requests: u32,
    concurrency: u32,
    rate: u32,
}

// Blocks DNS rebinding: only accept requests addressed to this machine.
fn local(h: &HeaderMap) -> bool {
    matches!(
        h.get(HOST).and_then(|v| v.to_str().ok()),
        Some("localhost:56603" | "127.0.0.1:56603")
    )
}

fn same_origin_local(h: &HeaderMap) -> bool {
    let Some(host) = h.get(HOST).and_then(|value| value.to_str().ok()) else {
        return false;
    };
    let Some(origin) = h.get(ORIGIN).and_then(|value| value.to_str().ok()) else {
        return false;
    };
    local(h) && (origin == format!("http://{host}"))
}

async fn index(h: HeaderMap) -> impl IntoResponse {
    if !local(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let installed = match application_is_installed() {
        Ok(installed) => installed,
        Err(message) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, message).into_response();
        }
    };
    ([(CACHE_CONTROL, "no-cache")], Html(index_html(installed))).into_response()
}

fn index_html(application_installed: bool) -> String {
    let visibility = if application_installed { "hidden" } else { "" };
    include_str!("index.html").replace("data-add-to-applications-visibility", visibility)
}

fn application_is_installed() -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    {
        let entry = application_data_home()?.join("applications/oha-gui.desktop");
        entry
            .try_exists()
            .map_err(|error| format!("Could not check {}: {error}", entry.display()))
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(true)
    }
}

async fn favicon(h: HeaderMap) -> impl IntoResponse {
    if !local(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    (
        [(CONTENT_TYPE, "image/svg+xml")],
        include_str!("assets/oha-icon.svg"),
    )
        .into_response()
}

async fn svg_icon(h: HeaderMap, icon: &'static str) -> impl IntoResponse {
    if !local(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    (
        [(CONTENT_TYPE, "image/svg+xml"), (CACHE_CONTROL, "no-cache")],
        icon,
    )
        .into_response()
}

async fn manifest(h: HeaderMap) -> impl IntoResponse {
    if !local(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    (
        [
            (CONTENT_TYPE, "application/manifest+json; charset=utf-8"),
            (CACHE_CONTROL, "no-cache"),
        ],
        include_str!("assets/manifest.webmanifest"),
    )
        .into_response()
}

async fn service_worker(h: HeaderMap) -> impl IntoResponse {
    if !local(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    (
        [
            (CONTENT_TYPE, "text/javascript; charset=utf-8"),
            (CACHE_CONTROL, "no-cache"),
        ],
        include_str!("assets/service-worker.js"),
    )
        .into_response()
}

async fn icon_192(h: HeaderMap) -> impl IntoResponse {
    if !local(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    (
        [(CONTENT_TYPE, "image/png")],
        &include_bytes!("assets/oha-icon-192.png")[..],
    )
        .into_response()
}

async fn icon_512(h: HeaderMap) -> impl IntoResponse {
    if !local(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    (
        [(CONTENT_TYPE, "image/png")],
        &include_bytes!("assets/oha-icon-512.png")[..],
    )
        .into_response()
}

async fn health(h: HeaderMap) -> impl IntoResponse {
    if !local(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    (StatusCode::OK, "oha-gui").into_response()
}

async fn install_application(h: HeaderMap) -> impl IntoResponse {
    if !same_origin_local(&h) {
        return (StatusCode::FORBIDDEN, "Forbidden").into_response();
    }
    match tokio::task::spawn_blocking(install_application_files).await {
        Ok(Ok(message)) => (StatusCode::OK, message).into_response(),
        Ok(Err(message)) => (StatusCode::INTERNAL_SERVER_ERROR, message).into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not add Oha GUI to applications: {error}"),
        )
            .into_response(),
    }
}

fn install_application_files() -> Result<String, String> {
    #[cfg(not(target_os = "linux"))]
    {
        Err("Adding Oha GUI to applications is supported on Linux only.".into())
    }
    #[cfg(target_os = "linux")]
    {
        install_application_linux()
    }
}

#[cfg(target_os = "linux")]
fn application_data_home() -> Result<PathBuf, String> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "The HOME directory is not available.".to_string())?;
    Ok(env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".local/share")))
}

#[cfg(target_os = "linux")]
fn install_application_linux() -> Result<String, String> {
    let data_home = application_data_home()?;
    let app_home = data_home.join("oha-gui");
    let applications_dir = data_home.join("applications");
    fs::create_dir_all(&app_home)
        .map_err(|error| format!("Could not create {}: {error}", app_home.display()))?;
    fs::create_dir_all(&applications_dir)
        .map_err(|error| format!("Could not create {}: {error}", applications_dir.display()))?;

    let executable = env::current_exe()
        .map_err(|error| format!("Could not locate the running Oha GUI executable: {error}"))?;
    let installed_executable = app_home.join("oha-gui");
    if !installed_version_is_current(&installed_executable) {
        let temporary_executable = app_home.join(format!(".oha-gui-{}.tmp", std::process::id()));
        fs::copy(&executable, &temporary_executable).map_err(|error| {
            format!(
                "Could not copy Oha GUI into {}: {error}",
                app_home.display()
            )
        })?;
        set_mode(&temporary_executable, 0o755)?;
        fs::rename(&temporary_executable, &installed_executable).map_err(|error| {
            format!(
                "Could not replace {}: {error}",
                installed_executable.display()
            )
        })?;
    }

    let launcher = app_home.join("launch-desktop.sh");
    fs::write(&launcher, include_str!("../launch-desktop.sh"))
        .map_err(|error| format!("Could not write {}: {error}", launcher.display()))?;
    set_mode(&launcher, 0o755)?;
    let quit_launcher = app_home.join("quit-desktop.sh");
    fs::write(&quit_launcher, include_str!("../quit-desktop.sh"))
        .map_err(|error| format!("Could not write {}: {error}", quit_launcher.display()))?;
    set_mode(&quit_launcher, 0o755)?;
    let icon = app_home.join("oha-icon.svg");
    fs::write(&icon, include_str!("assets/oha-icon.svg"))
        .map_err(|error| format!("Could not write {}: {error}", icon.display()))?;

    let application_entry = applications_dir.join("oha-gui.desktop");
    let entry = desktop_entry_contents(&launcher, &quit_launcher, &icon);
    fs::write(&application_entry, entry)
        .map_err(|error| format!("Could not write {}: {error}", application_entry.display()))?;
    set_mode(&application_entry, 0o755)?;

    let _ = std::process::Command::new("update-desktop-database")
        .arg(&applications_dir)
        .status();
    Ok(format!(
        "Oha GUI was added to the applications menu at {}.",
        application_entry.display()
    ))
}

#[cfg(target_os = "linux")]
fn desktop_entry_contents(launcher: &Path, quit_launcher: &Path, icon: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Oha GUI\n\
         Comment=Run HTTP load tests with oha\n\
         Exec=/bin/bash {}\n\
         Icon={}\n\
         Terminal=false\n\
         Categories=Development;\n\
         StartupNotify=true\n\
         StartupWMClass=127.0.0.1\n\
         Actions=show;quit;\n\
         \n\
         [Desktop Action show]\n\
         Name=Show Oha GUI\n\
         Exec=/bin/bash {}\n\
         \n\
         [Desktop Action quit]\n\
         Name=Quit Oha GUI\n\
         Exec=/bin/bash {}\n",
        desktop_exec_arg(launcher),
        icon.display(),
        desktop_exec_arg(launcher),
        desktop_exec_arg(quit_launcher)
    )
}

#[cfg(target_os = "linux")]
fn desktop_exec_arg(path: &Path) -> String {
    let value = path.to_string_lossy();
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('`', "\\`")
        .replace('$', "\\$");
    format!("\"{escaped}\"")
}

fn version_string() -> String {
    format!("oha-gui {}", env!("CARGO_PKG_VERSION"))
}

fn version_output_matches(success: bool, stdout: &[u8]) -> bool {
    success && String::from_utf8_lossy(stdout).trim() == version_string()
}

#[cfg(target_os = "linux")]
fn installed_version_is_current(executable: &Path) -> bool {
    let Ok(mut child) = std::process::Command::new(executable)
        .arg("--version")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let Ok(output) = child.wait_with_output() else {
                    return false;
                };
                return version_output_matches(output.status.success(), &output.stdout);
            }
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Ok(None) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result<(), String> {
    let mut permissions = fs::metadata(path)
        .map_err(|error| format!("Could not read permissions for {}: {error}", path.display()))?
        .permissions();
    permissions.set_mode(mode);
    fs::set_permissions(path, permissions)
        .map_err(|error| format!("Could not set permissions for {}: {error}", path.display()))
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) -> Result<(), String> {
    Ok(())
}

fn cookie_value(cookies: &str) -> Result<Option<String>, String> {
    let pairs: Vec<_> = cookies
        .lines()
        .map(str::trim)
        .filter(|cookie| !cookie.is_empty())
        .collect();
    if pairs.iter().any(|cookie| {
        let Some((name, _)) = cookie.split_once('=') else {
            return true;
        };
        cookie.chars().any(char::is_control)
            || name.is_empty()
            || name
                .bytes()
                .any(|byte| !byte.is_ascii_alphanumeric() && !b"!#$%&'*+-.^_`|~".contains(&byte))
    }) {
        return Err("Cookies must be valid name=value pairs, one per line.".into());
    }
    Ok((!pairs.is_empty()).then(|| pairs.join("; ")))
}

async fn oha(r: Run, cancel: oneshot::Receiver<()>) -> Result<Value, String> {
    if !(r.url.starts_with("http://") || r.url.starts_with("https://")) {
        return Err("URL must start with http:// or https://".into());
    }
    let mut cmd = Command::new("oha");
    cmd.args(["--no-tui", "--output-format", "json", "-t", "10s"])
        .args(["-n", &r.requests.clamp(1, 10_000).to_string()])
        .args(["-c", &r.concurrency.clamp(1, 100).to_string()])
        .args(["-q", &r.rate.clamp(1, 500).to_string()])
        .args(["-m", &r.method]);
    let mut cookie_values = Vec::new();
    for line in r.headers.lines().filter(|l| !l.trim().is_empty()) {
        let line = line.trim();
        if let Some((name, value)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("cookie")
        {
            if !value.trim().is_empty() {
                cookie_values.push(value.trim().to_owned());
            }
            continue;
        }
        cmd.args(["-H", line]);
    }
    if let Some(value) = cookie_value(&r.cookies)? {
        cookie_values.push(value);
    }
    if !cookie_values.is_empty() {
        let header = format!("Cookie: {}", cookie_values.join("; "));
        cmd.args(["-H", &header]);
    }
    if !r.body.is_empty() {
        cmd.args(["-d", &r.body]);
    }
    cmd.arg("--").arg(&r.url).kill_on_drop(true);

    let out = tokio::select! {
        output = tokio::time::timeout(Duration::from_secs(300), cmd.output()) => {
            output
                .map_err(|_| "Test took over 5 minutes and was stopped".to_string())?
                .map_err(|error| format!("Could not start oha: {error}"))?
        }
        _ = cancel => return Err(STOPPED_MESSAGE.to_string()),
    };
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("Bad output from oha: {e}"))
}

async fn cancel_run(
    headers: HeaderMap,
    active_test: Arc<Mutex<Option<oneshot::Sender<()>>>>,
) -> impl IntoResponse {
    if !local(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(cancel) = active_test.lock().await.take() else {
        return (StatusCode::CONFLICT, "No test is running").into_response();
    };
    if cancel.send(()).is_ok() {
        (StatusCode::OK, "Stopping test").into_response()
    } else {
        (StatusCode::CONFLICT, "No test is running").into_response()
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    match env::args().nth(1).as_deref() {
        Some("--version") => {
            println!("{}", version_string());
            return Ok(());
        }
        Some("--open-window") if cfg!(target_os = "linux") => {
            #[cfg(target_os = "linux")]
            if let Err(error) = tray::open_app_blocking() {
                eprintln!("{error}");
                std::process::exit(1);
            }
            return Ok(());
        }
        _ => {}
    }

    // One test at a time, so runs don't skew each other.
    let gate = Arc::new(Semaphore::new(1));
    let active_test: Arc<Mutex<Option<oneshot::Sender<()>>>> = Arc::new(Mutex::new(None));
    let cancel_state = Arc::clone(&active_test);
    let run_state = Arc::clone(&active_test);
    let run_gate = Arc::clone(&gate);
    let app = Router::new()
        .route("/", get(index))
        .route("/favicon.svg", get(favicon))
        .route(
            "/icons/history.svg",
            get(|h: HeaderMap| svg_icon(h, include_str!("assets/icons/history.svg"))),
        )
        .route(
            "/icons/cookie.svg",
            get(|h: HeaderMap| svg_icon(h, include_str!("assets/icons/cookie.svg"))),
        )
        .route(
            "/icons/settings.svg",
            get(|h: HeaderMap| svg_icon(h, include_str!("assets/icons/settings.svg"))),
        )
        .route(
            "/icons/plus.svg",
            get(|h: HeaderMap| svg_icon(h, include_str!("assets/icons/plus.svg"))),
        )
        .route(
            "/icons/panel-left.svg",
            get(|h: HeaderMap| svg_icon(h, include_str!("assets/icons/panel-left.svg"))),
        )
        .route("/manifest.webmanifest", get(manifest))
        .route("/service-worker.js", get(service_worker))
        .route("/icons/oha-icon-192.png", get(icon_192))
        .route("/icons/oha-icon-512.png", get(icon_512))
        .route("/healthz", get(health))
        .route("/install-application", post(install_application))
        .route(
            "/cancel",
            post(move |headers: HeaderMap| {
                let active_test = Arc::clone(&cancel_state);
                async move { cancel_run(headers, active_test).await }
            }),
        )
        .route(
            "/run",
            post(move |headers: HeaderMap, Json(run): Json<Run>| {
                let active_test = Arc::clone(&run_state);
                let gate = Arc::clone(&run_gate);
                async move {
                    if !local(&headers) {
                        return (StatusCode::FORBIDDEN, "Forbidden".to_string()).into_response();
                    }
                    let Ok(_permit) = gate.try_acquire() else {
                        return (
                            StatusCode::CONFLICT,
                            "A test is already running".to_string(),
                        )
                            .into_response();
                    };
                    let (cancel_sender, cancel_receiver) = oneshot::channel();
                    *active_test.lock().await = Some(cancel_sender);
                    let result = oha(run, cancel_receiver).await;
                    active_test.lock().await.take();
                    match result {
                        Ok(value) => Json(value).into_response(),
                        Err(error) if error == STOPPED_MESSAGE => {
                            (StatusCode::CONFLICT, error).into_response()
                        }
                        Err(error) => (StatusCode::BAD_REQUEST, error).into_response(),
                    }
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind(ADDR).await?;
    #[cfg(target_os = "linux")]
    let _tray = match tray::spawn().await {
        Ok(handle) => Some(handle),
        Err(error) => {
            eprintln!("Oha GUI tray icon unavailable: {error}");
            None
        }
    };
    println!("Open http://{ADDR}");
    axum::serve(listener, app).await
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    use super::desktop_entry_contents;
    use super::{
        Run, cancel_run, cookie_value, icon_192, icon_512, index_html, manifest, same_origin_local,
        service_worker, svg_icon, version_output_matches,
    };
    use axum::http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, HOST, ORIGIN},
    };
    use axum::response::IntoResponse;
    #[cfg(target_os = "linux")]
    use std::path::Path;
    use std::sync::Arc;
    use tokio::sync::{Mutex, oneshot};

    #[tokio::test]
    async fn local_cancel_request_signals_the_active_test_once() {
        let (sender, receiver) = oneshot::channel();
        let active_test = Arc::new(Mutex::new(Some(sender)));
        let mut headers = HeaderMap::new();
        headers.insert(HOST, HeaderValue::from_static("127.0.0.1:56603"));

        let response = cancel_run(headers.clone(), Arc::clone(&active_test))
            .await
            .into_response();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(receiver.await.is_ok());

        let response = cancel_run(headers, active_test).await.into_response();
        assert_eq!(response.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn pwa_assets_are_served_with_expected_types_only_to_local_hosts() {
        let mut headers = HeaderMap::new();
        headers.insert(HOST, HeaderValue::from_static("127.0.0.1:56603"));

        let manifest = manifest(headers.clone()).await.into_response();
        assert_eq!(manifest.status(), StatusCode::OK);
        assert_eq!(
            manifest.headers().get(CONTENT_TYPE).unwrap(),
            "application/manifest+json; charset=utf-8"
        );
        let worker = service_worker(headers.clone()).await.into_response();
        assert_eq!(worker.status(), StatusCode::OK);
        assert_eq!(
            worker.headers().get(CONTENT_TYPE).unwrap(),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(worker.headers().get(CACHE_CONTROL).unwrap(), "no-cache");
        for svg in [
            include_str!("assets/icons/history.svg"),
            include_str!("assets/icons/cookie.svg"),
            include_str!("assets/icons/settings.svg"),
            include_str!("assets/icons/plus.svg"),
            include_str!("assets/icons/panel-left.svg"),
        ] {
            let response = svg_icon(headers.clone(), svg).await.into_response();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                response.headers().get(CONTENT_TYPE).unwrap(),
                "image/svg+xml"
            );
            assert_eq!(response.headers().get(CACHE_CONTROL).unwrap(), "no-cache");
        }
        for (response, size) in [
            (icon_192(headers.clone()).await.into_response(), 192),
            (icon_512(headers.clone()).await.into_response(), 512),
        ] {
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(response.headers().get(CONTENT_TYPE).unwrap(), "image/png");
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            assert_eq!(u32::from_be_bytes(bytes[16..20].try_into().unwrap()), size);
            assert_eq!(u32::from_be_bytes(bytes[20..24].try_into().unwrap()), size);
        }

        headers.insert(HOST, HeaderValue::from_static("example.test"));
        assert_eq!(
            service_worker(headers).await.into_response().status(),
            StatusCode::FORBIDDEN
        );
    }

    #[test]
    fn applications_install_requires_a_same_origin_local_request() {
        let mut headers = HeaderMap::new();
        headers.insert(HOST, HeaderValue::from_static("127.0.0.1:56603"));
        headers.insert(ORIGIN, HeaderValue::from_static("http://127.0.0.1:56603"));
        assert!(same_origin_local(&headers));

        headers.insert(ORIGIN, HeaderValue::from_static("http://example.test"));
        assert!(!same_origin_local(&headers));
        headers.remove(ORIGIN);
        assert!(!same_origin_local(&headers));
    }

    #[test]
    fn applications_button_visibility_matches_installation_state() {
        let visible = index_html(false);
        let visible_button = visible
            .split("id=\"addToApplications\"")
            .nth(1)
            .unwrap()
            .split("</button>")
            .next()
            .unwrap();
        assert!(!visible_button.contains("hidden"));
        assert!(!visible.contains("data-add-to-applications-visibility"));

        let hidden = index_html(true);
        let hidden_button = hidden
            .split("id=\"addToApplications\"")
            .nth(1)
            .unwrap()
            .split("</button>")
            .next()
            .unwrap();
        assert!(hidden_button.contains("hidden"));
        assert!(!hidden.contains("data-add-to-applications-visibility"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn desktop_entry_exec_runs_the_launcher_script_directly() {
        let entry = desktop_entry_contents(
            Path::new("/home/test/.local/share/oha-gui/launch-desktop.sh"),
            Path::new("/home/test/.local/share/oha-gui/quit-desktop.sh"),
            Path::new("/home/test/.local/share/oha-gui/oha-icon.svg"),
        );
        assert!(
            entry
                .contains("Exec=/bin/bash \"/home/test/.local/share/oha-gui/launch-desktop.sh\"\n")
        );
        assert!(entry.contains("Actions=show;quit;"));
        assert!(entry.contains("StartupWMClass=127.0.0.1"));
        assert!(entry.contains(
            "[Desktop Action quit]\nName=Quit Oha GUI\nExec=/bin/bash \"/home/test/.local/share/oha-gui/quit-desktop.sh\""
        ));
    }

    #[test]
    fn version_check_rejects_mismatches_and_missing_output() {
        let version = super::version_string();
        assert!(version_output_matches(true, version.as_bytes()));
        assert!(!version_output_matches(false, version.as_bytes()));
        assert!(!version_output_matches(true, b""));
        assert!(!version_output_matches(true, b"oha-gui 0.0.0"));
    }

    #[test]
    fn combines_cookie_pairs_into_a_header() {
        assert_eq!(
            cookie_value("session=abc\n theme=dark \n").unwrap(),
            Some("session=abc; theme=dark".into())
        );
    }

    #[test]
    fn rejects_cookie_entries_without_a_name_and_value() {
        assert!(cookie_value("session").is_err());
        assert!(cookie_value("=value").is_err());
        assert!(cookie_value("bad name=value").is_err());
    }

    #[test]
    fn older_test_requests_default_to_no_cookies() {
        let run: Run = serde_json::from_str(
            r#"{"url":"https://example.test","method":"GET","headers":"","body":"","requests":1,"concurrency":1,"rate":1}"#,
        )
        .unwrap();
        assert!(run.cookies.is_empty());
    }
}
