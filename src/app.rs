use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec2;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    console, HtmlCanvasElement, KeyboardEvent, PointerEvent, WebGl2RenderingContext, Window,
};

use crate::audio::DieAudio;
use crate::camera::{DieCamera, TapTarget};
use crate::physics::DiePhysics;
use crate::pond_field::depth_norm;
use crate::renderer::RisographRenderer;
use crate::world::{WorldEvent, WorldState};

struct AppState {
    window: Window,
    canvas: HtmlCanvasElement,
    die: DiePhysics,
    world: WorldState,
    camera: DieCamera,
    renderer: RisographRenderer,
    audio: DieAudio,
    last_time_ms: Option<f64>,
    elapsed_sec: f32,
}

fn canvas_pixel_size(canvas: &HtmlCanvasElement, window: &Window) -> (u32, u32) {
    let dpr = window.device_pixel_ratio().clamp(1.0, 2.0);
    let css_w = f64::from(canvas.client_width().max(1));
    let css_h = f64::from(canvas.client_height().max(1));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "css_w/css_h >= 1.0 and dpr is clamped to [1.0, 2.0], yielding bounded positive pixel dimensions"
    )]
    ((css_w * dpr).round() as u32, (css_h * dpr).round() as u32)
}

impl AppState {
    fn sync_canvas_size(&mut self) {
        let (target_w, target_h) = canvas_pixel_size(&self.canvas, &self.window);

        if self.canvas.width() != target_w || self.canvas.height() != target_h {
            self.canvas.set_width(target_w);
            self.canvas.set_height(target_h);
            if let Err(err) = self
                .renderer
                .resize(target_w.cast_signed(), target_h.cast_signed())
            {
                console::error_1(&JsValue::from_str(&format!("resize error: {err}")));
            }
        }
    }

    fn handle_tap(&mut self, tap_ndc: Vec2) {
        self.world.on_user_tap();
        let aspect = (self.canvas.width().max(1) as f32) / (self.canvas.height().max(1) as f32);
        match self.camera.classify_tap(tap_ndc, aspect, &self.die) {
            Some(TapTarget::Die(hit)) => {
                let fb = self.die.tap_die(hit.world_point, hit.world_normal);
                self.audio.play_toss(fb.intensity, fb.spininess);
            }
            Some(TapTarget::Table(world_xz)) => {
                self.die.tap_table(world_xz);
                self.audio.play_table_tap(depth_norm(world_xz));
            }
            None => {
                let fb = self.die.roll(None);
                self.audio.play_toss(fb.intensity, fb.spininess);
            }
        }
    }

    fn trigger_keyboard_roll(&mut self) {
        self.world.on_user_tap();
        let fb = self.die.roll(None);
        self.audio.play_toss(fb.intensity, fb.spininess);
    }

    fn frame(&mut self, now_ms: f64) {
        self.sync_canvas_size();

        #[expect(
            clippy::cast_possible_truncation,
            reason = "frame delta is clamped to [0.0, 0.05] seconds before narrowing to f32"
        )]
        let dt = self.last_time_ms.map_or(1.0 / 60.0, |prev| {
            ((now_ms - prev) * 0.001).clamp(0.0, 0.05) as f32
        });
        self.last_time_ms = Some(now_ms);
        self.elapsed_sec += dt;

        let events = self.die.step_with_world(dt, Some(&mut self.world));
        for toss in events.wave_tosses {
            self.audio.play_toss(toss.intensity, toss.spininess);
        }
        for ev in events.impacts {
            self.audio.play_impact(ev.intensity, ev.depth_norm);
        }
        for wev in events.world_events {
            match wev {
                WorldEvent::FaceSettled { face, effect_count } => {
                    self.audio.play_face_settle(face, effect_count);
                }
                WorldEvent::FoodEaten { kind, meals_eaten } => {
                    self.audio.play_food_eaten(kind, meals_eaten);
                }
                WorldEvent::CreatureStartled { count } => {
                    self.audio.play_creature_startled(count);
                }
                WorldEvent::PondCallEcho { step } => {
                    self.audio.play_pond_call_echo(step);
                }
                WorldEvent::RainDrop { pitch_norm } => {
                    self.audio.play_rain_drop(pitch_norm);
                }
                WorldEvent::PortalResonance { axis } => {
                    self.audio.play_portal_resonance(axis);
                }
                WorldEvent::UnderSurfaceNudge { is_leviathan } => {
                    self.audio.play_under_surface_nudge(is_leviathan);
                }
                WorldEvent::BasinAwakened => {
                    self.audio.play_basin_awakened();
                }
            }
        }

        self.camera
            .update_with_world(&self.die, Some(&self.world), dt);
        self.renderer
            .render(&self.die, &self.world, &self.camera, self.elapsed_sec);
    }
}

