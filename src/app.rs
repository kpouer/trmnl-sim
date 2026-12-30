use eframe::egui::{self, Color32, ColorImage, RichText, TextureHandle, TextureOptions};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use web_time::Instant;

use crate::api::{self, DisplayResponse};

/// Native TRMNL OG screen resolution.
pub const SCREEN_WIDTH: u32 = 800;
pub const SCREEN_HEIGHT: u32 = 480;

/// Messages sent from the background fetch thread/task to the UI.
enum FetchMsg {
    Success(api::DisplayResult),
    Error(String),
}

/// What the background worker was asked to do.
enum FetchState {
    Idle,
    Loading,
}

pub struct TrmnlSimApp {
    // Configuration
    base_url: String,
    device_id: String,
    api_key: String,

    // Polling state
    last_response: Option<DisplayResponse>,
    last_error: Option<String>,
    last_fetch: Option<Instant>,
    next_refresh: Option<Instant>,
    refresh_rate_secs: u64,

    // Image state
    texture: Option<TextureHandle>,
    image_filename: String,

    // Background worker communication
    tx: Sender<FetchMsg>,
    rx: Receiver<FetchMsg>,
    fetch_state: FetchState,

    // UI state
    auto_poll: bool,
}

const DEFAULT_URL: &str = "https://trmnl.com";

