// insert into the event loop, a watcher for the theme & theme mode for changes

// update a Arc<Mutex<Theme>> in the state on change of the theme and mark all interfaces for a redraw.

use calloop::LoopHandle;
use cosmic::cosmic_theme::{Theme, ThemeMode, palette};

use crate::state::State;

pub(crate) fn _group_color(theme: &Theme) -> [f32; 3] {
    let neutral_8 = theme.palette.neutral_8;
    [neutral_8.red, neutral_8.green, neutral_8.blue]
}

pub(crate) fn active_window_hint(theme: &Theme) -> palette::Srgba {
    if let Some(hint) = theme.window_hint {
        palette::Srgba::from(hint)
    } else {
        theme.accent_color()
    }
}

/// Fork default: cap the active-window hint outline thickness in logical
/// pixels. cosmic-theme defaults the value to 3 px, which reads as a thick
/// band with the compositor's feathered focus ring; keep it a thin outline.
/// A theme value of 0 still disables the ring.
const ACTIVE_HINT_MAX_THICKNESS: u8 = 1;

pub(crate) fn active_hint_thickness(theme: &Theme) -> u8 {
    clamp_active_hint(theme.active_hint)
}

fn clamp_active_hint(active_hint: u32) -> u8 {
    active_hint.min(u32::from(ACTIVE_HINT_MAX_THICKNESS)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_hint_thickness_is_capped() {
        assert_eq!(clamp_active_hint(0), 0);
        assert_eq!(clamp_active_hint(1), 1);
        assert_eq!(clamp_active_hint(3), ACTIVE_HINT_MAX_THICKNESS);
        assert_eq!(clamp_active_hint(u32::MAX), ACTIVE_HINT_MAX_THICKNESS);
    }
}

pub fn watch_theme(handle: LoopHandle<'_, State>) -> Result<(), cosmic_config::Error> {
    let theme = cosmic::theme::system_preference();
    cosmic::icon_theme::set_default(theme.cosmic().icon_theme.clone());

    let (ping_tx, ping_rx) = calloop::ping::make_ping().unwrap();
    let config_mode_helper = ThemeMode::config()?;
    let config_dark_helper = Theme::dark_config()?;
    let config_light_helper = Theme::light_config()?;

    if let Err(e) = handle.insert_source(ping_rx, move |_, _, state| {
        let new_theme = cosmic::theme::system_preference();
        let theme = state.common.theme.clone();

        let icon_theme_changed = theme.cosmic().icon_theme != new_theme.cosmic().icon_theme;
        if theme.theme_type == new_theme.theme_type && theme.cosmic() != new_theme.cosmic() {
            state.common.theme = new_theme.clone();
            let theme = state.common.theme.clone();
            let mut workspace_guard = state.common.workspace_state.update();
            state.common.shell.write().set_theme(
                theme,
                &state.common.xdg_activation_state,
                &mut workspace_guard,
            );
        }

        if theme.theme_type != new_theme.theme_type {
            state.common.theme = new_theme;
            let theme = state.common.theme.clone();
            let mut workspace_guard = state.common.workspace_state.update();
            state.common.shell.write().set_theme(
                theme,
                &state.common.xdg_activation_state,
                &mut workspace_guard,
            );
        }

        if icon_theme_changed {
            cosmic::icon_theme::set_default(state.common.theme.cosmic().icon_theme.clone());
            state.common.update_xwayland_settings();
        }
    }) {
        tracing::error!("{e}");
    };

    let ping_tx_clone = ping_tx.clone();
    let theme_watcher_mode = config_mode_helper.watch(move |_, _keys| {
        ping_tx_clone.ping();
    })?;
    let ping_tx_clone = ping_tx.clone();
    let theme_watcher_light = config_light_helper.watch(move |_, _keys| {
        ping_tx_clone.ping();
    })?;
    let theme_watcher_dark = config_dark_helper.watch(move |_, _keys| {
        ping_tx.ping();
    })?;

    std::mem::forget(theme_watcher_dark);
    std::mem::forget(theme_watcher_light);
    std::mem::forget(theme_watcher_mode);

    Ok(())
}
