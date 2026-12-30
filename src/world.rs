use glam::{Mat4, Quat, Vec2, Vec3};

use crate::die_mesh::DIE_HALF_SIZE;
use crate::physics::TABLE_WAVE_SPEED;

pub const MAX_MARKS: usize = 24;
pub const MAX_THREADS: usize = 12;
pub const MAX_TIDES: usize = 2;
pub const MAX_STARS: usize = 20;
pub const MAX_CARRIED_STARS: usize = 5;

/// Expansion speed of a Face-6 Grand Ink Tide in world units per second.
/// Must match `GRAND_TIDE_SPEED` in `shaders/scene.frag.glsl`.
pub const GRAND_TIDE_SPEED: f32 = 4.2;
pub const GRAND_TIDE_MAX_AGE: f32 = 2.8;

/// World gameplay & audio events emitted by world-die interactions.
#[derive(Clone, Copy, Debug)]
pub enum WorldEvent {
    FaceSettled {
        face: u8,
        amplified_stars: u8,
        nourished_count: u8,
    },
    CairnRicochet {
        position: Vec3,
        intensity: f32,
        charge_level: u8,
    },
    SunBounce {
        position: Vec3,
        intensity: f32,
    },
    WindGust {
        intensity: f32,
    },
    LoomResonance {
        connections: u8,
    },
    StarCaptured {
        carried_count: u8,
    },
    TideEcho {
        step: u8,
    },
}

/// Type of sculpted 3D risograph prop standing on the cotton paper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Blossom,
    Cairn,
    Vane,
    Bollard,
    Obelisk,
}

/// A persistent risograph ink mark stamped onto the paper when the die settles on a face (1..=6).
#[derive(Clone, Copy, Debug)]
pub struct PaperMark {
    pub id: u64,
    pub pos_xz: Vec2,
    /// Die face value (1..=6).
    pub face: u8,
    /// Orientation in radians on the XZ plane (for Face 3 WindStream, matches flow direction).
    pub yaw: f32,
    /// Visual & gameplay scale boosted by carried stars or nourishment (1.0..~1.9).
    pub scale: f32,
    /// Age in seconds since creation.
    pub age: f32,
    /// Decaying 0..1 reactive highlight pulse (hit, echoed by tide, resonated).
    pub pulse: f32,
    /// 0..1 vermilion nourishment level (fed by nearby Face 1 Sun-Blooms or Face 6 Tides).
    pub bloom: f32,
    /// Cooldown timer for repeatable gameplay triggers (sun bounce, loom chime, wind swoosh).
    pub cooldown: f32,
    pub active: bool,
}

impl Default for PaperMark {
    fn default() -> Self {
        Self {
            id: 0,
            pos_xz: Vec2::ZERO,
            face: 0,
            yaw: 0.0,
            scale: 1.0,
            age: -1.0,
            pulse: 0.0,
            bloom: 0.0,
            cooldown: 0.0,
            active: false,
        }
    }
}

/// A sculpted 3D risograph world object rising from the paper.
#[derive(Clone, Copy, Debug)]
pub struct WorldProp {
    pub mark_id: u64,
    pub kind: PropKind,
    pub pos_xz: Vec2,
    pub yaw: f32,
    pub scale: f32,
    /// 0..1 smooth emergence animation out of the paper.
    pub rise: f32,
    /// Age in seconds for gentle sway/breathing.
    pub age: f32,
    /// Decaying 0..1 reactive pulse.
    pub pulse: f32,
    /// 0..1 vermilion bloom/charge level.
    pub bloom: f32,
    /// Collision cylinder radius (0.0 if decorative / non-colliding).
    pub solid_radius: f32,
    /// Collision cylinder height at full rise.
    pub solid_height: f32,
    /// Number of ricochet hits received (for Cairn & Obelisk charge chimes).
    pub hit_count: u8,
    /// Short per-prop ricochet cooldown so a single glancing touch doesn't fire twice.
    pub hit_cooldown: f32,
    /// Gentle sway impulse when struck or swept by a wave.
    pub sway: f32,
}

impl WorldProp {
    /// Builds the world transform matrix for rendering this 3D prop.
    pub fn model_matrix(&self, time: f32) -> Mat4 {
        let ease = ease_out_back(self.rise);
        let s = (self.scale * ease.max(0.01)).max(0.01);

        // Subtle organic paper-craft sway driven by breeze, age, and wave/hit impulse.
        let phase = self.pos_xz.x * 1.7 + self.pos_xz.y * 2.3;
        let idle_sway = match self.kind {
            PropKind::Blossom => 0.045,
            PropKind::Vane => 0.09,
            PropKind::Bollard => 0.012,
            PropKind::Cairn | PropKind::Obelisk => 0.006,
        };
        let sway_amp = idle_sway + self.sway * 0.14;
        let tilt_x = (time * 2.1 + phase).sin() * sway_amp;
        let tilt_z = (time * 1.6 + phase * 1.3).cos() * sway_amp * 0.7;

        // Rise from just beneath the paper surface so emergence feels tactile and printed.
        let y_offset = (1.0 - self.rise.clamp(0.0, 1.0)) * -0.22;

        let rot = Quat::from_rotation_y(self.yaw)
            * Quat::from_rotation_x(tilt_x)
            * Quat::from_rotation_z(tilt_z);
        let scale_vec = match self.kind {
            // Blossoms and pillars grow slightly taller as they bloom.
            PropKind::Blossom | PropKind::Cairn | PropKind::Obelisk => {
                Vec3::new(s, s * (1.0 + self.bloom * 0.12), s)
            }
            _ => Vec3::splat(s),
        };
        Mat4::from_scale_rotation_translation(
            scale_vec,
            rot,
            Vec3::new(self.pos_xz.x, y_offset, self.pos_xz.y),
        )
    }
}

/// A delicate cartographic ink thread etched on the paper linking a Face-4 Loom Shrine to a neighbor.
#[derive(Clone, Copy, Debug, Default)]
pub struct SurveyThread {
    pub owner_mark_id: u64,
    pub start_xz: Vec2,
    pub end_xz: Vec2,
    /// 0..1 drawing progress as the ink thread stitches across the page.
    pub progress: f32,
    pub pulse: f32,
    pub active: bool,
}

