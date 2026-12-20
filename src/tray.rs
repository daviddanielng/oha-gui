use std::{
    collections::HashSet,
    process::{Child, Command, Stdio},
    sync::LazyLock,
    time::{Duration, Instant},
};

use ksni::{Icon, MenuItem, Tray, TrayMethods, menu::StandardItem};
use x11rb::{
    connection::Connection,
    errors::ReplyError,
    protocol::xproto::{Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, Window},
    rust_connection::RustConnection,
};

const URL: &str = "http://127.0.0.1:56603";
const BROWSERS: [&str; 6] = [
    "google-chrome-stable",
    "google-chrome",
    "chromium",
    "chromium-browser",
    "microsoft-edge",
    "brave-browser",
];
const APP_WM_CLASS: &[u8] = b"127.0.0.1";
const MAXIMIZE_TIMEOUT: Duration = Duration::from_secs(5);

static ICON: LazyLock<Icon> = LazyLock::new(|| {
    let decoder = png::Decoder::new(include_bytes!("assets/oha-icon-192.png").as_slice());
    let mut reader = decoder
        .read_info()
        .expect("embedded PNG icon should be valid");
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut data)
        .expect("embedded PNG icon should decode");
    assert_eq!(info.color_type, png::ColorType::Rgba, "icon must be RGBA");
    data.truncate(info.buffer_size());
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.rotate_right(1); // RGBA to ARGB
    }
    Icon {
        width: info.width as i32,
        height: info.height as i32,
        data,
    }
});

fn tray_icon() -> Icon {
    ICON.clone()
}

pub fn open_app() -> Result<(), String> {
    if spawn_app_window()? {
        let _ = std::thread::Builder::new()
            .name("maximize-oha-window".into())
            .spawn(maximize_app_windows);
    }
    Ok(())
}

pub fn open_app_blocking() -> Result<(), String> {
    if spawn_app_window()? {
        maximize_app_windows();
    }
    Ok(())
}

fn spawn_app_window() -> Result<bool, String> {
    for browser in BROWSERS {
        let mut command = Command::new(browser);
        command
            .arg("--start-maximized")
            .arg(format!("--app={URL}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Ok(child) = command.spawn() {
            reap(child);
            return Ok(true);
        }
    }
    let mut command = Command::new("xdg-open");
    command
        .arg(URL)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    match command.spawn() {
        Ok(child) => {
            reap(child);
            Ok(false)
        }
        Err(error) => Err(format!(
            "Could not open Oha GUI: install Chromium/Chrome for app mode or install xdg-open ({error})."
        )),
    }
}

fn reap(mut child: Child) {
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

fn wm_class_matches(value: &[u8]) -> bool {
    value.split(|&byte| byte == 0).next() == Some(APP_WM_CLASS)
}

fn maximize_app_windows() {
    let Ok((connection, screen_num)) = RustConnection::connect(None) else {
        return;
    };
    let root = connection.setup().roots[screen_num].root;
    let Ok(net_client_list) = intern_atom(&connection, b"_NET_CLIENT_LIST") else {
        return;
    };
    let Ok(net_wm_state) = intern_atom(&connection, b"_NET_WM_STATE") else {
        return;
    };
    let Ok(maximized_vert) = intern_atom(&connection, b"_NET_WM_STATE_MAXIMIZED_VERT") else {
        return;
    };
    let Ok(maximized_horz) = intern_atom(&connection, b"_NET_WM_STATE_MAXIMIZED_HORZ") else {
        return;
    };

    let deadline = Instant::now() + MAXIMIZE_TIMEOUT;
    let mut requested = HashSet::new();
    let mut settled_since = None;
    loop {
        let mut found = false;
        let mut all_maximized = true;
        if let Some(reply) = connection
            .get_property(false, root, net_client_list, AtomEnum::WINDOW, 0, u32::MAX)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
        {
            let windows: Vec<Window> = reply.value32().into_iter().flatten().collect();
            for window in windows {
                if !is_app_window(&connection, window) {
                    continue;
                }
                found = true;
                if !window_is_maximized(
                    &connection,
                    window,
                    net_wm_state,
                    maximized_vert,
                    maximized_horz,
                ) {
                    all_maximized = false;
                    if requested.insert(window) {
                        let _ = request_maximize(
                            &connection,
                            root,
                            window,
                            net_wm_state,
                            maximized_vert,
                            maximized_horz,
                        );
                    }
                }
            }
        }
        let now = Instant::now();
        if found && all_maximized {
            match settled_since {
                Some(since) if now.duration_since(since) >= Duration::from_millis(700) => break,
                Some(_) => {}
                None => settled_since = Some(now),
            }
        } else {
            settled_since = None;
        }
        if now >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn intern_atom(connection: &RustConnection, name: &[u8]) -> Result<Atom, ReplyError> {
    Ok(connection.intern_atom(false, name)?.reply()?.atom)
}

fn is_app_window(connection: &RustConnection, window: Window) -> bool {
    connection
        .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map(|reply| wm_class_matches(&reply.value))
        .unwrap_or(false)
}

fn window_is_maximized(
    connection: &RustConnection,
    window: Window,
    net_wm_state: Atom,
    maximized_vert: Atom,
    maximized_horz: Atom,
) -> bool {
    let Some(reply) = connection
        .get_property(false, window, net_wm_state, AtomEnum::ATOM, 0, 64)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
    else {
        return false;
    };
    let states: Vec<Atom> = reply.value32().into_iter().flatten().collect();
    states.contains(&maximized_vert) && states.contains(&maximized_horz)
}

fn request_maximize(
    connection: &RustConnection,
    root: Window,
    window: Window,
    net_wm_state: Atom,
    maximized_vert: Atom,
    maximized_horz: Atom,
) -> Result<(), x11rb::errors::ConnectionError> {
    let event = ClientMessageEvent::new(
        32,
        window,
        net_wm_state,
        [1, maximized_vert, maximized_horz, 1, 0],
    );
    connection.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    )?;
    connection.flush()
}

struct OhaTray;

impl Tray for OhaTray {
    fn id(&self) -> String {
        "oha-gui".into()
    }

    fn title(&self) -> String {
        "Oha GUI".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![tray_icon()]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            icon_pixmap: vec![tray_icon()],
            title: "Oha GUI".into(),
            description: format!("Running at {URL}"),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        open_app_from_tray();
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: "Open Oha GUI".into(),
                icon_name: "window-new".into(),
                activate: Box::new(|_| open_app_from_tray()),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit Oha GUI".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|_| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

fn open_app_from_tray() {
    if let Err(error) = open_app() {
        eprintln!("{error}");
    }
}

pub struct TrayHandle {
    _handle: ksni::Handle<OhaTray>,
}

pub async fn spawn() -> Result<TrayHandle, String> {
    let handle = OhaTray
        .assume_sni_available(true)
        .spawn()
        .await
        .map_err(|error| error.to_string())?;
    Ok(TrayHandle { _handle: handle })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_tray_icon_decodes_to_argb_pixels() {
        let icon = tray_icon();
        assert_eq!(icon.width, 192);
        assert_eq!(icon.height, 192);
        assert_eq!(icon.data.len(), 192 * 192 * 4);
    }

    #[test]
    fn recognizes_chrome_app_window_by_wm_class() {
        assert!(wm_class_matches(b"127.0.0.1\0Google-chrome\0"));
        assert!(!wm_class_matches(b"google-chrome\0Google-chrome\0"));
        assert!(!wm_class_matches(b"127.0.0.10\0Google-chrome\0"));
        assert!(!wm_class_matches(b""));
    }
}
