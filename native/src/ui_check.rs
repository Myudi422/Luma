use super::*;
use std::time::Duration;
pub fn run(ui: &MainWindow) -> slint::Timer {
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/ui-check");
    std::fs::create_dir_all(&out).unwrap();
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    let mut phase = 0;
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(550),
        move || {
            let Some(w) = weak.upgrade() else { return };
            if w.get_busy() {
                return;
            }
            let save = |name: &str| {
                let img = w.window().take_snapshot().unwrap();
                image::save_buffer(
                    out.join(format!("{name}.png")),
                    img.as_bytes(),
                    img.width(),
                    img.height(),
                    image::ColorType::Rgba8,
                )
                .unwrap();
            };
            match phase {
                0 => {
                    save("dashboard");
                    w.invoke_cmd(0, 1);
                }
                1 => {
                    save("cleaner-empty");
                    w.invoke_cmd(0, 5);
                }
                2 => {
                    save("apps");
                    assert!(w.get_count() > 0);
                    w.invoke_search("Chrome".into());
                    assert!(w.get_count() > 0);
                    save("search");
                    w.invoke_cmd(2, 0);
                }
                3 => {
                    save("cleaner");
                    w.invoke_cmd(0, 6);
                }
                4 => {
                    save("registry-empty");
                    w.invoke_cmd(29, 0);
                }
                5 => {
                    save("registry-scanned");
                    w.invoke_cmd(0, 7);
                }
                6 => {
                    save("history");
                    w.invoke_cmd(0, 0);
                }
                _ => {
                    save("small");
                    w.hide().unwrap();
                }
            }
            phase += 1;
        },
    );
    timer
}