/// A massive double-plate risograph Ink Tide unleashed when rolling Face 6.
#[derive(Clone, Copy, Debug, Default)]
pub struct InkTide {
    pub origin_xz: Vec2,
    pub age: f32,
    pub prev_radius: f32,
    pub strength: f32,
    pub echo_count: u8,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StarBehavior {
    OrbitMark,
    OrbitDie,
    DiveToTarget,
}

/// A floating 3D origami star spawned by Face 5.
/// Orbits its Star-Chart until captured by a passing die, then orbits the die and amplifies the next settle!
#[derive(Clone, Copy, Debug)]
pub struct StarMote {
    pub mark_id: u64,
    pub behavior: StarBehavior,
    pub home_xz: Vec2,
    pub pos: Vec3,
    pub dive_target: Vec3,
    pub orbit_angle: f32,
    pub orbit_radius: f32,
    pub orbit_height: f32,
    pub orbit_speed: f32,
    pub spin: f32,
    pub age: f32,
    pub life: f32,
    pub pulse: f32,
    pub active: bool,
}

impl Default for StarMote {
    fn default() -> Self {
        Self {
            mark_id: 0,
            behavior: StarBehavior::OrbitMark,
            home_xz: Vec2::ZERO,
            pos: Vec3::ZERO,
            dive_target: Vec3::ZERO,
            orbit_angle: 0.0,
            orbit_radius: 1.0,
            orbit_height: 0.9,
            orbit_speed: 1.0,
            spin: 0.0,
            age: 0.0,
            life: 1.0,
            pulse: 0.0,
            active: false,
        }
    }
}

impl StarMote {
    pub fn model_matrix(&self) -> Mat4 {
        let appear = (self.age / 0.32).clamp(0.0, 1.0);
        let fade = self.life.clamp(0.0, 1.0);
        let s = (0.168 + self.pulse * 0.038) * ease_out_back(appear) * fade;
        let rot = Quat::from_rotation_y(self.spin)
            * Quat::from_rotation_x(self.spin * 0.55)
            * Quat::from_rotation_z(0.28 * (self.age * 2.1).sin());
        Mat4::from_scale_rotation_translation(Vec3::splat(s.max(0.005)), rot, self.pos)
    }
}

/// Complete diegetic world enriched by every roll of the die.
pub struct WorldState {
    pub marks: [PaperMark; MAX_MARKS],
    mark_cursor: usize,
    next_mark_id: u64,
    pub props: Vec<WorldProp>,
    pub threads: [SurveyThread; MAX_THREADS],
    thread_cursor: usize,
    pub tides: [InkTide; MAX_TIDES],
    tide_cursor: usize,
    pub stars: [StarMote; MAX_STARS],
    star_cursor: usize,
    /// Last settled face (1..=6, or 0 before first roll) used to tint the settle halo.
    pub last_settled_face: u8,
    /// Decaying 0..1 celebratory camera breath when a Grand Obelisk or supercharged roll lands.
    pub camera_awe: f32,
    /// Total settled rolls that have enriched the world.
    pub total_creations: u64,
    elapsed_time: f32,
    wind_audio_cooldown: f32,
}

impl WorldState {
    pub fn new() -> Self {
        Self {
            marks: [PaperMark::default(); MAX_MARKS],
            mark_cursor: 0,
            next_mark_id: 1,
            props: Vec::with_capacity(48),
            threads: [SurveyThread::default(); MAX_THREADS],
            thread_cursor: 0,
            tides: [InkTide::default(); MAX_TIDES],
            tide_cursor: 0,
            stars: [StarMote::default(); MAX_STARS],
            star_cursor: 0,
            last_settled_face: 0,
            camera_awe: 0.0,
            total_creations: 0,
            elapsed_time: 0.0,
            wind_audio_cooldown: 0.0,
        }
    }

    /// Number of floating origami stars currently orbiting the die, ready to amplify the next roll.
    pub fn carried_star_count(&self) -> usize {
        self.stars
            .iter()
            .filter(|s| s.active && s.behavior == StarBehavior::OrbitDie)
            .count()
    }

    /// Local landmark richness around a world XZ position (0..1), used for subtle camera breathing.
    pub fn local_richness(&self, pos_xz: Vec2) -> f32 {
        let mut score = 0.0_f32;
        for m in &self.marks {
            if !m.active {
                continue;
            }
            let d = m.pos_xz.distance(pos_xz);
            if d < 5.5 {
                score += (1.0 - d / 5.5) * 0.32;
            }
        }
        score.clamp(0.0, 1.0)
    }

