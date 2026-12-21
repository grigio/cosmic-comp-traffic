// SPDX-License-Identifier: GPL-3.0-only
//! Keep GTK3/GTK4/libadwaita window controls in sync with the compositor's
//! traffic lights.
//!
//! GTK apps draw their own window buttons, so the traffic lights the compositor
//! paints for server-side decorations never reach them. The override lives in
//! the user's GTK config, which COSMIC's settings daemon regenerates whenever a
//! theme is applied. Instead of requiring the old
//! `scripts/install-gtk4-traffic-lights.sh` to be re-run after every theme
//! change, the compositor installs the same files itself and watches `gtk.css`
//! so the override comes back when the daemon replaces it.
//!
//! Only `gtk.css` is managed here. The generated `cosmic/dark.css` and
//! `cosmic/light.css` stay owned by the settings daemon and are pulled in with
//! `@import`, so palette updates are picked up without touching them.

use std::{
    fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
    process::Command,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use anyhow::Result;
use cosmic_config::CosmicConfigEntry;
use notify::{RecursiveMode, Watcher};
use tracing::{debug, warn};

/// Requests from the compositor and filesystem events for the watcher thread.
enum Event {
    /// Re-apply the override (toolkit config changed).
    Sync,
    /// A change reported by the `gtk.css` watcher.
    Watcher(notify::Result<notify::Event>),
}

impl Event {
    fn is_relevant(&self) -> bool {
        match self {
            Self::Sync => true,
            Self::Watcher(Ok(event)) => event
                .paths
                .iter()
                .any(|path| path.file_name().is_some_and(|name| name == "gtk.css")),
            Self::Watcher(Err(err)) => {
                debug!(?err, "GTK config watch error");
                false
            }
        }
    }
}

/// Set once the watcher thread is running. `sync()` only enqueues work, so
/// callers on the compositor event loop never do filesystem I/O.
static SYNC_TX: OnceLock<mpsc::Sender<Event>> = OnceLock::new();

/// Unique suffix for temporary files written next to their destination.
static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Marks a `gtk.css` this module is allowed to replace. COSMIC's settings
/// daemon rewrites its own symlink after every theme change, so a file without
/// this marker (or without being a link into `cosmic/`) belongs to the user.
const MARKER: &str = "/* GTK window controls: managed by cosmic-comp-traffic */";

/// CSS matching the compositor's server-side traffic lights.
///
/// The numbers are taken from
/// `patches/common/0001-macos-traffic-light-decorations.patch`:
///   close #FF5F57, minimize #28C840, maximize #FEBC2E, inactive #636366
///   12px circles inside 20x20 hit boxes, zero spacing -> 20px centres.
///
/// libadwaita loads its stylesheet from a gresource, so a traditional GTK
/// theme cannot override it; this has to be user CSS.
const TRAFFIC_LIGHTS_CSS: &str = r#"/* GTK4 / libadwaita window controls matching the compositor's SSD lights.
 *
 * Installed by cosmic-comp-traffic. The numbers below are taken from
 * patches/common/0001-macos-traffic-light-decorations.patch:
 *   close #FF5F57, minimize #28C840, maximize #FEBC2E, inactive #636366
 *   12px circles inside 20x20 hit boxes, zero spacing -> 20px centres.
 *
 * libadwaita loads its stylesheet from a gresource, so a traditional GTK
 * theme cannot override it. This file is pulled in from the user CSS at
 * ~/.config/gtk-4.0/gtk.css.
 */

/* LIGHT_SPACING = 0 with 20px hit boxes gives the same 20px centres as
 * 12px circles with an 8px gap. This is the "icon buttons spacing" fix. */
windowcontrols {
  border-spacing: 0;
}

windowcontrols > button.close:not(.raised),
windowcontrols > button.minimize:not(.raised),
windowcontrols > button.maximize:not(.raised),
windowcontrols > button.restore:not(.raised) {
  min-width: 20px;
  min-height: 20px;
  padding: 0;
  border: none;
  background: none;
  box-shadow: none;
}

/* The circle is drawn on the image node; the symbolic glyph stays hidden
 * until hover, exactly like the compositor's canvas program. */
windowcontrols > button.close:not(.raised) > image,
windowcontrols > button.minimize:not(.raised) > image,
windowcontrols > button.maximize:not(.raised) > image,
windowcontrols > button.restore:not(.raised) > image {
  min-width: 12px;
  min-height: 12px;
  padding: 0;
  border: none;
  border-radius: 999px;
  background-image: none;
  -gtk-icon-source: none;
  -gtk-icon-shadow: none;
  -gtk-icon-size: 12px;
  color: transparent;
  transition: background-color 120ms ease-out, color 120ms ease-out;
}

/* Focused colours. */
windowcontrols > button.close:not(.raised) > image {
  background-color: #ff5f57;
}

windowcontrols > button.minimize:not(.raised) > image {
  background-color: #28c840;
}

windowcontrols > button.maximize:not(.raised) > image,
windowcontrols > button.restore:not(.raised) > image {
  background-color: #febc2e;
}

/* Unfocused windows dim to grey, like the compositor's LIGHT_INACTIVE. */
window:backdrop windowcontrols > button.close:not(.raised) > image,
window:backdrop windowcontrols > button.minimize:not(.raised) > image,
window:backdrop windowcontrols > button.maximize:not(.raised) > image,
window:backdrop windowcontrols > button.restore:not(.raised) > image {
  background-color: #636366;
}

/* Hover: lighten the circle 1.12x and reveal a black glyph at 55% alpha. */
windowcontrols > button.close:hover:not(.raised) > image {
  background-color: #ff6a61;
  color: rgba(0, 0, 0, 0.55);
  -gtk-icon-source: -gtk-icontheme("cosmic-traffic-close-symbolic");
}

windowcontrols > button.minimize:hover:not(.raised) > image {
  background-color: #2ce048;
  color: rgba(0, 0, 0, 0.55);
  -gtk-icon-source: -gtk-icontheme("cosmic-traffic-minimize-symbolic");
}

windowcontrols > button.maximize:hover:not(.raised) > image,
windowcontrols > button.restore:hover:not(.raised) > image {
  background-color: #ffd233;
  color: rgba(0, 0, 0, 0.55);
  -gtk-icon-source: -gtk-icontheme("cosmic-traffic-maximize-symbolic");
}

/* Unfocused hover: 1.25x lighter grey, glyph at 35% alpha. */
window:backdrop windowcontrols > button.close:hover:not(.raised) > image,
window:backdrop windowcontrols > button.minimize:hover:not(.raised) > image,
window:backdrop windowcontrols > button.maximize:hover:not(.raised) > image,
window:backdrop windowcontrols > button.restore:hover:not(.raised) > image {
  background-color: #7c7c80;
  color: rgba(0, 0, 0, 0.35);
}

/* Pressed state: slightly darker than hover, still showing the glyph. */
windowcontrols > button.close:active:not(.raised) > image {
  background-color: #e65650;
  color: rgba(0, 0, 0, 0.55);
  -gtk-icon-source: -gtk-icontheme("cosmic-traffic-close-symbolic");
}

windowcontrols > button.minimize:active:not(.raised) > image {
  background-color: #23b038;
  color: rgba(0, 0, 0, 0.55);
  -gtk-icon-source: -gtk-icontheme("cosmic-traffic-minimize-symbolic");
}

windowcontrols > button.maximize:active:not(.raised) > image,
windowcontrols > button.restore:active:not(.raised) > image {
  background-color: #dfa529;
  color: rgba(0, 0, 0, 0.55);
  -gtk-icon-source: -gtk-icontheme("cosmic-traffic-maximize-symbolic");
}

/* -------------------------------------------------------------------------
 * GTK3 header bars use button.titlebutton instead of GtkWindowControls.
 * COSMIC points ~/.config/gtk-3.0/gtk.css at the same generated file as GTK4,
 * so these rules ride along with the import above and stay in sync.
 * Only the close/minimize/maximize controls inside a title bar are touched.
 * window.background raises specificity over the theme's 24px rules;
 * GTK's CSS parser does not support !important.
 * ---------------------------------------------------------------------- */

/* 12px circle + 4px side margins = 20px centres, like the compositor. */
window.background headerbar button.titlebutton.close,
window.background headerbar button.titlebutton.minimize,
window.background headerbar button.titlebutton.maximize,
window.background .titlebar button.titlebutton.close,
window.background .titlebar button.titlebutton.minimize,
window.background .titlebar button.titlebutton.maximize {
  min-width: 12px;
  min-height: 12px;
  margin: 0 4px;
  padding: 0;
  border: none;
  border-radius: 999px;
  box-shadow: none;
  color: transparent;
  transition: background-color 120ms ease-out, color 120ms ease-out;
}

window headerbar button.titlebutton.close image,
window headerbar button.titlebutton.minimize image,
window headerbar button.titlebutton.maximize image,
window .titlebar button.titlebutton.close image,
window .titlebar button.titlebutton.minimize image,
window .titlebar button.titlebutton.maximize image {
  /* A stock icon has a 16px minimum; let the button shrink to the 12px dot. */
  min-width: 0;
  min-height: 0;
  margin: -2px;
  color: transparent;
  -gtk-icon-source: none;
  -gtk-icon-shadow: none;
}

window headerbar button.titlebutton.close,
window .titlebar button.titlebutton.close { background-color: #ff5f57; }
window headerbar button.titlebutton.minimize,
window .titlebar button.titlebutton.minimize { background-color: #28c840; }
window headerbar button.titlebutton.maximize,
window .titlebar button.titlebutton.maximize { background-color: #febc2e; }

window:backdrop headerbar button.titlebutton.close,
window:backdrop .titlebar button.titlebutton.close,
window:backdrop headerbar button.titlebutton.minimize,
window:backdrop .titlebar button.titlebutton.minimize,
window:backdrop headerbar button.titlebutton.maximize,
window:backdrop .titlebar button.titlebutton.maximize {
  background-color: #636366;
}

window headerbar button.titlebutton.close:hover,
window .titlebar button.titlebutton.close:hover { background-color: #ff6a61; }
window headerbar button.titlebutton.minimize:hover,
window .titlebar button.titlebutton.minimize:hover { background-color: #2ce048; }
window headerbar button.titlebutton.maximize:hover,
window .titlebar button.titlebutton.maximize:hover { background-color: #ffd233; }

window headerbar button.titlebutton.close:hover image,
window .titlebar button.titlebutton.close:hover image {
  color: rgba(0, 0, 0, 0.55);
  -gtk-icon-source: -gtk-icontheme("cosmic-traffic-close-symbolic");
}

window headerbar button.titlebutton.minimize:hover image,
window .titlebar button.titlebutton.minimize:hover image {
  color: rgba(0, 0, 0, 0.55);
  -gtk-icon-source: -gtk-icontheme("cosmic-traffic-minimize-symbolic");
}

window headerbar button.titlebutton.maximize:hover image,
window .titlebar button.titlebutton.maximize:hover image {
  color: rgba(0, 0, 0, 0.55);
  -gtk-icon-source: -gtk-icontheme("cosmic-traffic-maximize-symbolic");
}

window:backdrop headerbar button.titlebutton.close:hover,
window:backdrop .titlebar button.titlebutton.close:hover,
window:backdrop headerbar button.titlebutton.minimize:hover,
window:backdrop .titlebar button.titlebutton.minimize:hover,
window:backdrop headerbar button.titlebutton.maximize:hover,
window:backdrop .titlebar button.titlebutton.maximize:hover {
  background-color: #7c7c80;
}

window:backdrop headerbar button.titlebutton.close:hover image,
window:backdrop .titlebar button.titlebutton.close:hover image,
window:backdrop headerbar button.titlebutton.minimize:hover image,
window:backdrop .titlebar button.titlebutton.minimize:hover image,
window:backdrop headerbar button.titlebutton.maximize:hover image,
window:backdrop .titlebar button.titlebutton.maximize:hover image {
  color: rgba(0, 0, 0, 0.35);
}

window headerbar button.titlebutton.close:active,
window .titlebar button.titlebutton.close:active { background-color: #e65650; }
window headerbar button.titlebutton.minimize:active,
window .titlebar button.titlebutton.minimize:active { background-color: #23b038; }
window headerbar button.titlebutton.maximize:active,
window .titlebar button.titlebutton.maximize:active { background-color: #dfa529; }
"#;

/// Hover glyphs, installed as symbolic icons in the user's hicolor theme.
const ICONS: [(&str, &str); 3] = [
    (
        "cosmic-traffic-close-symbolic.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 12 12">
  <path d="M3.476 4.324 7.676 8.524 8.524 7.676 4.324 3.476Z
           M8.524 4.324 4.324 8.524 3.476 7.676 7.676 3.476Z"
        fill="currentColor"/>
</svg>
"#,
    ),
    (
        "cosmic-traffic-maximize-symbolic.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 12 12">
  <path d="M7.38 2.7 9.3 2.7 9.3 4.62Z M4.62 9.3 2.7 9.3 2.7 7.38Z"
        fill="currentColor"/>
</svg>
"#,
    ),
    (
        "cosmic-traffic-minimize-symbolic.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 12 12">
  <rect x="3.3" y="5.4" width="5.4" height="1.2" rx="0.6" fill="currentColor"/>
</svg>
"#,
    ),
];

struct Paths {
    gtk4: PathBuf,
    gtk3: PathBuf,
    cosmic: PathBuf,
    icons: PathBuf,
    icons_root: PathBuf,
}

impl Paths {
    fn new() -> Option<Self> {
        let xdg = xdg::BaseDirectories::new();
        let config = xdg.get_config_home()?;
        let data = xdg.get_data_home()?;
        let gtk4 = config.join("gtk-4.0");
        let gtk3 = config.join("gtk-3.0");
        let cosmic = gtk4.join("cosmic");
        let icons_root = data.join("icons/hicolor");
        let icons = icons_root.join("scalable/actions");
        Some(Self {
            gtk4,
            gtk3,
            cosmic,
            icons,
            icons_root,
        })
    }
}

#[derive(Clone, Copy)]
enum Mode {
    Dark,
    Light,
}

impl Mode {
    fn css_name(self) -> &'static str {
        match self {
            Self::Dark => "dark.css",
            Self::Light => "light.css",
        }
    }
}

/// Install the override and keep watching `gtk.css` for the settings daemon
/// replacing it on the next theme change.
///
/// The filesystem work and the initial install run on the watcher thread so
/// compositor startup and the event loop never block on disk I/O or on
/// `gtk4-update-icon-cache`.
pub fn install_and_watch() {
    if let Err(err) = watch() {
        warn!(
            ?err,
            "Failed to watch GTK config for the traffic-light override"
        );
        // Without the worker, still install the override on this thread.
        sync_now();
    }
}

/// Queue a re-apply of the override on the watcher thread. Cheap enough to
/// call on every toolkit config change; files are only rewritten when their
/// content actually differs.
pub fn sync() {
    let Some(tx) = SYNC_TX.get() else {
        sync_now();
        return;
    };
    // The channel is unbounded, so this only fails when the worker is gone.
    if tx.send(Event::Sync).is_err() {
        sync_now();
    }
}

fn sync_now() {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|err| err.into_inner());
    match sync_inner() {
        Ok(true) => debug!("Installed GTK traffic-light override"),
        Ok(false) => {}
        Err(err) => warn!(?err, "Failed to install GTK traffic-light override"),
    }
}

fn sync_inner() -> Result<bool> {
    let Some(paths) = Paths::new() else {
        return Ok(false);
    };
    // The toolkit config says whether COSMIC applies its palette to other
    // toolkits at all. When it is off, only restyle the window controls and
    // leave the colours to GTK's own theme.
    sync_at(&paths, apply_theme_global())
}

fn sync_at(paths: &Paths, apply_theme: bool) -> Result<bool> {
    fs::create_dir_all(paths.cosmic.join("traffic-lights"))?;
    fs::create_dir_all(&paths.icons)?;
    fs::create_dir_all(&paths.gtk3)?;

    let mut changed = write_if_changed(
        &paths.cosmic.join("traffic-lights/traffic-lights.css"),
        TRAFFIC_LIGHTS_CSS.as_bytes(),
    )?;

    let mut icons_changed = false;
    for (name, contents) in ICONS {
        icons_changed |= write_if_changed(&paths.icons.join(name), contents.as_bytes())?;
    }
    if icons_changed {
        update_icon_cache(&paths.icons_root);
    }

    // COSMIC links gtk-3.0/gtk.css at the GTK4 generated file too. GTK3
    // resolves @import relative to gtk-3.0/, so give it a cosmic/ symlink as
    // well; both toolkits then read the same override and stay in sync.
    install_gtk3_cosmic_link(paths);

    let css = gtk_css(current_mode(&paths.gtk4.join("gtk.css")), apply_theme);

    changed |= install_gtk_css(&paths.gtk4.join("gtk.css"), &css, &paths.cosmic)?;
    changed |= install_gtk_css(&paths.gtk3.join("gtk.css"), &css, &paths.cosmic)?;

    Ok(changed)
}

fn gtk_css(mode: Mode, apply_theme: bool) -> String {
    let mut css = String::from(MARKER);
    css.push('\n');
    if apply_theme {
        css.push_str("@import \"cosmic/");
        css.push_str(mode.css_name());
        css.push_str("\";\n");
    }
    css.push_str("@import \"cosmic/traffic-lights/traffic-lights.css\";\n");
    css
}

fn apply_theme_global() -> bool {
    cosmic::config::CosmicTk::config()
        .ok()
        .and_then(|config| cosmic::config::CosmicTk::get_entry(&config).ok())
        .map(|toolkit| toolkit.apply_theme_global)
        .unwrap_or(false)
}

/// Mirror the mode of the link the settings daemon left behind, then of our own
/// previous import; fall back to the current system preference.
fn current_mode(gtk_css: &Path) -> Mode {
    if let Ok(target) = fs::read_link(gtk_css)
        && let Some(name) = target.file_name().and_then(|name| name.to_str())
    {
        match name {
            "dark.css" => return Mode::Dark,
            "light.css" => return Mode::Light,
            _ => {}
        }
    }

    if let Ok(current) = fs::read_to_string(gtk_css)
        && current.starts_with(MARKER)
    {
        if current.contains("@import \"cosmic/dark.css\";") {
            return Mode::Dark;
        }
        if current.contains("@import \"cosmic/light.css\";") {
            return Mode::Light;
        }
    }

    if cosmic::theme::system_preference().cosmic().is_dark {
        Mode::Dark
    } else {
        Mode::Light
    }
}

fn install_gtk_css(path: &Path, contents: &str, cosmic: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            if is_cosmic_css(path, cosmic) {
                // rename() replaces the symlink atomically, so there is no
                // window where gtk.css is missing.
                write_atomic(path, contents.as_bytes())?;
                Ok(true)
            } else {
                warn!(
                    path = %path.display(),
                    "gtk.css is a foreign symlink; leaving it untouched"
                );
                Ok(false)
            }
        }
        Ok(meta) if meta.is_file() => {
            let current = fs::read_to_string(path).unwrap_or_default();
            if current.starts_with(MARKER) {
                write_if_changed(path, contents.as_bytes())
            } else {
                warn!(
                    path = %path.display(),
                    "gtk.css is not managed by cosmic-comp; leaving it untouched"
                );
                Ok(false)
            }
        }
        Ok(_) => Ok(false),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            write_atomic(path, contents.as_bytes())?;
            Ok(true)
        }
        Err(err) => Err(err),
    }
}

/// COSMIC's settings daemon symlinks `gtk.css` to `cosmic/dark.css` or
/// `cosmic/light.css`. Anything else is a user file we must not clobber.
/// Resolve `.`/`..` and symlinked parents so equivalent spellings match.
fn is_cosmic_css(path: &Path, cosmic: &Path) -> bool {
    let Some(resolved) = resolve_link_target(path) else {
        return false;
    };
    let cosmic = canonical_or_normalized(cosmic);
    resolved == cosmic.join("dark.css") || resolved == cosmic.join("light.css")
}

/// Resolve a symlink to its target path, canonicalizing the target's parent
/// directory when it exists. Works for dangling links because the target file
/// itself does not have to exist.
fn resolve_link_target(path: &Path) -> Option<PathBuf> {
    let target = fs::read_link(path).ok()?;
    let joined = if target.is_absolute() {
        target
    } else {
        path.parent()?.join(target)
    };
    let file = joined.file_name()?.to_os_string();
    let parent = joined.parent()?;
    let parent = canonical_or_normalized(parent);
    Some(parent.join(file))
}

fn canonical_or_normalized(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| normalize_lexically(path))
}

fn normalize_lexically(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match normalized.components().next_back() {
                Some(Component::Normal(_)) => {
                    normalized.pop();
                }
                Some(Component::RootDir) => {}
                _ => normalized.push(".."),
            },
            _ => normalized.push(component.as_os_str()),
        }
    }
    normalized
}

/// Point `~/.config/gtk-3.0/cosmic` at the GTK4 `cosmic/` directory with a
/// relative link, upgrading our own older absolute link if present and leaving
/// foreign files or links untouched.
fn install_gtk3_cosmic_link(paths: &Paths) {
    if let Err(err) = link_gtk3_cosmic(paths) {
        warn!(
            ?err,
            path = %paths.gtk3.join("cosmic").display(),
            "Failed to link GTK3 cosmic config"
        );
    }
}

fn link_gtk3_cosmic(paths: &Paths) -> io::Result<()> {
    let gtk3_cosmic = paths.gtk3.join("cosmic");
    let Some(gtk4_name) = paths.gtk4.file_name() else {
        return Ok(());
    };
    // gtk-3.0 and gtk-4.0 are sibling config directories, so this stays valid
    // when the config directory is moved or shared.
    let desired = Path::new("..").join(gtk4_name).join("cosmic");

    match fs::symlink_metadata(&gtk3_cosmic) {
        Ok(meta) if meta.file_type().is_symlink() => {
            let current = fs::read_link(&gtk3_cosmic)?;
            if current == desired {
                return Ok(());
            }
            let points_to_cosmic = resolve_link_target(&gtk3_cosmic)
                .is_some_and(|target| target == canonical_or_normalized(&paths.cosmic));
            if points_to_cosmic {
                // Upgrade an older absolute link (or equivalent spelling) to
                // the portable relative form.
                replace_symlink(&gtk3_cosmic, &desired)?;
            } else {
                warn!(
                    path = %gtk3_cosmic.display(),
                    target = %current.display(),
                    "GTK3 cosmic symlink points elsewhere; leaving it untouched"
                );
            }
        }
        Ok(_) => {
            warn!(
                path = %gtk3_cosmic.display(),
                "GTK3 cosmic path exists and is not a symlink; leaving it untouched"
            );
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            replace_symlink(&gtk3_cosmic, &desired)?;
        }
        Err(err) => return Err(err),
    }
    Ok(())
}

fn replace_symlink(link: &Path, target: &Path) -> io::Result<()> {
    let tmp = temp_sibling(link);
    std::os::unix::fs::symlink(target, &tmp)?;
    fs::rename(&tmp, link).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

fn write_if_changed(path: &Path, contents: &[u8]) -> io::Result<bool> {
    if fs::read(path).is_ok_and(|current| current == contents) {
        return Ok(false);
    }
    write_atomic(path, contents)?;
    Ok(true)
}

fn temp_sibling(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("config");
    let file_name = format!(
        ".{name}.tmp.{}.{}",
        std::process::id(),
        TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(file_name),
        _ => PathBuf::from(file_name),
    }
}

fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let tmp = temp_sibling(path);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    let mut file = options.open(&tmp)?;
    if let Err(err) = file.write_all(contents) {
        drop(file);
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    drop(file);
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

fn update_icon_cache(hicolor: &Path) {
    // -t ignores the missing theme index; the system hicolor theme owns that.
    let _ = Command::new("gtk4-update-icon-cache")
        .args(["-q", "-f", "-t"])
        .arg(hicolor)
        .status();
}

fn watch() -> Result<()> {
    let Some(paths) = Paths::new() else {
        return Ok(());
    };

    let (tx, rx) = mpsc::channel();
    let mut watcher = notify::recommended_watcher({
        let tx = tx.clone();
        move |event| {
            let _ = tx.send(Event::Watcher(event));
        }
    })?;
    watcher.watch(&paths.gtk4, RecursiveMode::NonRecursive)?;
    watcher.watch(&paths.gtk3, RecursiveMode::NonRecursive)?;

    thread::Builder::new()
        .name("gtk-traffic-lights".into())
        .spawn(move || {
            // Keep the watcher alive for as long as the thread runs.
            let _watcher = watcher;
            // Perform the initial install off the compositor thread.
            sync_now();
            loop {
                match rx.recv() {
                    Ok(event) => {
                        if !event.is_relevant() {
                            continue;
                        }
                        // Coalesce the burst of events a theme change produces
                        // (remove, symlink, our own write) before re-applying.
                        while rx.recv_timeout(Duration::from_millis(200)).is_ok() {}
                        sync_now();
                    }
                    Err(err) => {
                        debug!(?err, "GTK config watcher stopped");
                        break;
                    }
                }
            }
        })?;

    let _ = SYNC_TX.set(tx);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn temp_paths() -> (PathBuf, Paths) {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "cosmic-comp-gtk-traffic-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        let gtk4 = root.join("config/gtk-4.0");
        let gtk3 = root.join("config/gtk-3.0");
        let cosmic = gtk4.join("cosmic");
        let icons_root = root.join("data/icons/hicolor");
        let icons = icons_root.join("scalable/actions");
        (
            root.clone(),
            Paths {
                gtk4,
                gtk3,
                cosmic,
                icons,
                icons_root,
            },
        )
    }

    #[test]
    fn installs_override_and_restores_cosmic_symlink() {
        let (root, paths) = temp_paths();
        fs::create_dir_all(&paths.cosmic).unwrap();
        // Simulate the settings daemon linking gtk.css at the light theme.
        std::os::unix::fs::symlink(paths.cosmic.join("light.css"), paths.gtk4.join("gtk.css"))
            .unwrap();

        assert!(sync_at(&paths, true).unwrap());
        let css = fs::read_to_string(paths.gtk4.join("gtk.css")).unwrap();
        assert!(css.starts_with(MARKER));
        assert!(css.contains("@import \"cosmic/light.css\";"));
        assert!(css.contains("@import \"cosmic/traffic-lights/traffic-lights.css\";"));

        // A second pass with unchanged inputs must not rewrite anything.
        assert!(!sync_at(&paths, true).unwrap());

        assert_eq!(fs::read_to_string(paths.gtk3.join("gtk.css")).unwrap(), css);
        assert_eq!(
            fs::read_link(paths.gtk3.join("cosmic")).unwrap(),
            gtk3_cosmic_link(&paths)
        );
        assert!(
            paths
                .icons
                .join("cosmic-traffic-close-symbolic.svg")
                .is_file()
        );
        assert!(
            paths
                .cosmic
                .join("traffic-lights/traffic-lights.css")
                .is_file()
        );
        let _ = fs::remove_dir_all(root);
    }

    fn gtk3_cosmic_link(paths: &Paths) -> PathBuf {
        Path::new("..")
            .join(paths.gtk4.file_name().unwrap())
            .join("cosmic")
    }

    #[test]
    fn recognizes_cosmic_css_with_dot_segments() {
        let (root, paths) = temp_paths();
        fs::create_dir_all(&paths.cosmic).unwrap();
        std::os::unix::fs::symlink("./cosmic/dark.css", paths.gtk4.join("gtk.css")).unwrap();

        sync_at(&paths, true).unwrap();
        let gtk_css_path = paths.gtk4.join("gtk.css");
        assert!(
            !fs::symlink_metadata(&gtk_css_path)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        let css = fs::read_to_string(gtk_css_path).unwrap();
        assert!(css.contains("@import \"cosmic/dark.css\";"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn upgrades_absolute_gtk3_cosmic_symlink_to_relative() {
        let (root, paths) = temp_paths();
        fs::create_dir_all(&paths.gtk3).unwrap();
        std::os::unix::fs::symlink(&paths.cosmic, paths.gtk3.join("cosmic")).unwrap();

        sync_at(&paths, true).unwrap();
        assert_eq!(
            fs::read_link(paths.gtk3.join("cosmic")).unwrap(),
            gtk3_cosmic_link(&paths)
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn leaves_foreign_gtk3_cosmic_symlink_untouched() {
        let (root, paths) = temp_paths();
        fs::create_dir_all(&paths.gtk3).unwrap();
        std::os::unix::fs::symlink("elsewhere", paths.gtk3.join("cosmic")).unwrap();

        sync_at(&paths, true).unwrap();
        assert_eq!(
            fs::read_link(paths.gtk3.join("cosmic")).unwrap(),
            Path::new("elsewhere")
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn css_palette_and_sizes_match_compositor_constants() {
        use crate::shell::element::window::{
            LIGHT_CLOSE, LIGHT_HIT_PADDING, LIGHT_INACTIVE, LIGHT_MAXIMIZE, LIGHT_MINIMIZE,
            LIGHT_SIZE,
        };

        fn color_hex(color: cosmic::iced::Color) -> String {
            let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
            format!(
                "#{:02x}{:02x}{:02x}",
                channel(color.r),
                channel(color.g),
                channel(color.b)
            )
        }

        let css = TRAFFIC_LIGHTS_CSS.to_ascii_lowercase();
        for color in [LIGHT_CLOSE, LIGHT_MINIMIZE, LIGHT_MAXIMIZE, LIGHT_INACTIVE] {
            let hex = color_hex(color);
            assert!(
                css.contains(&format!("background-color: {hex};")),
                "CSS is missing the compositor color {hex}"
            );
        }
        let size = LIGHT_SIZE as u32;
        let hit_box = size + 2 * u32::from(LIGHT_HIT_PADDING);
        assert!(css.contains(&format!("min-width: {size}px;")));
        assert!(css.contains(&format!("min-width: {hit_box}px;")));
    }

    #[test]
    fn skips_palette_import_when_theme_export_is_off() {
        let (root, paths) = temp_paths();
        sync_at(&paths, false).unwrap();
        let css = fs::read_to_string(paths.gtk4.join("gtk.css")).unwrap();
        assert!(!css.contains("dark.css"));
        assert!(!css.contains("light.css"));
        assert!(css.contains("@import \"cosmic/traffic-lights/traffic-lights.css\";"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn leaves_user_gtk_css_untouched() {
        let (root, paths) = temp_paths();
        fs::create_dir_all(&paths.gtk4).unwrap();
        let user_css = "window { color: red; }\n";
        fs::write(paths.gtk4.join("gtk.css"), user_css).unwrap();
        sync_at(&paths, true).unwrap();
        assert_eq!(
            fs::read_to_string(paths.gtk4.join("gtk.css")).unwrap(),
            user_css
        );
        let _ = fs::remove_dir_all(root);
    }
}
