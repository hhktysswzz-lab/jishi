use super::model::*;
use eframe::egui::{self, Color32, RichText};
use std::{
    fs,
    path::PathBuf,
    ptr::null_mut,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{Diagnostics::Debug::MessageBeep, SystemInformation::GetLocalTime},
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

fn minute() -> u32 {
    // GetLocalTime writes a complete SYSTEMTIME into caller-owned memory.
    unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        u32::from(t.wHour) * 60 + u32::from(t.wMinute)
    }
}

fn popup(items: Vec<Item>, seconds: u32) {
    // Each popup owns its window, message queue and font on one thread.
    thread::spawn(move || unsafe {
        let text = items
            .iter()
            .map(|i| i.text.as_str())
            .collect::<Vec<_>>()
            .join("\r\n\r\n");
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        if items.iter().any(|i| i.sound) {
            MessageBeep(MB_ICONINFORMATION);
        }
        // Coordinates below are logical pixels, including on high-DPI screens.
        use windows_sys::Win32::UI::HiDpi::{
            DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED, SetThreadDpiAwarenessContext,
        };
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED);
        const SS_WHITERECT: u32 = 6;
        let mut rect: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut rect).cast(), 0);
        let width = 430;
        let height = 58 + 110 * items.len() as i32;
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("及时 · 健康提醒"),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | SS_WHITERECT | WS_CLIPCHILDREN,
            (rect.right - width - 18).max(0),
            (rect.bottom - height - 18).max(0),
            width,
            height,
            null_mut(),
            null_mut(),
            null_mut(),
            std::ptr::null(),
        );
        if hwnd.is_null() {
            MessageBoxW(null_mut(), wide.as_ptr(), w!("及时"), MB_TOPMOST);
            return;
        }
        let label = CreateWindowExW(
            0,
            w!("STATIC"),
            wide.as_ptr(),
            WS_VISIBLE | WS_CHILD | 0x80,
            16,
            12,
            width - 38,
            height - 50,
            hwnd,
            null_mut(),
            null_mut(),
            std::ptr::null(),
        );
        let font = CreateFontW(
            -19,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            w!("Microsoft YaHei UI"),
        );
        SendMessageW(label, WM_SETFONT, font as usize, 1);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let until = std::time::Instant::now() + Duration::from_secs(seconds.into());
        let mut msg: MSG = std::mem::zeroed();
        while IsWindow(hwnd) != 0 && std::time::Instant::now() < until {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            thread::sleep(Duration::from_millis(35));
        }
        if IsWindow(hwnd) != 0 {
            DestroyWindow(hwnd);
        }
        DeleteObject(font);
    });
}
fn path() -> Result<PathBuf, String> {
    Ok(
        PathBuf::from(std::env::var_os("APPDATA").ok_or("找不到 AppData 目录")?)
            .join("Jishi")
            .join("settings.json"),
    )
}
fn read() -> Result<Settings, String> {
    let bytes = match fs::read(path()?) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(e) => return Err(e.to_string()),
    };
    let s: Settings = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    s.validate()?;
    Ok(s)
}
fn save(s: &Settings) -> Result<(), String> {
    s.validate()?;
    let file = path()?;
    let tmp = file.with_extension("tmp");
    fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&tmp, serde_json::to_vec_pretty(s).unwrap())
        .and_then(|_| fs::rename(tmp, file))
        .map_err(|e| e.to_string())
}
struct App {
    draft: Settings,
    live: Arc<Mutex<Schedule>>,
    status: String,
}
const TEAL: Color32 = Color32::from_rgb(0, 112, 103);
const INK: Color32 = Color32::from_rgb(23, 44, 62);
fn time(ui: &mut egui::Ui, m: &mut u32) {
    let (mut h, mut n) = (*m / 60, *m % 60);
    ui.add(egui::DragValue::new(&mut h).range(0..=23).suffix(" 时"));
    ui.add(egui::DragValue::new(&mut n).range(0..=59).suffix(" 分"));
    *m = h * 60 + n;
}
fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::WHITE)
        .corner_radius(12)
        .inner_margin(14)
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_secs(1));
        let mut live = self.live.lock().unwrap();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(241, 246, 247))
                    .inner_margin(20),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("及时").size(30.).strong().color(TEAL));
                        let state = if live.paused {
                            "已暂停"
                        } else if !live.settings.items.iter().any(|i| i.enabled) {
                            "全部关闭"
                        } else if live.settings.muted(minute()) {
                            "免打扰中"
                        } else {
                            "提醒运行中"
                        };
                        ui.label(RichText::new(state).color(INK));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(if live.paused {
                                    "继续提醒"
                                } else {
                                    "暂停全部"
                                })
                                .clicked()
                            {
                                live.paused = !live.paused
                            }
                        });
                    });
                    ui.label("最小化后继续提醒，关闭窗口退出。倒计时按已保存的设置显示。");
                    ui.add_space(6.);
                    for (idx, item) in self.draft.items.iter_mut().enumerate() {
                        ui.push_id(idx, |ui| {
                            card().show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.checkbox(
                                        &mut item.enabled,
                                        RichText::new(["喝水", "起身活动", "运动"][idx])
                                            .size(18.)
                                            .strong()
                                            .color(INK),
                                    );
                                    ui.add_space(8.);
                                    ui.label("每");
                                    ui.add(
                                        egui::DragValue::new(&mut item.minutes)
                                            .range(1..=1440)
                                            .suffix(" 分钟"),
                                    );
                                    ui.checkbox(&mut item.sound, "声音");
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let secs = live.left[idx];
                                            ui.label(
                                                RichText::new(
                                                    if live.settings.items[idx].enabled {
                                                        format!(
                                                            "剩余 {:02}:{:02}:{:02}",
                                                            secs / 3600,
                                                            secs / 60 % 60,
                                                            secs % 60
                                                        )
                                                    } else {
                                                        "已关闭".into()
                                                    },
                                                )
                                                .color(TEAL),
                                            );
                                        },
                                    );
                                });
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [ui.available_width() - 98., 30.],
                                        egui::TextEdit::singleline(&mut item.text)
                                            .char_limit(48)
                                            .hint_text("输入提醒文字"),
                                    );
                                    if ui
                                        .add_enabled(
                                            !item.text.trim().is_empty(),
                                            egui::Button::new("试提醒"),
                                        )
                                        .clicked()
                                    {
                                        popup(vec![item.clone()], self.draft.seconds)
                                    }
                                });
                            })
                        });
                    }
                    card().show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut self.draft.quiet, "免打扰");
                            ui.add_enabled_ui(self.draft.quiet, |ui| {
                                time(ui, &mut self.draft.start);
                                ui.label("至");
                                time(ui, &mut self.draft.end);
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label("弹窗停留");
                            ui.add(
                                egui::Slider::new(&mut self.draft.seconds, 5..=60).suffix(" 秒"),
                            );
                        });
                    });
                    ui.add_space(5.);
                    ui.horizontal(|ui| {
                        if ui
                            .add_sized(
                                [140., 38.],
                                egui::Button::new(
                                    RichText::new("保存并应用").color(Color32::WHITE),
                                )
                                .fill(TEAL),
                            )
                            .clicked()
                        {
                            self.status = match save(&self.draft) {
                                Ok(()) => {
                                    live.apply(self.draft.clone());
                                    "设置已保存".into()
                                }
                                Err(e) => format!("保存失败 · {e}"),
                            };
                        }
                        if ui.button("撤销更改").clicked() {
                            self.draft = live.settings.clone();
                            self.status.clear()
                        }
                        if ui.button("恢复默认").clicked() {
                            self.draft = Settings::default();
                            self.status.clear()
                        }
                        if self.draft != live.settings {
                            ui.label(
                                RichText::new("有未保存的更改")
                                    .color(Color32::from_rgb(150, 75, 0)),
                            );
                        }
                    });
                    if self.draft != live.settings && self.status == "设置已保存" {
                        self.status.clear()
                    }
                    ui.label(&self.status);
                });
            });
    }
}
pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([680., 650.])
            .with_min_inner_size([585., 410.]),
        ..Default::default()
    };
    eframe::run_native(
        "及时 · 健康提醒",
        options,
        Box::new(|cc| {
            let ctx = &cc.egui_ctx;
            let mut fonts = egui::FontDefinitions::default();
            let dir =
                PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()))
                    .join("Fonts");
            for name in [
                "msyh.ttc",
                "msyh.ttf",
                "simhei.ttf",
                "simsun.ttc",
                "Deng.ttf",
            ] {
                if let Ok(bytes) = fs::read(dir.join(name)) {
                    fonts
                        .font_data
                        .insert("cn".into(), egui::FontData::from_owned(bytes).into());
                    for list in fonts.families.values_mut() {
                        list.push("cn".into())
                    }
                    break;
                }
            }
            ctx.set_fonts(fonts);
            ctx.set_visuals(egui::Visuals::light());
            ctx.style_mut(|s| {
                s.spacing.item_spacing = egui::vec2(9., 8.);
                s.spacing.interact_size.y = 28.;
                s.visuals.selection.bg_fill = TEAL;
                for font in s.text_styles.values_mut() {
                    font.size = 15.;
                }
            });
            let (draft, status) = match read() {
                Ok(s) => (s, String::new()),
                Err(e) => (Settings::default(), format!("读取失败，已使用默认值 · {e}")),
            };
            let live = Arc::new(Mutex::new(Schedule::new(draft.clone())));
            let worker = Arc::clone(&live);
            thread::spawn(move || {
                let mut last = std::time::Instant::now();
                loop {
                    thread::sleep(Duration::from_secs(1));
                    let mut schedule = worker.lock().unwrap();
                    let elapsed = last.elapsed().as_secs();
                    last += Duration::from_secs(elapsed);
                    let items = schedule.tick(elapsed, minute());
                    if !items.is_empty() {
                        popup(items, schedule.settings.seconds)
                    }
                }
            });
            Ok(Box::new(App {
                draft,
                live,
                status,
            }))
        }),
    )
}