    /// Invoked whenever the die finishes rolling and settles flat on `face` (1..=6).
    /// Stamps the paper, raises sculpted 3D risograph props, and triggers face-specific synergies!
    pub fn on_die_settled(
        &mut self,
        face: u8,
        die_pos: Vec3,
        yaw: f32,
        travel_dir: Vec2,
    ) -> Vec<WorldEvent> {
        let mut events = Vec::new();
        let pos_xz = Vec2::new(die_pos.x, die_pos.z);
        self.last_settled_face = face;
        self.total_creations += 1;

        // 1. Consume any carried origami stars orbiting the die to supercharge this creation!
        let mut amplified_stars = 0u8;
        let dive_target = Vec3::new(pos_xz.x, 0.35, pos_xz.y);
        for star in &mut self.stars {
            if star.active && star.behavior == StarBehavior::OrbitDie {
                star.behavior = StarBehavior::DiveToTarget;
                star.dive_target = dive_target;
                star.pulse = 1.0;
                amplified_stars = amplified_stars.saturating_add(1);
            }
        }

        // 2. Check if settling inside an existing Face-4 Loom Shrine for harmonic bonus.
        let mut in_loom_bonus = 0.0_f32;
        for m in &mut self.marks {
            if m.active && m.face == 4 && m.age > 0.4 && m.pos_xz.distance(pos_xz) < 1.55 {
                m.pulse = 1.0;
                in_loom_bonus = 0.14;
            }
        }

        let power = (1.0 + amplified_stars as f32 * 0.17 + in_loom_bonus).clamp(1.0, 1.9);
        if amplified_stars >= 2 {
            self.camera_awe = (self.camera_awe + 0.55).min(1.0);
        }

        // 3. Allocate a mark slot (cleanly pruning any props/threads tied to an evicted oldest slot).
        let mark_id = self.next_mark_id;
        self.next_mark_id += 1;
        let slot = self.mark_cursor;
        self.mark_cursor = (self.mark_cursor + 1) % MAX_MARKS;

        if self.marks[slot].active {
            let evicted_id = self.marks[slot].id;
            self.prune_mark_children(evicted_id);
        }

        // For Face 3 (Wind Stream), orient the mark along the die's actual rolling direction.
        let mark_yaw = if face == 3 {
            let flow = if travel_dir.length_squared() > 0.04 {
                travel_dir.normalize()
            } else {
                Vec2::new(yaw.cos(), -yaw.sin())
            };
            flow.y.atan2(flow.x)
        } else {
            yaw
        };

        self.marks[slot] = PaperMark {
            id: mark_id,
            pos_xz,
            face,
            yaw: mark_yaw,
            scale: power,
            age: 0.0,
            pulse: 1.0,
            bloom: if face == 1 { 0.85 } else { 0.0 },
            cooldown: 0.8,
            active: true,
        };

        let mut nourished_count = 0u8;

        match face {
            // === FACE 1: VERMILION SUN-BLOOM ===
            // Stamps a springy vermilion sun-seal, sprouts a 3D origami lotus blossom,
            // and nourishes/blooms all nearby landmarks in a warm radial aura!
            1 => {
                let bloom_spot = self.find_clear_spot(pos_xz, yaw + 0.55, 1.18, 0.55);
                self.props.push(WorldProp {
                    mark_id,
                    kind: PropKind::Blossom,
                    pos_xz: bloom_spot,
                    yaw: yaw + 0.3,
                    scale: 0.92 * power.sqrt(),
                    rise: 0.0,
                    age: 0.0,
                    pulse: 1.0,
                    bloom: 1.0,
                    solid_radius: 0.0,
                    solid_height: 0.0,
                    hit_count: 0,
                    hit_cooldown: 0.0,
                    sway: 0.65,
                });

                // Supercharged Ace sprouts a delicate companion bud on the opposite shoulder.
                if amplified_stars >= 2 {
                    let bud_spot =
                        self.find_clear_spot(pos_xz, yaw + std::f32::consts::PI + 0.35, 1.12, 0.50);
                    self.props.push(WorldProp {
                        mark_id,
                        kind: PropKind::Blossom,
                        pos_xz: bud_spot,
                        yaw: yaw - 0.8,
                        scale: 0.68 * power.sqrt(),
                        rise: 0.0,
                        age: 0.0,
                        pulse: 1.0,
                        bloom: 1.0,
                        solid_radius: 0.0,
                        solid_height: 0.0,
                        hit_count: 0,
                        hit_cooldown: 0.0,
                        sway: 0.8,
                    });
                }

                // Warm vermilion nourishment aura blooms all nearby existing marks & props!
                let aura_radius = 4.2 * power.sqrt();
                for m in &mut self.marks {
                    if m.active && m.id != mark_id && m.pos_xz.distance(pos_xz) <= aura_radius {
                        m.bloom = (m.bloom + 0.55).min(1.0);
                        m.pulse = 1.0;
                        m.scale = (m.scale + 0.07).min(1.9);
                        nourished_count = nourished_count.saturating_add(1);
                    }
                }
                for p in &mut self.props {
                    if p.mark_id != mark_id && p.pos_xz.distance(pos_xz) <= aura_radius {
                        p.bloom = (p.bloom + 0.55).min(1.0);
                        p.pulse = 1.0;
                        p.sway = (p.sway + 0.5).min(1.0);
                    }
                }
            }

            // === FACE 2: TWIN CAIRN MONOLITHS ===
            // Raises two physical 3D standing stones along the 2-pip diagonal axis.
            // Future rolls can physically carom/ricochet off them!
            2 => {
                let diag = yaw + std::f32::consts::FRAC_PI_4;
                for side in [0.0_f32, std::f32::consts::PI] {
                    let spot = self.find_clear_spot(pos_xz, diag + side, 1.24, 0.72);
                    let prop_scale = (0.88 + 0.28 * (power - 1.0)).clamp(0.85, 1.25);
                    self.props.push(WorldProp {
                        mark_id,
                        kind: PropKind::Cairn,
                        pos_xz: spot,
                        yaw: diag + side + 0.35,
                        scale: prop_scale,
                        rise: 0.0,
                        age: 0.0,
                        pulse: 1.0,
                        bloom: if amplified_stars > 0 { 0.45 } else { 0.0 },
                        solid_radius: 0.26 * prop_scale,
                        solid_height: 0.86 * prop_scale,
                        hit_count: 0,
                        hit_cooldown: 0.0,
                        sway: 0.35,
                    });
                }
            }

            // === FACE 3: WIND CURRENT RIBBONS ===
            // Etches a directional 3-ribbon cobalt breeze current + fluttering origami wind vanes.
            // Carries and curves the die when rolling through it!
            3 => {
                let flow = Vec2::new(mark_yaw.cos(), mark_yaw.sin());
                let perp = Vec2::new(-flow.y, flow.x);
                let offsets = [flow * 1.15 + perp * 0.96, flow * 2.15 - perp * 0.96];
                for (i, off) in offsets.iter().enumerate() {
                    let desired = pos_xz + *off;
                    let spot = if self.is_spot_clear(desired, pos_xz, 0.52) {
                        desired
                    } else {
                        self.find_clear_spot(
                            pos_xz,
                            mark_yaw + if i == 0 { 0.9 } else { -0.9 },
                            1.35,
                            0.52,
                        )
                    };
                    self.props.push(WorldProp {
                        mark_id,
                        kind: PropKind::Vane,
                        pos_xz: spot,
                        yaw: -mark_yaw,
                        scale: 0.88 * power.sqrt(),
                        rise: 0.0,
                        age: 0.0,
                        pulse: 1.0,
                        bloom: if amplified_stars > 0 { 0.35 } else { 0.0 },
                        solid_radius: 0.0,
                        solid_height: 0.0,
                        hit_count: 0,
                        hit_cooldown: 0.0,
                        sway: 1.0,
                    });
                }

                // Breeze gently nudges nearby free stars along the current.
                for s in &mut self.stars {
                    if s.active
                        && s.behavior == StarBehavior::OrbitMark
                        && s.home_xz.distance(pos_xz) < 4.5
                    {
                        s.home_xz += flow * 0.65;
                        s.pulse = 1.0;
                    }
                }
            }

            // === FACE 4: LOOM SANCTUARY & CARTOGRAPHIC THREADS ===
            // Frames the landing spot with 4 printmaker corner lanterns & crop-marks,
            // and stitches dotted cobalt survey lines to the nearest landmarks!
            4 => {
                let corner_r = 1.32;
                for i in 0..4 {
                    let ang = yaw
                        + std::f32::consts::FRAC_PI_4
                        + (i as f32) * std::f32::consts::FRAC_PI_2;
                    let desired = pos_xz + Vec2::new(ang.cos(), -ang.sin()) * corner_r;
                    let spot = if self.is_spot_clear(desired, pos_xz, 0.44) {
                        desired
                    } else {
                        self.find_clear_spot(pos_xz, ang, corner_r + 0.12, 0.44)
                    };
                    self.props.push(WorldProp {
                        mark_id,
                        kind: PropKind::Bollard,
                        pos_xz: spot,
                        yaw,
                        scale: 0.86 * power.sqrt(),
                        rise: 0.0,
                        age: 0.0,
                        pulse: 1.0,
                        bloom: if amplified_stars > 0 { 0.5 } else { 0.15 },
                        solid_radius: 0.0,
                        solid_height: 0.0,
                        hit_count: 0,
                        hit_cooldown: 0.0,
                        sway: 0.25,
                    });
                }

                // Stitch cartographic survey threads to up to 3 nearest existing landmarks!
                let mut candidates: Vec<(f32, usize)> = self
                    .marks
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| m.active && m.id != mark_id)
                    .map(|(idx, m)| (m.pos_xz.distance(pos_xz), idx))
                    .filter(|&(d, _)| d > 0.65 && d < 9.5)
                    .collect();
                candidates.sort_by(|a, b| a.0.total_cmp(&b.0));

                for &(_, idx) in candidates.iter().take(3) {
                    let target_xz = self.marks[idx].pos_xz;
                    self.marks[idx].pulse = 0.9;
                    let t_slot = self.thread_cursor;
                    self.thread_cursor = (self.thread_cursor + 1) % MAX_THREADS;
                    self.threads[t_slot] = SurveyThread {
                        owner_mark_id: mark_id,
                        start_xz: pos_xz,
                        end_xz: target_xz,
                        progress: 0.0,
                        pulse: 1.0,
                        active: true,
                    };
                }
            }

            // === FACE 5: ORIGAMI STAR-CHART & ORBITING STARS ===
            // Etches a 5-point celestial chart and releases 5 floating 3D origami stars
            // that the die can sweep up into its orbit to supercharge future rolls!
            5 => {
                for i in 0..5 {
                    let slot = self.alloc_star_slot();
                    let angle = yaw + (i as f32) * (std::f32::consts::TAU / 5.0);
                    let radius = 0.96 + (i % 2) as f32 * 0.24;
                    let height = 0.72 + (i as f32) * 0.11;
                    let start_pos = Vec3::new(
                        pos_xz.x + angle.cos() * 0.35,
                        0.30,
                        pos_xz.y + angle.sin() * 0.35,
                    );
                    self.stars[slot] = StarMote {
                        mark_id,
                        behavior: StarBehavior::OrbitMark,
                        home_xz: pos_xz,
                        pos: start_pos,
                        dive_target: Vec3::ZERO,
                        orbit_angle: angle,
                        orbit_radius: radius * power.sqrt().min(1.25),
                        orbit_height: height,
                        orbit_speed: 0.85 + (i % 3) as f32 * 0.18,
                        spin: angle * 1.7,
                        age: 0.0,
                        life: 1.0,
                        pulse: 1.0,
                        active: true,
                    };
                }
            }

            // === FACE 6: GRAND STEPPED OBELISK & DOUBLE-PLATE INK TIDE ===
            // Raises a monumental 3-tiered risograph obelisk and sends a sweeping Ink Tide
            // across the world that awakens and harmonizes every creation it touches!
            6 => {
                let obelisk_spot = self.find_clear_spot(pos_xz, yaw - 0.75, 1.42, 0.82);
                let prop_scale = (0.94 + 0.32 * (power - 1.0)).clamp(0.92, 1.38);
                self.props.push(WorldProp {
                    mark_id,
                    kind: PropKind::Obelisk,
                    pos_xz: obelisk_spot,
                    yaw,
                    scale: prop_scale,
                    rise: 0.0,
                    age: 0.0,
                    pulse: 1.0,
                    bloom: 0.65,
                    solid_radius: 0.35 * prop_scale,
                    solid_height: 1.32 * prop_scale,
                    hit_count: 0,
                    hit_cooldown: 0.0,
                    sway: 0.4,
                });

                let tide_slot = self.tide_cursor;
                self.tide_cursor = (self.tide_cursor + 1) % MAX_TIDES;
                self.tides[tide_slot] = InkTide {
                    origin_xz: pos_xz,
                    age: 0.0,
                    prev_radius: 0.0,
                    strength: (1.0 + 0.25 * (power - 1.0)).clamp(1.0, 1.45),
                    echo_count: 0,
                    active: true,
                };
                self.camera_awe = 1.0;
            }

            _ => {}
        }

