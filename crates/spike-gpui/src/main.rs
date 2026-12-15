//! Спайк A (v2.3.1): проверка GPUI на настоящем окне macOS.
//!
//! Открывает окно с изменяемой поверхностью и держит его до закрытия
//! пользователем; счётчик обновлений поверхности виден при работе.

use gpui::{
    div, prelude::*, px, rgb, size, App, Bounds, Context, Window, WindowBounds, WindowOptions,
};

/// Поверхность спайка: цветной блок, обновляемый по таймеру приложения.
struct SpikeSurface {
    /// Число выполненных обновлений поверхности.
    updates: u32,
}

impl Render for SpikeSurface {
    /// Рисует поверхность по текущему счётчику обновлений.
    ///
    /// Вход: `window`; `cx`.
    /// Выход: элемент поверхности.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(320.0))
            .bg(rgb(if self.updates.is_multiple_of(2) {
                0x2060ff
            } else {
                0xff6020
            }))
            .text_color(rgb(0xffffff))
            .child(format!("обновлений: {}", self.updates))
    }
}

/// Открывает окно спайка и запускает цикл приложения GPUI.
///
/// Вход: нет.
/// Выход: нет; завершается при закрытии окна пользователем.
/// Зависимости: [`gpui_platform::application`].
/// Побочные эффекты: открывает окно macOS, запускает цикл событий.
fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(400.0), px(300.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|_| SpikeSurface { updates: 0 })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
