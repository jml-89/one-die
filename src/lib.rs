pub mod camera;
pub mod die_mesh;
pub mod physics;
pub mod pond_field;
pub mod world;
pub mod world_meshes;

#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(target_arch = "wasm32")]
mod audio;
#[cfg(target_arch = "wasm32")]
mod renderer;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// Initializes the WebGL2 canvas, audio engine, and `requestAnimationFrame` loop.
///
/// # Errors
///
/// Returns a [`JsValue`] if the browser window, canvas, WebGL2 context, shader compilation,
/// or event listener registration fails.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    app::run()
}