        events.push(WorldEvent::FaceSettled {
            face,
            amplified_stars,
            nourished_count,
        });
        events
    }

    /// Advances world animations, expanding tides, floating origami stars, and reactive pulses.
    /// Also checks tabletop wave crests washing over landmarks for tactile visual feedback.
    pub fn update(
        &mut self,
        dt: f32,
        die_pos: Vec3,
        die_is_resting: bool,
        die_speed: f32,
        table_waves: &[(Vec2, f32, bool)],
    ) -> Vec<WorldEvent> {
        let dt = dt.clamp(0.0, 0.05);
        self.elapsed_time += dt;
        let mut events = Vec::new();
        let die_xz = Vec2::new(die_pos.x, die_pos.z);

        self.camera_awe *= (-1.15 * dt).exp();
        if self.camera_awe < 0.004 {
            self.camera_awe = 0.0;
        }
        self.wind_audio_cooldown = (self.wind_audio_cooldown - dt).max(0.0);

        // 1. Age & decay paper marks.
        for m in &mut self.marks {
            if !m.active {
                continue;
            }
            m.age += dt;
            m.pulse *= (-2.4 * dt).exp();
            if m.pulse < 0.003 {
                m.pulse = 0.0;
            }
            m.cooldown = (m.cooldown - dt).max(0.0);

            // Loom shrine resonance when a moving die crosses through its courtyard.
            if m.face == 4
                && !die_is_resting
                && die_speed > 0.8
                && m.age > 0.7
                && m.cooldown <= 0.0
                && m.pos_xz.distance(die_xz) < 1.25
                && die_pos.y < 1.8
            {
                m.pulse = 1.0;
                m.cooldown = 1.8;
                let mut conn = 0u8;
                for t in &mut self.threads {
                    if t.active && t.owner_mark_id == m.id {
                        t.pulse = 1.0;
                        conn = conn.saturating_add(1);
                    }
                }
                events.push(WorldEvent::LoomResonance { connections: conn });
            }
        }

        // 2. Animate 3D sculpted props.
        for p in &mut self.props {
            p.age += dt;
            p.rise = (p.rise + dt * 2.15).min(1.0);
            p.pulse *= (-2.6 * dt).exp();
            if p.pulse < 0.003 {
                p.pulse = 0.0;
            }
            p.sway *= (-3.8 * dt).exp();
            if p.sway < 0.003 {
                p.sway = 0.0;
            }
            p.hit_cooldown = (p.hit_cooldown - dt).max(0.0);
        }

        // 3. Animate cartographic Loom survey threads.
        for t in &mut self.threads {
            if !t.active {
                continue;
            }
            t.progress = (t.progress + dt * 1.45).min(1.0);
            t.pulse *= (-2.2 * dt).exp();
            if t.pulse < 0.003 {
                t.pulse = 0.0;
            }
        }

        // 4. React gently when player tabletop tap-waves sweep past props & marks.
        for &(origin_xz, age, active) in table_waves {
            if !active || age < 0.0 {
                continue;
            }
            let r_now = age * TABLE_WAVE_SPEED;
            let r_prev = ((age - dt).max(0.0)) * TABLE_WAVE_SPEED;
            for p in &mut self.props {
                let d = p.pos_xz.distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    p.sway = (p.sway + 0.55).min(1.0);
                    p.pulse = p.pulse.max(0.45);
                }
            }
        }

