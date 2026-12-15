//! Спайк A (v2.3.1): проверка GPUI на настоящем окне macOS и тестовой платформе.
//!
//! Поверхность считает обновления, клики мыши и нажатия клавиш; тесты
//! внизу файла проверяют жизненный цикл окна и события без дисплея.

use gpui::{
    div, prelude::*, px, rgb, size, App, Bounds, Context, FocusHandle, MouseButton, Window,
    WindowBounds, WindowOptions,
};

/// Поверхность спайка с наблюдаемым состоянием для проверок.
struct SpikeSurface {
    /// Число выполненных обновлений поверхности.
    updates: u32,
    /// Число принятых кликов мыши.
    clicks: u32,
    /// Нажатые клавиши в порядке получения.
    keys: Vec<String>,
    /// Первый фокусируемый элемент.
    focus_a: FocusHandle,
    /// Второй фокусируемый элемент.
    focus_b: FocusHandle,
}

impl SpikeSurface {
    /// Создаёт поверхность с начатыми фокусами.
    ///
    /// Вход: `cx` — контекст создания сущности.
    /// Выход: готовая поверхность.
    /// Зависимости: нет. Побочные эффекты: создаёт два FocusHandle.
    fn new(cx: &mut Context<Self>) -> Self {
        SpikeSurface {
            updates: 0,
            clicks: 0,
            keys: Vec::new(),
            focus_a: cx.focus_handle(),
            focus_b: cx.focus_handle(),
        }
    }
}

impl Render for SpikeSurface {
    /// Рисует поверхность по текущему состоянию.
    ///
    /// Вход: `window`; `cx`.
    /// Выход: элемент поверхности.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().clone();
        let entity_keys = cx.entity().clone();
        div()
            .id("spike-root")
            .track_focus(&self.focus_a)
            .tab_index(0)
            .on_mouse_down(MouseButton::Left, move |_event, _window, cx| {
                entity.update(cx, |this, cx| {
                    this.clicks += 1;
                    cx.notify();
                });
            })
            .on_key_down(move |event, _window, cx| {
                let key = event.keystroke.key.clone();
                entity_keys.update(cx, |this, cx| {
                    this.keys.push(key);
                    cx.notify();
                });
            })
            .flex()
            .flex_row()
            .size(px(320.0))
            .child(
                div()
                    .id("spike-a")
                    .track_focus(&self.focus_a)
                    .size(px(100.0))
                    .bg(rgb(0x2060ff)),
            )
            .child(
                div()
                    .id("spike-b")
                    .track_focus(&self.focus_b)
                    .size(px(100.0))
                    .bg(rgb(0xff6020)),
            )
            .child(format!(
                "обновлений: {} кликов: {} клавиш: {}",
                self.updates,
                self.clicks,
                self.keys.len()
            ))
    }
}

/// Открывает окно спайка и запускает цикл приложения GPUI.
///
/// Вход: нет.
/// Выход: нет; завершается при закрытии окна пользователем.
/// Зависимости: [`gpui_platform::application`].
/// Побочные эффекты: открывает окно macOS, запускает цикл событий.
fn main() {
    let self_test = std::env::args().any(|a| a == "--self-test");
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(400.0), px(300.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                let entity = cx.new(SpikeSurface::new);
                if self_test {
                    window.resize(size(px(500.0), px(400.0)));
                    let handle = window.window_handle();
                    let entity = entity.clone();
                    cx.spawn(move |cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(300))
                            .await;
                        entity.update(&mut cx, |view, cx| {
                            view.updates += 1;
                            cx.notify();
                        });
                        let report = handle.update(&mut cx, |_view, window, _cx| {
                            (window.viewport_size(), window.scale_factor())
                        });
                        match report {
                            Ok((viewport, scale)) => {
                                println!("self-test viewport={viewport:?} scale={scale}");
                            }
                            Err(e) => {
                                eprintln!("self-test viewport error: {e}");
                            }
                        }
                        let _ = handle.update(&mut cx, |_view, _window, cx| cx.quit());
                        }
                    })
                    .detach();
                }
                entity
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, MouseButton, Modifiers, VisualTestContext};
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Проверяет жизненный цикл окна, события и 30 циклов (3.1.5-3.1.13).
    #[gpui::test]
    fn spike_window_lifecycle_and_events(cx: &mut gpui::TestAppContext) {
        let slot: Rc<RefCell<Option<gpui::Entity<SpikeSurface>>>> =
            Rc::new(RefCell::new(None));
        let slot_in = slot.clone();
        let window = cx.add_window(move |_window, cx| {
            *slot_in.borrow_mut() = Some(cx.entity().clone());
            SpikeSurface::new(cx)
        });
        cx.run_until_parked();
        window
            .update(cx, |view, _window, cx| {
                view.updates += 1;
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        let updates = window.update(cx, |view, _, _| view.updates).unwrap();
        assert_eq!(updates, 1);
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.simulate_mouse_down(
            point(px(10.0), px(10.0)),
            MouseButton::Left,
            Modifiers::default(),
        );
        visual.run_until_parked();
        let clicks = window.update(cx, |view, _, _| view.clicks).unwrap();
        assert_eq!(clicks, 1);
        window
            .update(cx, |view, window, cx| {
                let handle = view.focus_a.clone();
                window.focus(&handle, cx);
            })
            .unwrap();
        cx.run_until_parked();
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.simulate_keystrokes("a");
        visual.run_until_parked();
        let keys = window.update(cx, |view, _, _| view.keys.clone()).unwrap();
        assert_eq!(keys, vec!["a".to_string()]);
        window
            .update(cx, |view, window, cx| {
                let handle = view.focus_b.clone();
                window.focus(&handle, cx);
            })
            .unwrap();
        let focused_b = window
            .update(cx, |view, window, cx| view.focus_b.contains_focused(window, cx))
            .unwrap();
        assert!(focused_b);
        window
            .update(cx, |_view, window, _cx| {
                window.resize(size(px(500.0), px(400.0)));
            })
            .unwrap();
        cx.run_until_parked();
        let scale = window
            .update(cx, |_view, window, _cx| window.scale_factor())
            .unwrap();
        assert!(scale >= 1.0);
        let entity = slot.borrow().clone().unwrap();
        cx.spawn(|mut cx| async move {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(60))
                .await;
            entity.update(&mut cx, |view, cx| {
                view.updates += 1;
                cx.notify();
            });
        })
        .detach();
        window
            .update(cx, |_view, window, _cx| window.remove_window())
            .unwrap();
        cx.run_until_parked();
        for _ in 0..30 {
            let w = cx.add_window(|_window, cx| SpikeSurface::new(cx));
            cx.run_until_parked();
            w.update(cx, |_view, window, _cx| window.remove_window())
                .unwrap();
            cx.run_until_parked();
        }
    }
}