type RafClosure = Closure<dyn FnMut(f64)>;

pub(crate) fn run() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();

    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let document = window
        .document()
        .ok_or_else(|| JsValue::from_str("no document"))?;
    let canvas = document
        .get_element_by_id("canvas")
        .ok_or_else(|| JsValue::from_str("missing #canvas element"))?
        .dyn_into::<HtmlCanvasElement>()?;

    let (init_w, init_h) = canvas_pixel_size(&canvas, &window);
    canvas.set_width(init_w);
    canvas.set_height(init_h);

    let context_opts = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&context_opts, &"antialias".into(), &JsValue::FALSE);
    let _ = js_sys::Reflect::set(&context_opts, &"alpha".into(), &JsValue::FALSE);
    let _ = js_sys::Reflect::set(
        &context_opts,
        &"powerPreference".into(),
        &JsValue::from_str("high-performance"),
    );

    let gl = canvas
        .get_context_with_context_options("webgl2", &context_opts)?
        .ok_or_else(|| JsValue::from_str("WebGL2 is not available"))?
        .dyn_into::<WebGl2RenderingContext>()?;

    let die = DiePhysics::new();
    let world = WorldState::new();
    let camera = DieCamera::new(die.position);
    let renderer = RisographRenderer::new(gl, init_w.cast_signed(), init_h.cast_signed())
        .map_err(|e| JsValue::from_str(&e))?;
    let audio = DieAudio::new();

    let state = Rc::new(RefCell::new(AppState {
        window: window.clone(),
        canvas: canvas.clone(),
        die,
        world,
        camera,
        renderer,
        audio,
        last_time_ms: None,
        elapsed_sec: 0.0,
    }));

    // Tap / click the die directly for hit-point torque impulses, or the table to send out a wave.
    {
        let state = Rc::clone(&state);
        let canvas_for_cb = canvas.clone();
        let on_pointer_down = Closure::<dyn FnMut(PointerEvent)>::new(move |ev: PointerEvent| {
            ev.prevent_default();
            let rect = canvas_for_cb.get_bounding_client_rect();
            let w = rect.width().max(1.0);
            let h = rect.height().max(1.0);
            let x = ((f64::from(ev.client_x()) - rect.left()) / w) * 2.0 - 1.0;
            let y = 1.0 - ((f64::from(ev.client_y()) - rect.top()) / h) * 2.0;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "normalized device coordinates in [-1, 1] fit cleanly in f32"
            )]
            state.borrow_mut().handle_tap(Vec2::new(x as f32, y as f32));
        });
        canvas.add_event_listener_with_callback(
            "pointerdown",
            on_pointer_down.as_ref().unchecked_ref(),
        )?;
        on_pointer_down.forget();
    }

    // Space / Enter keyboard support for accessibility and desktop play.
    {
        let state = Rc::clone(&state);
        let on_key_down = Closure::<dyn FnMut(KeyboardEvent)>::new(move |ev: KeyboardEvent| {
            if ev.repeat() {
                return;
            }
            let code = ev.code();
            if code == "Space" || code == "Enter" {
                ev.prevent_default();
                state.borrow_mut().trigger_keyboard_roll();
            }
        });
        window.add_event_listener_with_callback("keydown", on_key_down.as_ref().unchecked_ref())?;
        on_key_down.forget();
    }

    // Main requestAnimationFrame loop.
    let raf_cell: Rc<RefCell<Option<RafClosure>>> = Rc::new(RefCell::new(None));
    let raf_cell_inner = Rc::clone(&raf_cell);
    let state_for_raf = Rc::clone(&state);
    let window_for_raf = window.clone();

    *raf_cell.borrow_mut() = Some(Closure::new(move |now_ms: f64| {
        state_for_raf.borrow_mut().frame(now_ms);
        if let Some(cb) = raf_cell_inner.borrow().as_ref() {
            let _ = window_for_raf.request_animation_frame(cb.as_ref().unchecked_ref());
        }
    }));

    if let Some(cb) = raf_cell.borrow().as_ref() {
        window.request_animation_frame(cb.as_ref().unchecked_ref())?;
    }

    Ok(())
}