        // 5. Advance Face-6 Grand Ink Tides and cascade echoes across every creation they reach!
        for tide in &mut self.tides {
            if !tide.active {
                continue;
            }
            tide.age += dt;
            let cur_r = tide.age * GRAND_TIDE_SPEED;
            let prev_r = tide.prev_radius;
            tide.prev_radius = cur_r;

            for m in &mut self.marks {
                if !m.active || m.age < 0.25 {
                    continue;
                }
                let d = m.pos_xz.distance(tide.origin_xz);
                if d > prev_r && d <= cur_r {
                    m.pulse = 1.0;
                    m.bloom = (m.bloom + 0.24).min(1.0);
                    if tide.echo_count < 8 {
                        tide.echo_count += 1;
                        events.push(WorldEvent::TideEcho {
                            step: tide.echo_count,
                        });
                    }
                }
            }
            for p in &mut self.props {
                if p.age < 0.25 {
                    continue;
                }
                let d = p.pos_xz.distance(tide.origin_xz);
                if d > prev_r && d <= cur_r {
                    p.pulse = 1.0;
                    p.bloom = (p.bloom + 0.24).min(1.0);
                    p.sway = 1.0;
                }
            }
            for t in &mut self.threads {
                if !t.active {
                    continue;
                }
                let mid = (t.start_xz + t.end_xz) * 0.5;
                let d = mid.distance(tide.origin_xz);
                if d > prev_r && d <= cur_r {
                    t.pulse = 1.0;
                }
            }

            if tide.age > GRAND_TIDE_MAX_AGE {
                tide.active = false;
            }
        }

        // 6. Update floating 3D Origami Stars (orbit chart, capture into die orbit, or dive on settle).
        let mut carried_count = self.carried_star_count();
        let mut carried_slot = 0usize;
        let carried_total = carried_count.max(1) as f32;
        for star in &mut self.stars {
            if !star.active {
                continue;
            }
            star.age += dt;
            star.spin += dt * 1.9;
            star.pulse *= (-3.2 * dt).exp();

            match star.behavior {
                StarBehavior::OrbitMark => {
                    star.orbit_angle += dt * star.orbit_speed;
                    let bob = (star.age * 2.4 + star.orbit_angle).sin() * 0.08;
                    let desired = Vec3::new(
                        star.home_xz.x + star.orbit_angle.cos() * star.orbit_radius,
                        star.orbit_height + bob,
                        star.home_xz.y + star.orbit_angle.sin() * star.orbit_radius,
                    );
                    star.pos = star.pos.lerp(desired, (4.8 * dt).min(1.0));

                    // Capture into die's personal constellation when the die rolls/leaps nearby!
                    if !die_is_resting
                        && star.age > 0.55
                        && carried_count < MAX_CARRIED_STARS
                        && star.pos.distance(die_pos) < 1.55
                    {
                        star.behavior = StarBehavior::OrbitDie;
                        star.pulse = 1.0;
                        star.orbit_speed = 1.85;
                        carried_count += 1;
                        events.push(WorldEvent::StarCaptured {
                            carried_count: carried_count as u8,
                        });
                    }
                }
                StarBehavior::OrbitDie => {
                    // Keep carried stars evenly spaced in a clean, non-overlapping constellation around the die.
                    star.orbit_angle += dt * 1.85;
                    let base_angle = self.elapsed_time * 1.85;
                    let ring_phase = base_angle
                        + (carried_slot as f32) * (std::f32::consts::TAU / carried_total);
                    let r = 0.92 + (carried_slot % 2) as f32 * 0.14;
                    let h = 0.56 + (ring_phase * 1.5).sin() * 0.16 + (carried_slot as f32) * 0.05;
                    let desired = Vec3::new(
                        die_pos.x + ring_phase.cos() * r,
                        (die_pos.y + h).max(0.45),
                        die_pos.z + ring_phase.sin() * r,
                    );
                    star.pos = star.pos.lerp(desired, (7.5 * dt).min(1.0));
                    carried_slot += 1;
                }
                StarBehavior::DiveToTarget => {
                    star.pos = star.pos.lerp(star.dive_target, (11.0 * dt).min(1.0));
                    star.life -= dt * 2.8;
                    if star.life <= 0.0 {
                        star.active = false;
                    }
                }
            }
        }

