# trmnl-sim

A simulator for the [TRMNL](https://trmnl.com) e-ink display, running on the desktop or in the browser.
It polls the `/api/display` endpoint like a device does and shows the returned image in an 800×480 frame.

Written in Rust with [egui](https://github.com/emilk/egui).

> This is an unofficial project. It is not affiliated with or endorsed by TRMNL.

## Example

![weather](/weather.png "Weather").

## Features

- Native desktop app and WebAssembly build from the same code
- Works with trmnl.com or a self-hosted (BYOS) server, through a configurable base URL
- Auto-poll following the `refresh_rate` returned by the server (at least 5 s), with a retry 30 s after an error
- Shows the file name, refresh rate, countdown and firmware update or reset requests

## Requirements

- Rust 1.95 or later
- For the web build: the `wasm32-unknown-unknown` target and [Trunk](https://trunkrs.dev)

## Install

```sh
cargo install --locked trmnl-sim
trmnl-sim
```

## Run on the desktop

From a clone of the repository:

```sh
cargo run --release
```

Set `RUST_LOG=info` to see the requests in the terminal.

## Run in the browser

From a clone of the repository:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
trunk serve
```

This opens <http://localhost:8080>. For a production build, run `trunk build --release`; the output goes to `dist/`.

In the browser, the server and the image host must both allow cross-origin requests (CORS).

## Usage

1. Set **API Base URL** (default: `https://trmnl.com`).
2. Paste the device **API Key**, sent as the `Access-Token` header. On trmnl.com, find it under *Devices > Edit > Developer perks*.
3. Click **Refresh now**. With **Auto-poll** checked, the next refreshes happen automatically.

Only PNG images are supported.

> Polling `/api/display` with the key of a real device may advance its playlist.

## Your API key

The settings, including the API key, are saved **unencrypted** on your machine
(in the browser's local storage for the web build). Do not use the web build on a shared computer.

## Deployment

The workflow in `.github/workflows/pages.yml` builds the web app and deploys it to GitHub Pages on every pushed tag.
In the repository settings, set **Pages > Source** to **GitHub Actions**.

## License

[MIT](LICENSE)
