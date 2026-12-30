mod api;
mod app;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    env_logger::init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([800.0, 600.0])
            .with_title("TRMNL Simulator"),
        ..Default::default()
    };

    eframe::run_native(
        "TRMNL Simulator",
        options,
        Box::new(|cc| Ok(Box::new(app::TrmnlSimApp::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;

    // Redirect panics to the browser console.
    console_error_panic_hook::set_once();
    // Route `log` macros to `console.log`.
    tracing_wasm::set_as_global_default();

    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async move {
        let document = web_sys::window()
            .expect("No window")
            .document()
            .expect("No document");

        let canvas = document
            .get_element_by_id("trmnl_canvas")
            .expect("Failed to find #trmnl_canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("#trmnl_canvas is not a HtmlCanvasElement");

        let start_result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(app::TrmnlSimApp::new(cc)))),
            )
            .await;

        if let Err(e) = start_result {
            log::error!("Failed to start eframe: {e:?}");
        }
    });
}