        events
    }

    /// Evaluates physical obstacle collisions (Face-2 Cairns & Face-6 Obelisks) inside a physics substep.
    /// Mutates die position, velocity, and angular velocity directly for responsive ricochets.
    pub fn resolve_prop_collisions(
        &mut self,
        die_pos: &mut Vec3,
        die_vel: &mut Vec3,
        die_ang_vel: &mut Vec3,
        out_events: &mut Vec<WorldEvent>,
    ) {
        let die_r = DIE_HALF_SIZE * 1.02;

        for prop in &mut self.props {
            if prop.solid_radius <= 0.0 || prop.rise < 0.30 {
                continue;
            }
            let effective_h = prop.solid_height * prop.rise;
            if die_pos.y - DIE_HALF_SIZE > effective_h {
                continue;
            }

            let delta_xz = Vec2::new(die_pos.x - prop.pos_xz.x, die_pos.z - prop.pos_xz.y);
            let dist_sq = delta_xz.length_squared();
            let min_dist = die_r + prop.solid_radius;
            if dist_sq >= min_dist * min_dist {
                continue;
            }

            let (normal_xz, dist) = if dist_sq > 1e-6 {
                let d = dist_sq.sqrt();
                (delta_xz / d, d)
            } else {
                (Vec2::X, 0.0)
            };

            // Separate cleanly so the die never penetrates a cairn or obelisk.
            let overlap = min_dist - dist;
            die_pos.x += normal_xz.x * overlap;
            die_pos.z += normal_xz.y * overlap;

            let vel_xz = Vec2::new(die_vel.x, die_vel.z);
            let vn = vel_xz.dot(normal_xz);
            if vn < 0.0 {
                let impact_speed = -vn;
                let restitution = 0.72;
                let j_n = -(1.0 + restitution) * vn;
                die_vel.x += normal_xz.x * j_n;
                die_vel.z += normal_xz.y * j_n;

                // Crisp pinball-like spin & tiny lively lift on strong caroms.
                if impact_speed > 0.75 {
                    let lift = (impact_speed * 0.24).clamp(0.35, 2.2);
                    die_vel.y = die_vel.y.max(lift);

                    let tangent = Vec2::new(-normal_xz.y, normal_xz.x);
                    let vt = vel_xz.dot(tangent);
                    let spin_yaw = (vt * 1.4).clamp(-12.0, 12.0);
                    let roll_axis = Vec3::new(-normal_xz.y, 0.0, normal_xz.x);
                    *die_ang_vel +=
                        Vec3::new(0.0, spin_yaw, 0.0) + roll_axis * (impact_speed * 1.15);

                    if prop.hit_cooldown <= 0.0 {
                        prop.hit_cooldown = 0.14;
                        prop.hit_count = prop.hit_count.saturating_add(1).min(8);
                        prop.pulse = 1.0;
                        prop.bloom = (prop.bloom + 0.34).min(1.0);
                        prop.sway = 1.0;

                        let intensity = ((impact_speed - 0.5) / 6.5).clamp(0.18, 1.0);
                        let contact_pt = Vec3::new(
                            prop.pos_xz.x + normal_xz.x * prop.solid_radius,
                            die_pos.y.min(effective_h),
                            prop.pos_xz.y + normal_xz.y * prop.solid_radius,
                        );
                        out_events.push(WorldEvent::CairnRicochet {
                            position: contact_pt,
                            intensity,
                            charge_level: prop.hit_count,
                        });
                    }
                }
            }
        }
    }

    /// Applies Face-3 Wind Stream aerodynamic forces to a moving die inside a substep.
    pub fn apply_wind_forces(
        &mut self,
        sub_dt: f32,
        die_pos: Vec3,
        die_vel: &mut Vec3,
        die_ang_vel: &mut Vec3,
        out_events: &mut Vec<WorldEvent>,
    ) {
        if die_pos.y > 2.9 {
            return;
        }
        let die_xz = Vec2::new(die_pos.x, die_pos.z);

        for m in &mut self.marks {
            if !m.active || m.face != 3 || m.age < 0.45 {
                continue;
            }
            let flow = Vec2::new(m.yaw.cos(), m.yaw.sin());
            let perp = Vec2::new(-flow.y, flow.x);
            let rel = die_xz - m.pos_xz;
            let along = rel.dot(flow);
            let across = rel.dot(perp);

            let stream_len = 3.5 * m.scale.sqrt().min(1.3);
            let half_w = 1.05;
            if along < -0.85 || along > stream_len || across.abs() > half_w {
                continue;
            }

            // Smooth spatial envelope so entry/exit feels silky.
            let lat_env = (1.0 - (across.abs() / half_w).powi(2)).max(0.0);
            let end_taper = if along > stream_len - 0.85 {
                ((stream_len - along) / 0.85).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let height_env = (1.0 - ((die_pos.y - DIE_HALF_SIZE).max(0.0) / 2.4)).clamp(0.25, 1.0);
            let strength = lat_env * end_taper * height_env * m.scale.sqrt();

            // Push along wind stream + gentle centering pull + playful rolling torque.
            let accel = 10.5 * strength;
            die_vel.x += (flow.x * accel - perp.x * across * 2.4 * strength) * sub_dt;
            die_vel.z += (flow.y * accel - perp.y * across * 2.4 * strength) * sub_dt;
            if die_vel.y < 1.8 {
                die_vel.y += 2.6 * strength * sub_dt;
            }

            let roll_axis = Vec3::new(-flow.y, 0.0, flow.x);
            *die_ang_vel += roll_axis * (6.2 * strength * sub_dt);

            m.pulse = m.pulse.max(0.62 * strength);
            if self.wind_audio_cooldown <= 0.0 && strength > 0.35 {
                self.wind_audio_cooldown = 0.65;
                out_events.push(WorldEvent::WindGust {
                    intensity: strength.clamp(0.25, 1.0),
                });
            }
        }
    }

    /// Checks whether a ground impact landed on a mature Face-1 Vermilion Sun-Bloom pad.
    /// If so, launches a buoyant trampoline hop!
    pub fn try_sun_bounce(
        &mut self,
        impact_pos: Vec3,
        impact_intensity: f32,
        die_vel: &mut Vec3,
        die_ang_vel: &mut Vec3,
    ) -> Option<WorldEvent> {
        if impact_intensity < 0.16 {
            return None;
        }
        let hit_xz = Vec2::new(impact_pos.x, impact_pos.z);

        for m in &mut self.marks {
            if !m.active || m.face != 1 || m.age < 0.65 || m.cooldown > 0.0 {
                continue;
            }
            let pad_r = 1.08 * m.scale.sqrt().min(1.3);
            if m.pos_xz.distance(hit_xz) <= pad_r {
                m.cooldown = 1.15;
                m.pulse = 1.0;

                let boost_y = (5.9 + 1.4 * impact_intensity + 0.9 * (m.scale - 1.0)).min(8.6);
                die_vel.y = die_vel.y.max(boost_y);
                // Preserve lively forward momentum with a joyful spin twist.
                die_vel.x *= 1.12;
                die_vel.z *= 1.12;
                die_ang_vel.y += 4.2;

                // Sway nearby blossom prop on this mark!
                let mid = m.id;
                for p in &mut self.props {
                    if p.mark_id == mid {
                        p.sway = 1.0;
                        p.pulse = 1.0;
                    }
                }

                return Some(WorldEvent::SunBounce {
                    position: impact_pos,
                    intensity: (0.45 + impact_intensity * 0.55).clamp(0.4, 1.0),
                });
            }
        }
        None
    }

    fn prune_mark_children(&mut self, evicted_id: u64) {
        self.props.retain(|p| p.mark_id != evicted_id);
        for t in &mut self.threads {
            if t.active && t.owner_mark_id == evicted_id {
                t.active = false;
            }
        }
        for s in &mut self.stars {
            if s.active && s.mark_id == evicted_id && s.behavior == StarBehavior::OrbitMark {
                s.active = false;
            }
        }
    }

    fn alloc_star_slot(&mut self) -> usize {
        // Prefer an inactive slot first, then recycle an oldest non-carried star so we never steal
        // a star currently orbiting the die.
        for i in 0..MAX_STARS {
            let idx = (self.star_cursor + i) % MAX_STARS;
            if !self.stars[idx].active {
                self.star_cursor = (idx + 1) % MAX_STARS;
                return idx;
            }
        }
        for i in 0..MAX_STARS {
            let idx = (self.star_cursor + i) % MAX_STARS;
            if self.stars[idx].behavior != StarBehavior::OrbitDie {
                self.star_cursor = (idx + 1) % MAX_STARS;
                return idx;
            }
        }
        let idx = self.star_cursor;
        self.star_cursor = (idx + 1) % MAX_STARS;
        idx
    }

    fn is_spot_clear(&self, spot: Vec2, die_xz: Vec2, min_prop_sep: f32) -> bool {
        if spot.distance(die_xz) < 1.04 {
            return false;
        }
        for p in &self.props {
            if p.pos_xz.distance(spot) < min_prop_sep {
                return false;
            }
        }
        true
    }

    fn find_clear_spot(
        &self,
        center: Vec2,
        preferred_angle: f32,
        radius: f32,
        min_prop_sep: f32,
    ) -> Vec2 {
        // Search symmetrically around the preferred angle, expanding slightly if crowded.
        let angle_offsets = [0.0, 0.35, -0.35, 0.75, -0.75, 1.25, -1.25, 1.9, -1.9, 2.6];
        for r_scale in [1.0_f32, 1.22, 1.48] {
            let r = radius * r_scale;
            for &da in &angle_offsets {
                let a = preferred_angle + da;
                let candidate = center + Vec2::new(a.cos(), -a.sin()) * r;
                if self.is_spot_clear(candidate, center, min_prop_sep) {
                    return candidate;
                }
            }
        }
        center + Vec2::new(preferred_angle.cos(), -preferred_angle.sin()) * (radius * 1.45)
    }
}

