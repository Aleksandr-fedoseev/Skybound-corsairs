//! Иконка игры у окна и на панели задач (Windows, X11). На Wayland её даёт ярлык —
//! `tools/desktop_entry.sh`, на телефоне — сборка приложения.

use bevy::ecs::system::NonSendMarker;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy::winit::WINIT_WINDOWS;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, set_icon);
}

/// Окно появляется не сразу: пробуем каждый кадр, пока не получится. Только в главном потоке.
fn set_icon(
    mut done: Local<bool>,
    window: Query<Entity, With<PrimaryWindow>>,
    _main_thread: NonSendMarker,
) {
    if *done {
        return;
    }
    let Ok(entity) = window.single() else { return };
    WINIT_WINDOWS.with_borrow(|windows| {
        let Some(window) = windows.get_window(entity) else {
            return;
        };
        *done = true;
        window.set_window_icon(icon());
    });
}

fn icon() -> Option<winit::window::Icon> {
    let image = Image::from_buffer(
        include_bytes!("../icon/icon_256.png"),
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        default(),
    )
    .ok()?;
    let (w, h) = (image.width(), image.height());
    winit::window::Icon::from_rgba(image.data?, w, h).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn icon_decodes() {
        assert!(super::icon().is_some());
    }
}
