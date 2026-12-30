pub use trmnl_api::device::DisplayResponse;

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::fetch_display;

#[cfg(target_arch = "wasm32")]
mod wasm;
#[cfg(target_arch = "wasm32")]
pub use wasm::fetch_display;

/// Errors that can occur while communicating with the TRMNL API.
#[derive(Debug)]
pub enum ApiError {
    Network(String),
    Http(u16, String),
    Decode(String),
    ImageDecode(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(msg) => write!(f, "network error: {msg}"),
            Self::Http(code, msg) => write!(f, "HTTP {code}: {msg}"),
            Self::Decode(msg) => write!(f, "decode error: {msg}"),
            Self::ImageDecode(msg) => write!(f, "image decode error: {msg}"),
        }
    }
}

impl std::error::Error for ApiError {}

/// Result of a successful display poll: the parsed response plus the
/// decoded image as raw RGBA8 pixels.
pub struct DisplayResult {
    pub response: DisplayResponse,
    /// RGBA8 pixels of the downloaded image.
    pub image_rgba: Vec<u8>,
    pub image_width: u32,
    pub image_height: u32,
}

/// Build the full `GET /api/display` URL from a base URL and device ID.
pub fn build_display_url(base_url: &str) -> String {
    let base = base_url.trim_end_matches('/');
    format!("{base}/api/display")
}

/// Decode the downloaded PNG into RGBA8 pixels.
fn decode_image(bytes: &[u8], response: DisplayResponse) -> Result<DisplayResult, ApiError> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| ApiError::ImageDecode(e.to_string()))?;
    let rgba = img.to_rgba8();
    Ok(DisplayResult {
        response,
        image_width: rgba.width(),
        image_height: rgba.height(),
        image_rgba: rgba.into_raw(),
    })
}