impl TrmnlSimApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Restore persisted config if available.
        let (base_url, device_id, api_key) = if let Some(storage) = cc.storage {
            let base = eframe::get_value::<String>(storage, "base_url")
                .unwrap_or_else(|| DEFAULT_URL.to_string());
            let id = eframe::get_value::<String>(storage, "device_id").unwrap_or_default();
            let key = eframe::get_value::<String>(storage, "api_key").unwrap_or_default();
            (base, id, key)
        } else {
            (DEFAULT_URL.to_string(), String::new(), String::new())
        };

        let (tx, rx) = mpsc::channel();

        Self {
            base_url,
            device_id,
            api_key,
            last_response: None,
            last_error: None,
            last_fetch: None,
            next_refresh: None,
            refresh_rate_secs: 900,
            texture: None,
            image_filename: String::new(),
            tx,
            rx,
            fetch_state: FetchState::Idle,
            auto_poll: true,
        }
    }

    /// Spawn a background task to fetch the display data.
    fn spawn_fetch(&mut self) {
        if matches!(self.fetch_state, FetchState::Loading) {
            return;
        }
        self.fetch_state = FetchState::Loading;
        self.last_error = None;

        let base_url = self.base_url.clone();
        let api_key = self.api_key.clone();
        let tx = self.tx.clone();

        #[cfg(not(target_arch = "wasm32"))]
        {
            std::thread::spawn(move || {
                let result = api::fetch_display(&base_url, &api_key);
                let msg = match result {
                    Ok(res) => FetchMsg::Success(res),
                    Err(e) => FetchMsg::Error(e.to_string()),
                };
                let _ = tx.send(msg);
            });
        }

        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                let result = api::fetch_display(&base_url, &api_key).await;
                let msg = match result {
                    Ok(res) => FetchMsg::Success(res),
                    Err(e) => FetchMsg::Error(e.to_string()),
                };
                let _ = tx.send(msg);
            });
        }
    }

    /// Process any pending messages from the background worker.
    fn poll_channel(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            self.fetch_state = FetchState::Idle;
            match msg {
                FetchMsg::Success(result) => {
                    let resp = result.response;
                    self.refresh_rate_secs = resp.refresh_rate.max(5);
                    self.image_filename = resp.filename.clone().unwrap_or_default();
                    self.last_fetch = Some(Instant::now());
                    self.next_refresh =
                        Some(Instant::now() + Duration::from_secs(self.refresh_rate_secs));
                    self.last_response = Some(resp);
                    self.last_error = None;

                    // Decode RGBA bytes into an egui texture.
                    let color_image = ColorImage::from_rgba_unmultiplied(
                        [result.image_width as usize, result.image_height as usize],
                        &result.image_rgba,
                    );
                    let texture =
                        ctx.load_texture("trmnl_display", color_image, TextureOptions::LINEAR);
                    self.texture = Some(texture);
                    log::info!(
                        "Display updated: {} ({}x{})",
                        self.image_filename,
                        result.image_width,
                        result.image_height
                    );
                }
                FetchMsg::Error(e) => {
                    self.last_error = Some(e.clone());
                    log::error!("Fetch failed: {e}");
                    // Retry after a short delay on error.
                    self.next_refresh = Some(Instant::now() + Duration::from_secs(30));
                }
            }
        }
    }

    /// Check if it's time to poll again.
    fn check_auto_poll(&mut self) {
        if !self.auto_poll {
            return;
        }
        if matches!(self.fetch_state, FetchState::Loading) {
            return;
        }
        if let Some(next) = self.next_refresh {
            if Instant::now() >= next {
                self.spawn_fetch();
            }
        }
    }

    fn ui_config_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("TRMNL Simulator");
        ui.add_space(8.0);

        ui.label("API Base URL:");
        ui.text_edit_singleline(&mut self.base_url);
        ui.add_space(4.0);

        ui.label("Device ID (optional):");
        ui.text_edit_singleline(&mut self.device_id);
        ui.add_space(4.0);

        ui.label("API Key (Access-Token):");
        ui.add(egui::TextEdit::singleline(&mut self.api_key).password(true));
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            if ui.button("🔄 Refresh now").clicked() {
                self.spawn_fetch();
            }
            ui.checkbox(&mut self.auto_poll, "Auto-poll");
        });

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);

        // Status section
        ui.label(RichText::new("Status").strong());
        if let Some(resp) = &self.last_response {
            ui.label(format!(
                "Filename: {}",
                resp.filename.as_deref().unwrap_or_default()
            ));
            ui.label(format!("Refresh rate: {}s", resp.refresh_rate));
            if resp.update_firmware {
                ui.label(RichText::new("⚠ Firmware update requested").color(Color32::YELLOW));
            }
            if resp.reset_firmware {
                ui.label(RichText::new("⚠ Factory reset requested").color(Color32::RED));
            }
        } else {
            ui.label("No data yet");
        }

        if let Some(err) = &self.last_error {
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Error: {err}")).color(Color32::RED));
        }

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);

        // Countdown
        if let Some(next) = self.next_refresh {
            let now = Instant::now();
            if now < next {
                let remaining = (next - now).as_secs();
                ui.label(format!("Next refresh in: {remaining}s"));
            } else {
                ui.label("Refreshing…");
            }
        }

        if let Some(last) = self.last_fetch {
            let elapsed = last.elapsed().as_secs();
            ui.label(format!("Last update: {elapsed}s ago"));
        }
    }

    fn ui_screen(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let available = ui.available_size();
        let screen_aspect = SCREEN_WIDTH as f32 / SCREEN_HEIGHT as f32;

        // Calculate the display size preserving aspect ratio.
        let (width, height) = if available.x / available.y > screen_aspect {
            (available.y * screen_aspect, available.y)
        } else {
            (available.x, available.x / screen_aspect)
        };

        let size = egui::vec2(width, height);
        let (rect, _response) = ui.allocate_exact_size(size, egui::Sense::hover());

        // Device bezel (dark gray frame around the screen).
        let bezel = 12.0;
        let bezel_rect = rect.expand(bezel);
        ui.painter()
            .rect_filled(bezel_rect, 8.0, Color32::from_rgb(40, 40, 40));

        // Screen background.
        ui.painter().rect_filled(rect, 2.0, Color32::WHITE);

        // Draw the current image if available.
        if let Some(texture) = &self.texture {
            let img_size = texture.resolution();
            let img_aspect = img_size[0] as f32 / img_size[1] as f32;

            // Fit image inside screen preserving aspect ratio.
            let (iw, ih) = if rect.width() / rect.height() > img_aspect {
                (rect.height() * img_aspect, rect.height())
            } else {
                (rect.width(), rect.width() / img_aspect)
            };
            let img_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(iw, ih));

            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter()
                .image(texture.id(), img_rect, uv, Color32::WHITE);
        } else {
            // Placeholder when no image is loaded.
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "No image — click Refresh",
                egui::FontId::proportional(18.0),
                Color32::from_rgb(120, 120, 120),
            );
        }

        // Screen border.
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0_f32, Color32::from_rgb(80, 80, 80)),
            egui::StrokeKind::Inside,
        );

        // Resolution label below the screen.
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(
                egui::pos2(rect.min.x, rect.max.y + 4.0),
                egui::vec2(rect.width(), 20.0),
            )),
            |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{SCREEN_WIDTH}×{SCREEN_HEIGHT}"))
                            .size(11.0)
                            .color(Color32::GRAY),
                    );
                });
            },
        );

        // Request repaint for countdown updates.
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

impl eframe::App for TrmnlSimApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx();
        self.poll_channel(ctx);
        self.check_auto_poll();

        egui::Panel::left("config_panel")
            .default_size(250.0)
            .min_size(200.0)
            .max_size(400.0)
            .resizable(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.ui_config_panel(ui);
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            self.ui_screen(ui);
        });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "base_url", &self.base_url);
        eframe::set_value(storage, "device_id", &self.device_id);
        eframe::set_value(storage, "api_key", &self.api_key);
    }
}
