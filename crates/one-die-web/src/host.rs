//! Wasm-world Anti-Corruption Layer: DOM lifecycle, input queuing, monotonic host clock,
//! browser crypto seeding, and composition of sim, presentation, WebGL2, and Web Audio.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use glam::Vec2;
use one_die_audio_webaudio::WebAudioPlayer;
use one_die_presentation::{AudioPlanner, DieCamera, SceneExtractor};
use one_die_render_webgl::RisographRenderer;
use one_die_sim::{FixedStepDriver, RenderAlpha, SimCommand, Simulation};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    console, HtmlCanvasElement, KeyboardEvent, PointerEvent, WebGl2RenderingContext, Window,
};

/// Normalized host input queued inside DOM callbacks and drained deterministically on the frame tick.
#[derive(Clone, Copy, Debug)]
enum HostInput {
    PointerTap { ndc: Vec2 },
    KeyboardRoll,
}

struct HostApp {
    window: Window,
    canvas: HtmlCanvasElement,
    sim: Simulation,
    step_driver: FixedStepDriver,
    camera: DieCamera,
    audio_planner: AudioPlanner,
    audio_player: WebAudioPlayer,
    renderer: RisographRenderer,
    input_queue: VecDeque<HostInput>,
    last_time_ms: Option<f64>,
    last_alpha: RenderAlpha,
    presentation_time_sec: f64,
}

fn host_seed() -> u64 {
    let mut bytes = [0u8; 8];
    if getrandom::getrandom(&mut bytes).is_ok() {
        let seed = u64::from_le_bytes(bytes);
        if seed != 0 {
            return seed;
        }
    }
    0xD1B5_4A32_D192_ED03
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

impl HostApp {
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

    fn aspect_ratio(&self) -> f32 {
        (self.canvas.width().max(1) as f32) / (self.canvas.height().max(1) as f32)
    }

    fn enqueue_input(&mut self, input: HostInput) {
        // Wake Web Audio immediately inside the synchronous browser user-gesture callback.
        self.audio_player.unlock();
        self.input_queue.push_back(input);
    }

    fn drain_inputs_into_sim(&mut self) {
        if self.input_queue.is_empty() {
            return;
        }
        let aspect = self.aspect_ratio();
        let die_pose = SceneExtractor::interpolated_die_pose(
            self.sim.prev_snapshot(),
            self.sim.curr_snapshot(),
            self.last_alpha,
        );
        while let Some(input) = self.input_queue.pop_front() {
            let cmd = match input {
                HostInput::PointerTap { ndc } => {
                    self.camera
                        .tap_to_command(ndc, aspect, die_pose.position, die_pose.orientation)
                }
                HostInput::KeyboardRoll => SimCommand::Roll {
                    tap_world_dir: None,
                },
            };
            self.sim.enqueue(cmd);
        }
    }

    fn frame(&mut self, now_ms: f64) {
        self.sync_canvas_size();

        let raw_dt_sec = self.last_time_ms.map_or(0.0, |prev_ms| {
            let delta_ms = now_ms - prev_ms;
            if delta_ms.is_finite() && delta_ms > 0.0 {
                delta_ms * 0.001
            } else {
                0.0
            }
        });
        self.last_time_ms = Some(now_ms);

        // Translate queued browser inputs into world-space domain commands before stepping sim.
        self.drain_inputs_into_sim();

        // Advance simulation on the deterministic multi-rate fixed clock (120 / 60 / 15 Hz).
        let step = self.sim.step_realtime(&mut self.step_driver, raw_dt_sec);
        self.last_alpha = step.alpha;
        self.presentation_time_sec += step.clamped_dt_sec;

        // Dispatch domain events through the pure audio planner into Web Audio.
        let audio_cmds = self.audio_planner.plan_events(&step.events);
        self.audio_player.play_batch(&audio_cmds);

        // Update cinema camera using the sanitized host frame delta.
        self.camera.update(
            &self.sim.curr_snapshot().die,
            Some(&self.sim.curr_snapshot().world),
            step.clamped_dt_sec,
        );

        // Extract an interpolated backend-agnostic RenderFrame and submit to WebGL2.
        let aspect = self.aspect_ratio();
        let frame = SceneExtractor::extract(
            self.sim.prev_snapshot(),
            self.sim.curr_snapshot(),
            step.alpha,
            &self.camera,
            aspect,
            self.presentation_time_sec,
        );
        self.renderer.render(&frame);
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

    let sim = Simulation::with_seed(host_seed());
    let camera = DieCamera::new(sim.curr_snapshot().die.position);
    let renderer = RisographRenderer::new(gl, init_w.cast_signed(), init_h.cast_signed())
        .map_err(|e| JsValue::from_str(&e))?;

    let state = Rc::new(RefCell::new(HostApp {
        window: window.clone(),
        canvas: canvas.clone(),
        sim,
        step_driver: FixedStepDriver::default(),
        camera,
        audio_planner: AudioPlanner::new(),
        audio_player: WebAudioPlayer::new(),
        renderer,
        input_queue: VecDeque::new(),
        last_time_ms: None,
        last_alpha: RenderAlpha::ONE,
        presentation_time_sec: 0.0,
    }));

    // Pointer taps normalize DOM client coordinates to NDC and enqueue for the next sim tick.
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
            state.borrow_mut().enqueue_input(HostInput::PointerTap {
                ndc: Vec2::new(x as f32, y as f32),
            });
        });
        canvas.add_event_listener_with_callback(
            "pointerdown",
            on_pointer_down.as_ref().unchecked_ref(),
        )?;
        on_pointer_down.forget();
    }

    // Space / Enter keyboard support enqueues a roll command cleanly.
    {
        let state = Rc::clone(&state);
        let on_key_down = Closure::<dyn FnMut(KeyboardEvent)>::new(move |ev: KeyboardEvent| {
            if ev.repeat() {
                return;
            }
            let code = ev.code();
            if code == "Space" || code == "Enter" {
                ev.prevent_default();
                state.borrow_mut().enqueue_input(HostInput::KeyboardRoll);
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
