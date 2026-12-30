//! Single Apple Silicon executable. No Rust package registry or bundled frameworks.
mod archive;
mod download;
mod frames;
mod host;
mod integrity;
mod preflight;
mod runtime;
mod ui;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn main() {
    ui::run()
}