impl Default for WorldState {
    fn default() -> Self {
        Self::new()
    }
}

fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_faces_create_distinct_world_elements() {
        let mut world = WorldState::new();

        // Face 1: Sun-Bloom + blossom prop
        world.on_die_settled(1, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);
        assert!(world.marks.iter().any(|m| m.active && m.face == 1));
        assert!(world.props.iter().any(|p| p.kind == PropKind::Blossom));

        // Face 2: Twin Cairns (2 physical colliding pillars)
        world.on_die_settled(2, Vec3::new(3.0, 0.5, 0.0), 0.0, Vec2::X);
        let cairns: Vec<_> = world
            .props
            .iter()
            .filter(|p| p.kind == PropKind::Cairn)
            .collect();
        assert_eq!(cairns.len(), 2);
        assert!(cairns.iter().all(|c| c.solid_radius > 0.2));

        // Face 3: Wind Stream + 2 vanes
        world.on_die_settled(3, Vec3::new(6.0, 0.5, 0.0), 0.0, Vec2::new(1.0, 0.0));
        assert_eq!(
            world
                .props
                .iter()
                .filter(|p| p.kind == PropKind::Vane)
                .count(),
            2
        );

        // Face 4: Loom Shrine + 4 bollards + cartographic threads to nearby landmarks
        world.on_die_settled(4, Vec3::new(3.0, 0.5, 3.0), 0.0, Vec2::X);
        assert_eq!(
            world
                .props
                .iter()
                .filter(|p| p.kind == PropKind::Bollard)
                .count(),
            4
        );
        assert!(
            world.threads.iter().filter(|t| t.active).count() >= 2,
            "Loom should weave survey threads to nearby landmarks"
        );

        // Face 5: Star-Chart + 5 orbiting stars
        world.on_die_settled(5, Vec3::new(-3.0, 0.5, 0.0), 0.0, Vec2::X);
        assert_eq!(world.stars.iter().filter(|s| s.active).count(), 5);

        // Face 6: Grand Obelisk + expanding Ink Tide
        world.on_die_settled(6, Vec3::new(0.0, 0.5, -3.0), 0.0, Vec2::X);
        assert_eq!(
            world
                .props
                .iter()
                .filter(|p| p.kind == PropKind::Obelisk)
                .count(),
            1
        );
        assert!(world.tides.iter().any(|t| t.active));
    }

    #[test]
    fn star_capture_amplifies_next_settled_creation() {
        let mut world = WorldState::new();
        world.on_die_settled(5, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);

        // Let stars emerge past capture grace age (> 0.55s).
        for _ in 0..45 {
            world.update(1.0 / 60.0, Vec3::new(10.0, 0.5, 10.0), true, 0.0, &[]);
        }

        // Sweep the moving die right through the star-chart.
        let mut captured = 0;
        for _ in 0..20 {
            let evs = world.update(1.0 / 60.0, Vec3::new(0.5, 0.8, 0.2), false, 3.5, &[]);
            for e in evs {
                if matches!(e, WorldEvent::StarCaptured { .. }) {
                    captured += 1;
                }
            }
        }
        assert!(captured >= 2, "moving die should sweep up orbiting stars");
        assert_eq!(world.carried_star_count(), captured);

        // Now settle on Face 1: carried stars dive into the creation and amplify its scale!
        let evs = world.on_die_settled(1, Vec3::new(4.0, 0.5, 0.0), 0.0, Vec2::X);
        assert_eq!(world.carried_star_count(), 0);
        let settled_amp = evs.iter().find_map(|e| match *e {
            WorldEvent::FaceSettled {
                amplified_stars, ..
            } => Some(amplified_stars),
            _ => None,
        });
        assert_eq!(settled_amp, Some(captured as u8));

        let newest_mark = world
            .marks
            .iter()
            .find(|m| m.active && m.face == 1)
            .expect("face 1 mark");
        assert!(
            newest_mark.scale > 1.25,
            "carried stars should amplify scale"
        );
    }

    #[test]
    fn sun_bloom_nourishes_neighbors_and_bounces_returning_die() {
        let mut world = WorldState::new();
        world.on_die_settled(2, Vec3::new(1.5, 0.5, 0.0), 0.0, Vec2::X);

        // Roll Face 1 nearby -> nourishes Face 2 cairns!
        let evs = world.on_die_settled(1, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);
        let nourished = evs.iter().find_map(|e| match *e {
            WorldEvent::FaceSettled {
                nourished_count, ..
            } => Some(nourished_count),
            _ => None,
        });
        assert_eq!(nourished, Some(1));

        // Mature the sun-bloom pad past cooldown & grace period.
        for _ in 0..60 {
            world.update(1.0 / 60.0, Vec3::new(5.0, 0.5, 5.0), true, 0.0, &[]);
        }

        let mut vel = Vec3::new(1.0, 0.5, 0.0);
        let mut ang = Vec3::ZERO;
        let bounce = world.try_sun_bounce(Vec3::new(0.1, 0.0, 0.1), 0.6, &mut vel, &mut ang);
        assert!(matches!(bounce, Some(WorldEvent::SunBounce { .. })));
        assert!(vel.y > 5.5, "sun pad should launch die upward");
    }

    #[test]
    fn cairn_physically_deflects_incoming_die() {
        let mut world = WorldState::new();
        world.on_die_settled(2, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);

        // Fully rise the cairns.
        for _ in 0..45 {
            world.update(1.0 / 60.0, Vec3::new(5.0, 0.5, 5.0), true, 0.0, &[]);
        }
        let cairn_xz = world.props[0].pos_xz;

        let mut die_pos = Vec3::new(cairn_xz.x - 0.65, 0.5, cairn_xz.y);
        let mut die_vel = Vec3::new(4.0, 0.0, 0.0);
        let mut die_ang = Vec3::ZERO;
        let mut evs = Vec::new();

        world.resolve_prop_collisions(&mut die_pos, &mut die_vel, &mut die_ang, &mut evs);
        assert!(die_vel.x < -1.0, "cairn should reflect die velocity");
        assert!(evs
            .iter()
            .any(|e| matches!(e, WorldEvent::CairnRicochet { .. })));
    }

    #[test]
    fn grand_tide_echoes_existing_landmarks() {
        let mut world = WorldState::new();
        world.on_die_settled(1, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);
        world.on_die_settled(2, Vec3::new(2.5, 0.5, 0.0), 0.0, Vec2::X);
        for _ in 0..20 {
            world.update(1.0 / 60.0, Vec3::new(5.0, 0.5, 0.0), true, 0.0, &[]);
        }
        world.on_die_settled(6, Vec3::new(5.0, 0.5, 0.0), 0.0, Vec2::X);

        let mut echoes = 0;
        for _ in 0..120 {
            let evs = world.update(1.0 / 60.0, Vec3::new(5.0, 0.5, 0.0), true, 0.0, &[]);
            for e in evs {
                if matches!(e, WorldEvent::TideEcho { .. }) {
                    echoes += 1;
                }
            }
        }
        assert!(
            echoes >= 2,
            "grand ink tide should echo across existing landmarks, got {echoes}"
        );
    }
}
