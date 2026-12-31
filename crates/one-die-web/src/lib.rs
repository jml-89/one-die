//! Browser WebAssembly shell and composition root for `one-die`.

mod host;

use wasm_bindgen::prelude::*;

/// Initializes the WebGL2 canvas, Web Audio player, deterministic simulation, and
/// `requestAnimationFrame` loop.
///
/// # Errors
///
/// Returns a [`JsValue`] if the browser window, canvas, WebGL2 context, shader compilation,
/// or event listener registration fails.
#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    host::run()
}
