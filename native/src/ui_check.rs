//! Deterministic examples for documentation. Never load a user's paths or history.
use super::*;

pub fn example() -> State {
    let gb = 1u64 << 30;
    let groups = [
        ("Edge", "Browser", 740),
        ("Firefox", "Browser", 540),
        ("Spotify", "Aplikasi", 320),
        ("Cargo", "Developer", 258),
        ("Cursor", "AI", 197),
    ]
    .into_iter()
    .enumerate()
    .map(|(id, (app, category, mb))| cleaner::Group {
        id,
        app: app.into(),
        category: category.into(),
        path: format!(r"C:\Users\Demo\AppData\Local\{app}\Cache"),
        count: 50,
        bytes: mb << 20,
        busy: false,
        closable: false,
    })
    .collect();
    State {
        prefs: Prefs {
            welcome: true,
            english: true,
            theme: 1,
            dev: true,
            ai: true,
            freed: 12 * gb,
            drives: vec!["C:".into(), "D:".into()],
            history: [
                ("5 lokasi cache · 0 dilewati", "16.09"),
                ("Analisis C: · 168 GB", "16.07"),
                ("Startup Luma diperbarui", "16.04"),
                ("Deep Clean · 1,4 GB", "15.45"),
            ]
            .into_iter()
            .map(|(s, t)| (s.into(), format!("17/12/2026  ·  {t}")))
            .collect(),
            ..Default::default()
        },
        disks: vec![
            windows::Disk {
                id: "C:".into(),
                total: 256 * gb,
                free: 88 * gb,
            },
            windows::Disk {
                id: "D:".into(),
                total: 512 * gb,
                free: 308 * gb,
            },
        ],
        startup: ["Luma", "OneDrive", "Spotify", "Teams"]
            .into_iter()
            .map(|name| startup::Startup {
                name: name.into(),
                scope: "Pengguna".into(),
                source: "Run".into(),
                editable: true,
                enabled: Some(true),
                own: name == "Luma",
            })
            .collect(),
        apps: ["Firefox", "Blender", "Visual Studio Code", "Spotify"]
            .into_iter()
            .map(|name| catalog::App {
                name: name.into(),
                source: "Desktop".into(),
                removable: true,
                ..Default::default()
            })
            .collect(),
        scan: Some(Scan {
            plan: Default::default(),
            report: cleaner::Report {
                discovery: Default::default(),
                groups,
                skipped: 0,
                token: 0,
            },
            chosen: [0, 1, 2].into(),
            prepared: Default::default(),
        }),
        ..Default::default()
    }
}
pub fn run(ui: &MainWindow) -> slint::Timer {
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/ui-check");
    std::fs::create_dir_all(&out).unwrap();
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    let mut phase = 0;
    let cases = [
        (1080, 700, true),
        (820, 540, false),
        (640, 380, true),
        (960, 600, false),
    ];
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(240),
        move || {
            let Some(w) = weak.upgrade() else { return };
            if phase > 0 {
                let img = w.window().take_snapshot().unwrap();
                let name = format!("case-{}-{}.png", (phase - 1) / 9, (phase - 1) % 9);
                image::save_buffer(
                    out.join(name),
                    img.as_bytes(),
                    img.width(),
                    img.height(),
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            if phase >= cases.len() * 9 {
                w.hide().unwrap();
                return;
            }
            let (width, height, en) = cases[phase / 9];
            let page = phase % 9;
            if page == 0 {
                w.window()
                    .set_size(slint::LogicalSize::new(width as f32, height as f32));
                if en != w.global::<Style>().get_english() {
                    w.invoke_cmd(38, 0)
                }
            }
            w.invoke_cmd(0, page as i32);
            if page == 1 {
                w.invoke_cmd(44, 0)
            }
            w.global::<Style>().set_dark(page == 8 || phase / 9 == 3);
            if page == 8 {
                w.set_folder(r"D:\Projects".into());
                w.set_subtitle(
                    if en {
                        "4 results · 0 skipped"
                    } else {
                        "4 hasil · 0 dilewati"
                    }
                    .into(),
                );
                w.set_count(4);
                w.set_rows(model(
                    [
                        ("Video", 52.),
                        ("Audio", 24.),
                        ("Archives", 16.),
                        ("Documents", 8.),
                    ]
                    .into_iter()
                    .map(|(label, n)| Row {
                        title: label.into(),
                        ratio: n / 100.,
                        detail: format!("{n}%").into(),
                        size: format!("{:.1} GB", n / 4.).into(),
                        disabled: true,
                        ..Default::default()
                    })
                    .collect(),
                ));
            }
            phase += 1;
        },
    );
    timer
}
