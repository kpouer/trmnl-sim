use super::{ApiError, DisplayResponse, DisplayResult, build_display_url, decode_image};
use trmnl_api::device::headers;

/// Fetch and decode the next display image. Async — designed for wasm32.
pub async fn fetch_display(base_url: &str, api_key: &str) -> Result<DisplayResult, ApiError> {
    let url = build_display_url(base_url);
    log::info!("GET {url}");

    let client = reqwest::Client::new();
    let mut req = client.get(&url).header(
        "User-Agent",
        concat!("trmnl-sim/", env!("CARGO_PKG_VERSION")),
    );
    // Device API key (Devices > Edit > Developer perks).
    if !api_key.is_empty() {
        req = req.header(headers::ACCESS_TOKEN, api_key);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| ApiError::Network(e.to_string()))?;

    let status = resp.status().as_u16();
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(ApiError::Http(status, body));
    }

    let body = resp
        .text()
        .await
        .map_err(|e| ApiError::Decode(e.to_string()))?;
    let display: DisplayResponse =
        serde_json::from_str(&body).map_err(|e| ApiError::Decode(e.to_string()))?;

    let image_url = display.image_url.clone().unwrap_or_default();
    if image_url.is_empty() {
        return Err(ApiError::Decode("empty image_url in response".into()));
    }

    let img_resp = client
        .get(&image_url)
        .send()
        .await
        .map_err(|e| ApiError::Network(e.to_string()))?;

    if !img_resp.status().is_success() {
        return Err(ApiError::Http(
            img_resp.status().as_u16(),
            "failed to download image".into(),
        ));
    }

    let bytes = img_resp
        .bytes()
        .await
        .map_err(|e| ApiError::Network(e.to_string()))?;
    decode_image(&bytes, display)
}
