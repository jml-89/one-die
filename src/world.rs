use glam::{Mat4, Quat, Vec2, Vec3};

use crate::physics::TABLE_WAVE_SPEED;

/// Depth of the sunken pond floor below the `y = 0` glass pane.
pub const POND_BED_Y: f32 = -2.4;
/// Vertical placement of the translucent glass pane just beneath the die's `y = 0` resting contact.
pub const GLASS_PANE_Y: f32 = -0.002;
/// Vertical placement of floating lily pads just beneath the underside of the glass.
pub const LILY_PAD_Y: f32 = -0.14;

pub const MAX_CREATURES: usize = 36;
pub const MAX_PELLETS: usize = 24;
pub const MAX_HABITATS: usize = 16;
pub const MAX_BUBBLES: usize = 40;
pub const MAX_POND_RIPPLES: usize = 12;

/// Expansion speed of a Face-6 Grand Pond Call Wave in world units per second.
pub const POND_CALL_SPEED: f32 = 4.0;
pub const POND_CALL_MAX_AGE: f32 = 2.9;

/// Pond ecosystem events emitted for audio and tactile feedback.
#[derive(Clone, Copy, Debug)]
pub enum WorldEvent {
    FaceSettled { face: u8, spawned_count: u8 },
    FoodEaten { kind: CreatureKind, meals_eaten: u8 },
    CreatureStartled { count: u8 },
    PondCallEcho { step: u8 },
}

/// Species living beneath the glass pane in the mystery pond.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatureKind {
    /// Face 2: Graceful calico Koi swimmer.
    Koi,
    /// Face 3: Zippy schooling minnow / tadpole.
    Minnow,
    /// Face 5: Plump paddling pond turtle.
    Turtle,
    /// Face 6: Giant whiskered royal carp rising from the deep.
    Leviathan,
}

/// Current behavioral mood of a pond creature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatureMood {
    Cruise,
    Curious,
    Feeding,
    Startled,
    HappyWiggle,
}

/// A living 3D creature swimming in the mystery pond beneath the glass pane.
#[derive(Clone, Copy, Debug)]
pub struct PondCreature {
    pub id: u64,
    pub kind: CreatureKind,
    pub mood: CreatureMood,
    pub pos: Vec3,
    pub vel: Vec3,
    /// Heading yaw in radians (`0` = `+X`, world forward = `(cos h, 0, -sin h)`).
    pub heading: f32,
    /// Pitch angle in radians (`> 0` tilts nose upward toward the glass).
    pub pitch: f32,
    /// Roll bank angle in radians when carving turns.
    pub bank: f32,
    pub base_scale: f32,
    /// Smooth plumpness/size multiplier earned by gobbling food pellets (`1.0..=1.48`).
    pub growth: f32,
    pub meals_eaten: u8,
    pub swim_phase: f32,
    pub age: f32,
    /// 0..1 smooth emergence when splashing into the pond.
    pub emerge: f32,
    /// Decaying 0..1 reactive highlight pulse (eating, summoned by call wave).
    pub pulse: f32,
    pub mood_timer: f32,
    pub wander_seed: f32,
    pub preferred_depth: f32,
    /// 0..1 attachment to the die (grows whenever fed, drawing creatures to follow the die!).
    pub die_affinity: f32,
    /// 0..1 subtle per-creature risograph color variation.
    pub color_variant: f32,
    /// Cooldown preventing rapid repeat startles from consecutive bounces.
    pub startle_cooldown: f32,
}

impl PondCreature {
    /// Unit horizontal forward direction matching `Quat::from_rotation_y(self.heading) * Vec3::X`.
    pub fn forward_xz(&self) -> Vec2 {
        Vec2::new(self.heading.cos(), -self.heading.sin())
    }

    /// World transform matrix for rendering this creature.
    pub fn model_matrix(&self) -> Mat4 {
        let ease = ease_out_back(self.emerge);
        let s = (self.base_scale * self.growth * ease.max(0.05)).max(0.02);
        // Well-fed creatures get slightly rounder/chubbier across width & height!
        let chub = 1.0 + (self.growth - 1.0) * 0.45;
        let scale_vec = Vec3::new(s, s * chub, s * chub);

        let rot = Quat::from_rotation_y(self.heading)
            * Quat::from_rotation_z(self.pitch)
            * Quat::from_rotation_x(self.bank);
        Mat4::from_scale_rotation_translation(scale_vec, rot, self.pos)
    }

    /// Vertex-shader animation parameters `[phase, amp, freq, mode]`.
    pub fn anim_params(&self) -> [f32; 4] {
        let excited = match self.mood {
            CreatureMood::Feeding => 1.45,
            CreatureMood::HappyWiggle => 1.85,
            CreatureMood::Startled => 1.65,
            CreatureMood::Curious => 0.90,
            CreatureMood::Cruise => 1.0,
        };
        match self.kind {
            CreatureKind::Koi => [self.swim_phase, 0.14 * excited, 5.2, 1.0],
            CreatureKind::Minnow => [self.swim_phase, 0.18 * excited, 7.6, 1.0],
            CreatureKind::Turtle => [self.swim_phase, 0.12 * excited, 2.0, 2.0],
            CreatureKind::Leviathan => [self.swim_phase, 0.16 * excited, 3.6, 1.0],
        }
    }

    fn base_cruise_speed(&self) -> f32 {
        match self.kind {
            CreatureKind::Koi => 0.92,
            CreatureKind::Minnow => 1.38,
            CreatureKind::Turtle => 0.56,
            CreatureKind::Leviathan => 0.72,
        }
    }

    fn turn_rate(&self) -> f32 {
        match self.kind {
            CreatureKind::Koi => 3.5,
            CreatureKind::Minnow => 6.4,
            CreatureKind::Turtle => 2.1,
            CreatureKind::Leviathan => 1.55,
        }
    }

    fn eat_radius(&self) -> f32 {
        let base = match self.kind {
            CreatureKind::Koi => 0.34,
            CreatureKind::Minnow => 0.28,
            CreatureKind::Turtle => 0.36,
            CreatureKind::Leviathan => 0.58,
        };
        base * self.growth.sqrt()
    }

    fn personal_radius(&self) -> f32 {
        match self.kind {
            CreatureKind::Koi => 0.62,
            CreatureKind::Minnow => 0.34,
            CreatureKind::Turtle => 0.68,
            CreatureKind::Leviathan => 1.15,
        }
    }
}

/// A buoyant vermilion pond food pellet dropped beneath the glass by Face 1 (and Face 6).
#[derive(Clone, Copy, Debug)]
pub struct FoodPellet {
    pub pos: Vec3,
    pub vel: Vec3,
    pub target_depth: f32,
    pub age: f32,
    pub max_age: f32,
    pub pulse: f32,
    pub spin_seed: f32,
    pub active: bool,
}

impl Default for FoodPellet {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            target_depth: -0.26,
            age: 0.0,
            max_age: 28.0,
            pulse: 0.0,
            spin_seed: 0.0,
            active: false,
        }
    }
}

impl FoodPellet {
    pub fn model_matrix(&self, time: f32) -> Mat4 {
        let appear = (self.age / 0.18).clamp(0.0, 1.0);
        let fade_out = ((self.max_age - self.age) / 1.5).clamp(0.0, 1.0);
        let s = (0.105 + self.pulse * 0.025) * ease_out_back(appear) * fade_out;
        let bob_y = (time * 3.1 + self.spin_seed * 6.0).sin() * 0.025;
        let rot = Quat::from_rotation_y(time * 0.9 + self.spin_seed * 4.0)
            * Quat::from_rotation_x((time * 1.4 + self.spin_seed).sin() * 0.35);
        Mat4::from_scale_rotation_translation(
            Vec3::splat(s.max(0.004)),
            rot,
            self.pos + Vec3::new(0.0, bob_y, 0.0),
        )
    }
}

/// A pond sanctuary feature spawned by Face 4: floating lily pad beneath the glass + swaying kelp grove.
#[derive(Clone, Copy, Debug)]
pub struct PondHabitat {
    pub pos_xz: Vec2,
    pub kelp_offset_xz: Vec2,
    pub yaw: f32,
    pub scale: f32,
    pub rise: f32,
    pub age: f32,
    /// Vertical bob displacement when waves or fish nudge the lily pad.
    pub bob: f32,
    pub bob_vel: f32,
    pub pulse: f32,
    pub has_lily_pad: bool,
}

impl PondHabitat {
    pub fn lily_model_matrix(&self, time: f32) -> Mat4 {
        let ease = ease_out_back(self.rise);
        let s = (self.scale * ease.max(0.02)).max(0.02);
        let phase = self.pos_xz.x * 1.3 + self.pos_xz.y * 1.9;
        let gentle_bob = (time * 1.45 + phase).sin() * 0.015;
        let tilt_x = (time * 1.1 + phase).sin() * 0.035 + self.bob * 0.18;
        let tilt_z = (time * 0.9 + phase * 1.4).cos() * 0.035;
        let rot = Quat::from_rotation_y(self.yaw + (time * 0.18 + phase).sin() * 0.08)
            * Quat::from_rotation_x(tilt_x)
            * Quat::from_rotation_z(tilt_z);
        // Emerge smoothly from just below into its floating rest beneath the glass.
        let emerge_y = (1.0 - self.rise.clamp(0.0, 1.0)) * -0.45;
        Mat4::from_scale_rotation_translation(
            Vec3::splat(s),
            rot,
            Vec3::new(
                self.pos_xz.x,
                (LILY_PAD_Y + gentle_bob + self.bob + emerge_y).min(-0.07),
                self.pos_xz.y,
            ),
        )
    }

    pub fn kelp_model_matrix(&self) -> Mat4 {
        let ease = ease_out_back(self.rise);
        let s = (self.scale * ease.max(0.02)).max(0.02);
        let rot = Quat::from_rotation_y(self.yaw + 0.7);
        let kelp_xz = self.pos_xz + self.kelp_offset_xz;
        Mat4::from_scale_rotation_translation(
            Vec3::new(s, s * (0.35 + 0.65 * self.rise), s),
            rot,
            Vec3::new(kelp_xz.x, POND_BED_Y, kelp_xz.y),
        )
    }

    pub fn kelp_anim_params(&self, time: f32) -> [f32; 4] {
        let phase = time * 1.45 + self.pos_xz.x * 0.9 + self.pos_xz.y * 1.3;
        let amp = 0.075 + self.pulse * 0.065;
        [phase, amp, 2.2, 3.0]
    }
}

/// Tiny faceted air bubble rising through the pond until it clings briefly and pops under the glass.
#[derive(Clone, Copy, Debug, Default)]
pub struct PondBubble {
    pub pos: Vec3,
    pub rise_speed: f32,
    pub radius: f32,
    pub wobble_seed: f32,
    pub age: f32,
    pub glass_cling: f32,
    pub active: bool,
}

impl PondBubble {
    pub fn model_matrix(&self, time: f32) -> Mat4 {
        let appear = (self.age / 0.10).clamp(0.0, 1.0);
        let flatten = if self.glass_cling > 0.0 {
            1.0 + self.glass_cling * 2.2
        } else {
            1.0
        };
        let r = self.radius * appear;
        let rot = Quat::from_rotation_y(time * 1.2 + self.wobble_seed * 6.0);
        Mat4::from_scale_rotation_translation(
            Vec3::new(r * flatten, r / flatten.sqrt(), r * flatten),
            rot,
            self.pos,
        )
    }
}

/// Expanding underwater/under-glass ripple ring.
/// `kind`: `0` = splash / bubble pop (cobalt), `1` = food dinner-bell (vermilion), `2` = Face-6 grand call wave.
#[derive(Clone, Copy, Debug, Default)]
pub struct PondRipple {
    pub origin_xz: Vec2,
    pub age: f32,
    pub max_age: f32,
    pub speed: f32,
    pub strength: f32,
    pub kind: u8,
    pub prev_radius: f32,
    pub echo_count: u8,
    pub active: bool,
}

/// Complete living mystery pond ecosystem growing beneath the glass pane as the die rolls.
pub struct WorldState {
    pub creatures: Vec<PondCreature>,
    pub pellets: [FoodPellet; MAX_PELLETS],
    pellet_cursor: usize,
    pub habitats: Vec<PondHabitat>,
    pub bubbles: [PondBubble; MAX_BUBBLES],
    bubble_cursor: usize,
    pub pond_ripples: [PondRipple; MAX_POND_RIPPLES],
    ripple_cursor: usize,
    /// Last settled face (1..=6, or 0 before first roll) used to tint the glass settle halo.
    pub last_settled_face: u8,
    /// Decaying 0..1 celebratory camera breath when a Giant Leviathan or big feast triggers.
    pub camera_awe: f32,
    /// Decaying 0..1 excitement across the pond right after food is dropped.
    pub feeding_excitement: f32,
    /// Total settled rolls that have enriched the pond.
    pub total_creations: u64,
    next_creature_id: u64,
    elapsed_time: f32,
    prng_state: u64,
    eat_audio_cooldown: f32,
    startle_audio_cooldown: f32,
}

impl WorldState {
    pub fn new() -> Self {
        let mut world = Self {
            creatures: Vec::with_capacity(MAX_CREATURES),
            pellets: [FoodPellet::default(); MAX_PELLETS],
            pellet_cursor: 0,
            habitats: Vec::with_capacity(MAX_HABITATS),
            bubbles: [PondBubble::default(); MAX_BUBBLES],
            bubble_cursor: 0,
            pond_ripples: [PondRipple::default(); MAX_POND_RIPPLES],
            ripple_cursor: 0,
            last_settled_face: 0,
            camera_awe: 0.0,
            feeding_excitement: 0.0,
            total_creations: 0,
            next_creature_id: 1,
            elapsed_time: 0.0,
            prng_state: 0x51A7_9E37_4B2C_1D0F,
            eat_audio_cooldown: 0.0,
            startle_audio_cooldown: 0.0,
        };
        world.seed_mystery_pond();
        world
    }

    /// Seeds a subtle, welcoming starter cast beneath the glass so the pond motif reads on frame 1.
    fn seed_mystery_pond(&mut self) {
        // 1 gentle starter Koi cruising calmly beneath the glass.
        self.spawn_creature_at(
            CreatureKind::Koi,
            Vec3::new(-1.35, -0.92, 0.72),
            0.35,
            0.94,
            1.0,
        );
        // 2 small curious starter Minnows gliding across the opposite quadrant.
        self.spawn_creature_at(
            CreatureKind::Minnow,
            Vec3::new(1.15, -0.76, -0.82),
            2.45,
            1.12,
            1.0,
        );
        self.spawn_creature_at(
            CreatureKind::Minnow,
            Vec3::new(1.48, -0.84, -0.52),
            2.65,
            1.04,
            1.0,
        );
        // 1 quiet starter lily pad & sunken kelp grove off to the side for immediate parallax.
        self.habitats.push(PondHabitat {
            pos_xz: Vec2::new(-1.75, -1.35),
            kelp_offset_xz: Vec2::new(0.42, 0.35),
            yaw: 0.65,
            scale: 0.92,
            rise: 1.0,
            age: 4.0,
            bob: 0.0,
            bob_vel: 0.0,
            pulse: 0.0,
            has_lily_pad: true,
        });
    }

    fn next_rand(&mut self) -> f32 {
        self.prng_state = self
            .prng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.prng_state >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn rand_range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_rand()
    }

    /// Number of currently active uneaten food pellets in the pond.
    pub fn active_pellet_count(&self) -> usize {
        self.pellets.iter().filter(|p| p.active).count()
    }

    /// Local pond life richness around `pos_xz` (0..1) so the camera breathes out gently
    /// as your ecosystem grows around the die.
    pub fn local_richness(&self, pos_xz: Vec2) -> f32 {
        let mut score = 0.0_f32;
        for c in &self.creatures {
            let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
            if d < 5.5 {
                let w = match c.kind {
                    CreatureKind::Leviathan => 0.24,
                    CreatureKind::Turtle => 0.14,
                    CreatureKind::Koi => 0.12,
                    CreatureKind::Minnow => 0.06,
                };
                score += (1.0 - d / 5.5) * w;
            }
        }
        for h in &self.habitats {
            let d = h.pos_xz.distance(pos_xz);
            if d < 5.5 {
                score += (1.0 - d / 5.5) * 0.12;
            }
        }
        let pellet_bonus = (self.active_pellet_count() as f32 * 0.06).min(0.28);
        (score + pellet_bonus).clamp(0.0, 1.0)
    }

    /// Called whenever the die bounces onto the glass pane; vibrates the pond underneath!
    pub fn on_die_impact(&mut self, impact_pos: Vec3, intensity: f32) -> Vec<WorldEvent> {
        let mut events = Vec::new();
        let hit_xz = Vec2::new(impact_pos.x, impact_pos.z);

        if intensity > 0.24 {
            self.spawn_pond_ripple(hit_xz, 0, 2.3 + intensity * 1.1, 1.1, intensity * 0.72);
            // Tiny bubble loose under impact point.
            if intensity > 0.45 {
                let r = self.rand_range(0.04, 0.065);
                self.spawn_bubble(Vec3::new(hit_xz.x, -0.35, hit_xz.y), r);
            }
        }

        // Bob nearby lily pads gently when the glass vibrates.
        for h in &mut self.habitats {
            let d = h.pos_xz.distance(hit_xz);
            if d < 3.2 {
                let falloff = 1.0 - d / 3.2;
                h.bob_vel -= falloff * intensity * 0.95;
                h.pulse = h.pulse.max(falloff * intensity * 0.65);
            }
        }

        // Briefly startle very close non-feeding creatures so they twitch/dart comically,
        // then circle back curiously to see what landed!
        let mut startled = 0u8;
        if intensity > 0.30 {
            for c in &mut self.creatures {
                if c.mood == CreatureMood::Feeding || c.startle_cooldown > 0.0 {
                    continue;
                }
                let c_xz = Vec2::new(c.pos.x, c.pos.z);
                let delta = c_xz - hit_xz;
                let dist = delta.length();
                let startle_r = if c.kind == CreatureKind::Leviathan {
                    0.95
                } else {
                    1.65
                };
                if dist < startle_r {
                    let away = if dist > 1e-3 { delta / dist } else { Vec2::X };
                    let burst = match c.kind {
                        CreatureKind::Minnow => 2.5,
                        CreatureKind::Koi => 1.8,
                        CreatureKind::Turtle => 0.85,
                        CreatureKind::Leviathan => 0.75,
                    };
                    c.vel.x += away.x * burst * intensity;
                    c.vel.z += away.y * burst * intensity;
                    c.vel.y -= 0.45 * intensity;
                    c.mood = CreatureMood::Startled;
                    c.mood_timer = 0.36;
                    c.startle_cooldown = 0.85;
                    startled = startled.saturating_add(1);
                }
            }
        }

        if startled > 0 && self.startle_audio_cooldown <= 0.0 {
            self.startle_audio_cooldown = 0.45;
            events.push(WorldEvent::CreatureStartled { count: startled });
        }

        events
    }

    /// Invoked whenever the die finishes rolling and settles flat on `face` (1..=6).
    /// Drops creatures, food, or pond habitat through the glass into the mystery pond below!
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

        let spawned_count: u8 = match face {
            // === FACE 1: VERMILION FOOD SHOWER! ===
            // Drops a generous cluster of 7 buoyant vermilion pellets right beneath the die.
            // Every creature in range surges upward and swarms over to feast!
            1 => {
                self.drop_food_cluster(pos_xz, 7, yaw);
                self.spawn_pond_ripple(pos_xz, 1, 3.2, 2.0, 1.0);
                self.feeding_excitement = 1.0;
                self.camera_awe = (self.camera_awe + 0.38).min(1.0);
                for _ in 0..5 {
                    let ox = self.rand_range(-0.45, 0.45);
                    let oz = self.rand_range(-0.45, 0.45);
                    let r = self.rand_range(0.045, 0.075);
                    self.spawn_bubble(Vec3::new(pos_xz.x + ox, -0.45, pos_xz.y + oz), r);
                }
                // Wake up nearby creatures immediately toward the dinner bell!
                for c in &mut self.creatures {
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if d < 9.5 {
                        c.die_affinity = (c.die_affinity + 0.18).min(1.0);
                        c.pulse = c.pulse.max(0.65);
                        if c.mood == CreatureMood::Startled {
                            c.mood = CreatureMood::Cruise;
                            c.mood_timer = 0.0;
                        }
                    }
                }
                7
            }

            // === FACE 2: TWIN KOI ===
            // Two graceful calico koi spiral out from beneath the die along the 2-pip diagonal.
            2 => {
                let diag = yaw + std::f32::consts::FRAC_PI_4;
                for side in [0.0_f32, std::f32::consts::PI] {
                    let a = diag + side + self.rand_range(-0.22, 0.22);
                    let dir = Vec2::new(a.cos(), -a.sin());
                    let spawn_pos = Vec3::new(
                        pos_xz.x + dir.x * 0.42,
                        self.rand_range(-0.62, -0.88),
                        pos_xz.y + dir.y * 0.42,
                    );
                    let scale = self.rand_range(0.88, 1.08);
                    self.spawn_creature_at(CreatureKind::Koi, spawn_pos, a, scale, 0.0);
                }
                self.spawn_pond_ripple(pos_xz, 0, 2.8, 1.5, 0.90);
                for _ in 0..4 {
                    let ox = self.rand_range(-0.4, 0.4);
                    let oz = self.rand_range(-0.4, 0.4);
                    let r = self.rand_range(0.04, 0.07);
                    self.spawn_bubble(Vec3::new(pos_xz.x + ox, -0.65, pos_xz.y + oz), r);
                }
                2
            }

            // === FACE 3: SCHOOL OF 3 DARTING MINNOWS ===
            // Three playful little schooling swimmers burst out along the die's travel direction.
            3 => {
                let base_heading = if travel_dir.length_squared() > 0.04 {
                    (-travel_dir.y).atan2(travel_dir.x)
                } else {
                    yaw
                };
                for i in 0..3 {
                    let spread = (i as f32 - 1.0) * 0.55 + self.rand_range(-0.15, 0.15);
                    let a = base_heading + spread;
                    let dir = Vec2::new(a.cos(), -a.sin());
                    let spawn_pos = Vec3::new(
                        pos_xz.x + dir.x * (0.28 + i as f32 * 0.14),
                        self.rand_range(-0.55, -0.85),
                        pos_xz.y + dir.y * (0.28 + i as f32 * 0.14),
                    );
                    let scale = self.rand_range(1.06, 1.26);
                    self.spawn_creature_at(CreatureKind::Minnow, spawn_pos, a, scale, 0.0);
                }
                self.spawn_pond_ripple(pos_xz, 0, 3.0, 1.35, 0.85);
                for _ in 0..4 {
                    let ox = self.rand_range(-0.35, 0.35);
                    let oz = self.rand_range(-0.35, 0.35);
                    let r = self.rand_range(0.035, 0.055);
                    self.spawn_bubble(Vec3::new(pos_xz.x + ox, -0.58, pos_xz.y + oz), r);
                }
                3
            }

            // === FACE 4: LILY PAD & SWAYING KELP SANCTUARY ===
            // Sprouts a floating lotus lily pad beneath the glass and swaying reeds on the pond bed.
            4 => {
                let spot = self.find_habitat_spot(pos_xz, yaw);
                let kelp_angle = yaw + self.rand_range(0.8, 2.2);
                let kelp_offset = Vec2::new(kelp_angle.cos(), -kelp_angle.sin()) * 0.45;
                if self.habitats.len() >= MAX_HABITATS {
                    // Recycle the habitat farthest from the die.
                    if let Some((far_idx, _)) =
                        self.habitats.iter().enumerate().max_by(|(_, a), (_, b)| {
                            a.pos_xz
                                .distance_squared(pos_xz)
                                .total_cmp(&b.pos_xz.distance_squared(pos_xz))
                        })
                    {
                        self.habitats.remove(far_idx);
                    }
                }
                let hab_yaw = yaw + self.rand_range(-0.4, 0.4);
                let hab_scale = self.rand_range(0.88, 1.14);
                self.habitats.push(PondHabitat {
                    pos_xz: spot,
                    kelp_offset_xz: kelp_offset,
                    yaw: hab_yaw,
                    scale: hab_scale,
                    rise: 0.0,
                    age: 0.0,
                    bob: -0.10,
                    bob_vel: 0.45,
                    pulse: 1.0,
                    has_lily_pad: true,
                });
                self.spawn_pond_ripple(spot, 0, 2.4, 1.6, 0.80);
                for i in 0..4 {
                    let y = -1.6 + (i as f32) * 0.28;
                    let r = self.rand_range(0.04, 0.065);
                    self.spawn_bubble(
                        Vec3::new(spot.x + kelp_offset.x, y, spot.y + kelp_offset.y),
                        r,
                    );
                }
                1
            }

            // === FACE 5: PADDLING POND TURTLE ===
            // A charming domed-shell pond turtle paddles out and rises curiously to inspect the die!
            5 => {
                let heading = yaw + self.rand_range(-0.5, 0.5);
                let dir = Vec2::new(heading.cos(), -heading.sin());
                let spawn_pos = Vec3::new(
                    pos_xz.x + dir.x * 0.35,
                    self.rand_range(-0.78, -1.05),
                    pos_xz.y + dir.y * 0.35,
                );
                let scale = self.rand_range(0.92, 1.08);
                self.spawn_creature_at(CreatureKind::Turtle, spawn_pos, heading, scale, 0.0);
                self.spawn_pond_ripple(pos_xz, 0, 2.6, 1.7, 0.92);
                for _ in 0..5 {
                    let ox = self.rand_range(-0.45, 0.45);
                    let oz = self.rand_range(-0.45, 0.45);
                    let r = self.rand_range(0.045, 0.075);
                    self.spawn_bubble(Vec3::new(pos_xz.x + ox, -0.85, pos_xz.y + oz), r);
                }
                1
            }

            // === FACE 6: GIANT MYSTERY LEVIATHAN + ROYAL SNACK & POND CALL! ===
            // From the deep shadows rises a grand whiskered royal carp, accompanied by 3 royal
            // pellets and a sweeping Pond Call Wave that summons the entire ecosystem to gather!
            6 => {
                let heading = yaw + self.rand_range(-0.6, 0.6);
                let spawn_pos = Vec3::new(pos_xz.x, -1.90, pos_xz.y);
                let scale = self.rand_range(0.96, 1.12);
                self.spawn_creature_at(CreatureKind::Leviathan, spawn_pos, heading, scale, 0.0);

                // Drop 3 royal food pellets so everyone rushes over in celebration!
                self.drop_food_cluster(pos_xz, 3, yaw + 0.4);
                self.feeding_excitement = (self.feeding_excitement + 0.75).min(1.0);

                // Sweeping double-plate Pond Call Wave!
                self.spawn_pond_ripple(pos_xz, 2, POND_CALL_SPEED, POND_CALL_MAX_AGE, 1.25);
                self.camera_awe = 1.0;

                for _ in 0..7 {
                    let ox = self.rand_range(-0.65, 0.65);
                    let oz = self.rand_range(-0.65, 0.65);
                    let y = self.rand_range(-1.85, -0.75);
                    let r = self.rand_range(0.055, 0.09);
                    self.spawn_bubble(Vec3::new(pos_xz.x + ox, y, pos_xz.y + oz), r);
                }
                4
            }

            _ => 0,
        };

        events.push(WorldEvent::FaceSettled {
            face,
            spawned_count,
        });
        events
    }

    /// Advances all pond creatures, food pellets, habitats, bubbles, and underwater ripples.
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

        self.camera_awe *= (-0.95 * dt).exp();
        if self.camera_awe < 0.004 {
            self.camera_awe = 0.0;
        }
        self.feeding_excitement *= (-0.08 * dt).exp();
        if self.feeding_excitement < 0.004 {
            self.feeding_excitement = 0.0;
        }
        self.eat_audio_cooldown = (self.eat_audio_cooldown - dt).max(0.0);
        self.startle_audio_cooldown = (self.startle_audio_cooldown - dt).max(0.0);

        // 1. Update floating food pellets.
        for pellet in &mut self.pellets {
            if !pellet.active {
                continue;
            }
            pellet.age += dt;
            pellet.pulse *= (-2.8 * dt).exp();
            // Gentle drag in water & buoyancy spring toward `target_depth` just beneath the glass.
            let buoy_acc = (pellet.target_depth - pellet.pos.y) * 9.5 - pellet.vel.y * 5.0;
            pellet.vel.y += buoy_acc * dt;
            pellet.vel.x *= (-2.6 * dt).exp();
            pellet.vel.z *= (-2.6 * dt).exp();
            pellet.pos += pellet.vel * dt;
            pellet.pos.y = pellet.pos.y.clamp(POND_BED_Y + 0.25, -0.14);

            if pellet.age >= pellet.max_age {
                pellet.active = false;
            }
        }

        // 2. Update habitats (lily pads & swaying kelp) + react to glass tap waves.
        for h in &mut self.habitats {
            h.age += dt;
            h.rise = (h.rise + dt * 1.65).min(1.0);
            h.pulse *= (-2.2 * dt).exp();
            let spring_acc = -h.bob * 22.0 - h.bob_vel * 4.5;
            h.bob_vel += spring_acc * dt;
            h.bob = (h.bob + h.bob_vel * dt).clamp(-0.22, 0.08);
        }

        for &(origin_xz, age, active) in table_waves {
            if !active || age < 0.0 {
                continue;
            }
            let r_now = age * TABLE_WAVE_SPEED;
            let r_prev = ((age - dt).max(0.0)) * TABLE_WAVE_SPEED;
            for h in &mut self.habitats {
                let d = h.pos_xz.distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    h.bob_vel -= 0.65;
                    h.pulse = h.pulse.max(0.70);
                }
            }
            for c in &mut self.creatures {
                let d = Vec2::new(c.pos.x, c.pos.z).distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    c.pulse = c.pulse.max(0.42);
                    // Tapping the glass gently grabs curious creatures' attention!
                    c.die_affinity = (c.die_affinity + 0.04).min(1.0);
                }
            }
        }

        // 3. Advance pond ripples & Face-6 Grand Call Wave echoes!
        let mut call_wave_origins: Vec<(Vec2, f32, f32)> = Vec::new();
        for rip in &mut self.pond_ripples {
            if !rip.active {
                continue;
            }
            rip.age += dt;
            let cur_r = rip.age * rip.speed;
            let prev_r = rip.prev_radius;
            rip.prev_radius = cur_r;

            if rip.kind == 2 {
                call_wave_origins.push((rip.origin_xz, prev_r, cur_r));
                for h in &mut self.habitats {
                    if h.age < 0.25 {
                        continue;
                    }
                    let d = h.pos_xz.distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        h.pulse = 1.0;
                        h.bob_vel -= 0.55;
                        if rip.echo_count < 8 {
                            rip.echo_count += 1;
                            events.push(WorldEvent::PondCallEcho {
                                step: rip.echo_count,
                            });
                        }
                    }
                }
                for c in &mut self.creatures {
                    if c.age < 0.25 {
                        continue;
                    }
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        c.pulse = 1.0;
                        c.die_affinity = (c.die_affinity + 0.22).min(1.0);
                        if rip.echo_count < 8 {
                            rip.echo_count += 1;
                            events.push(WorldEvent::PondCallEcho {
                                step: rip.echo_count,
                            });
                        }
                    }
                }
            }

            if rip.age >= rip.max_age {
                rip.active = false;
            }
        }
        let _ = call_wave_origins;

        // 4. Steer & animate all living pond creatures!
        self.update_creatures(dt, die_pos, die_xz, die_is_resting, die_speed, &mut events);

        // 5. Update rising bubbles (they cling briefly to the underside of the glass and pop!).
        let mut pop_spots: Vec<Vec2> = Vec::new();
        for b in &mut self.bubbles {
            if !b.active {
                continue;
            }
            b.age += dt;
            let wobble = Vec2::new(
                (self.elapsed_time * 3.4 + b.wobble_seed * 11.0).sin(),
                (self.elapsed_time * 2.9 + b.wobble_seed * 7.3).cos(),
            ) * 0.14;
            if b.pos.y < -0.06 {
                b.pos.y += b.rise_speed * dt;
                b.pos.x += wobble.x * dt;
                b.pos.z += wobble.y * dt;
            } else {
                b.pos.y = -0.055;
                b.glass_cling += dt;
                if b.glass_cling > 0.16 {
                    b.active = false;
                    pop_spots.push(Vec2::new(b.pos.x, b.pos.z));
                }
            }
        }
        for spot in pop_spots {
            self.spawn_pond_ripple(spot, 0, 1.35, 0.55, 0.28);
        }

        events
    }

    fn update_creatures(
        &mut self,
        dt: f32,
        die_pos: Vec3,
        die_xz: Vec2,
        die_is_resting: bool,
        die_speed: f32,
        events: &mut Vec<WorldEvent>,
    ) {
        let count = self.creatures.len();
        if count == 0 {
            return;
        }

        // Snapshot positions/velocities/kinds for clean O(N^2) separation & minnow schooling (N <= 36).
        let mut snap_pos = [Vec3::ZERO; MAX_CREATURES];
        let mut snap_vel = [Vec3::ZERO; MAX_CREATURES];
        let mut snap_kind = [CreatureKind::Koi; MAX_CREATURES];
        let mut snap_rad = [0.5_f32; MAX_CREATURES];
        let n = count.min(MAX_CREATURES);
        for i in 0..n {
            snap_pos[i] = self.creatures[i].pos;
            snap_vel[i] = self.creatures[i].vel;
            snap_kind[i] = self.creatures[i].kind;
            snap_rad[i] = self.creatures[i].personal_radius();
        }

        let mut new_bubbles: Vec<(Vec3, f32)> = Vec::new();
        let mut new_ripples: Vec<(Vec2, u8, f32, f32, f32)> = Vec::new();
        let elapsed = self.elapsed_time;
        let excitement = self.feeding_excitement;

        for i in 0..n {
            let c = &mut self.creatures[i];
            c.age += dt;
            c.emerge = (c.emerge + dt * 2.1).min(1.0);
            c.pulse *= (-2.5 * dt).exp();
            if c.pulse < 0.003 {
                c.pulse = 0.0;
            }
            c.startle_cooldown = (c.startle_cooldown - dt).max(0.0);
            c.mood_timer = (c.mood_timer - dt).max(0.0);

            // Find nearest active food pellet within detection radius.
            let detect_r = match c.kind {
                CreatureKind::Leviathan | CreatureKind::Turtle => 10.5,
                CreatureKind::Koi | CreatureKind::Minnow => 9.2,
            };
            let mut best_pellet: Option<(usize, f32)> = None;
            for (p_idx, p) in self.pellets.iter().enumerate() {
                if !p.active || p.age < 0.08 {
                    continue;
                }
                let d = c.pos.distance(p.pos);
                // Slight per-creature tie-breaker so creatures fan across multiple pellets naturally.
                let score = d + ((p_idx as f32 * 1.73 + c.wander_seed * 9.0).sin() * 0.16);
                if d < detect_r && best_pellet.map(|(_, bd)| score < bd).unwrap_or(true) {
                    best_pellet = Some((p_idx, score));
                }
            }

            // Transition moods cleanly.
            if c.mood == CreatureMood::Startled && c.mood_timer <= 0.0 {
                c.mood = CreatureMood::Cruise;
            } else if c.mood == CreatureMood::HappyWiggle && c.mood_timer <= 0.0 {
                c.mood = CreatureMood::Curious;
                c.mood_timer = 3.2;
            }

            if best_pellet.is_some()
                && c.mood != CreatureMood::Startled
                && c.mood != CreatureMood::HappyWiggle
            {
                c.mood = CreatureMood::Feeding;
            } else if best_pellet.is_none() && c.mood == CreatureMood::Feeding {
                // Food all gone — linger curiously right under the die!
                c.mood = CreatureMood::Curious;
                c.mood_timer = 3.8;
            }

            // Decide desired 3D target velocity based on mood & ecosystem forces.
            let mut steer_xz = Vec2::ZERO;
            let mut target_y = c.preferred_depth;
            let mut desired_speed = c.base_cruise_speed();

            let c_xz = Vec2::new(c.pos.x, c.pos.z);
            let to_die_xz = die_xz - c_xz;
            let dist_to_die = to_die_xz.length();

            match c.mood {
                CreatureMood::Feeding => {
                    if let Some((p_idx, _)) = best_pellet {
                        let p_pos = self.pellets[p_idx].pos;
                        let to_food_xz = Vec2::new(p_pos.x - c.pos.x, p_pos.z - c.pos.z);
                        let food_dir = to_food_xz.normalize_or_zero();
                        steer_xz += food_dir * 2.6;
                        target_y = p_pos.y;
                        desired_speed *= match c.kind {
                            CreatureKind::Koi => 1.85,
                            CreatureKind::Minnow => 1.80,
                            CreatureKind::Turtle => 1.75,
                            CreatureKind::Leviathan => 1.55,
                        };

                        // Check if close enough to chomp the pellet!
                        if c.pos.distance(p_pos) <= c.eat_radius() {
                            self.pellets[p_idx].active = false;
                            c.meals_eaten = c.meals_eaten.saturating_add(1);
                            c.growth = (c.growth + 0.085).min(1.48);
                            c.die_affinity = (c.die_affinity + 0.20).min(1.0);
                            c.pulse = 1.0;
                            c.mood = CreatureMood::HappyWiggle;
                            c.mood_timer = 0.65;

                            new_ripples.push((Vec2::new(p_pos.x, p_pos.z), 1, 2.1, 0.85, 0.62));
                            new_bubbles.push((p_pos + Vec3::new(0.05, 0.02, 0.0), 0.058));
                            new_bubbles.push((p_pos + Vec3::new(-0.06, -0.02, 0.05), 0.042));

                            if self.eat_audio_cooldown <= 0.0 {
                                self.eat_audio_cooldown = 0.095;
                                events.push(WorldEvent::FoodEaten {
                                    kind: c.kind,
                                    meals_eaten: c.meals_eaten,
                                });
                            }
                        }
                    }
                }
                CreatureMood::Startled => {
                    // Maintain burst away briefly before smoothly re-engaging.
                    let fwd = c.forward_xz();
                    steer_xz += fwd * 1.4;
                    target_y = (c.preferred_depth - 0.35).max(POND_BED_Y + 0.40);
                    desired_speed *= 1.65;
                }
                CreatureMood::HappyWiggle => {
                    // Joyful little tight arc right under the glass after a meal!
                    let fwd = c.forward_xz();
                    let perp = Vec2::new(-fwd.y, fwd.x);
                    steer_xz += fwd * 0.9 + perp * 1.3;
                    target_y = -0.34;
                    desired_speed *= 1.15;
                }
                CreatureMood::Curious => {
                    // Circle slowly right underneath the die, rising close to the glass to peer up!
                    let orbit_r = match c.kind {
                        CreatureKind::Leviathan => 1.55,
                        CreatureKind::Turtle => 1.05,
                        CreatureKind::Koi => 1.15,
                        CreatureKind::Minnow => 0.95,
                    };
                    let orbit_sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                    if dist_to_die > 0.05 {
                        let radial = to_die_xz / dist_to_die;
                        let tangent = Vec2::new(-radial.y, radial.x) * orbit_sign;
                        let pull = ((dist_to_die - orbit_r) * 0.95).clamp(-1.2, 2.0);
                        steer_xz += tangent * 1.15 + radial * pull;
                    }
                    // Rise close to the underside of the glass!
                    target_y = match c.kind {
                        CreatureKind::Leviathan => -0.78,
                        CreatureKind::Turtle => -0.32,
                        CreatureKind::Koi => -0.36,
                        CreatureKind::Minnow => -0.30,
                    };
                    desired_speed *= 0.92;

                    if c.mood_timer <= 0.0 {
                        c.mood = CreatureMood::Cruise;
                    }
                }
                CreatureMood::Cruise => {
                    // Organic meandering figure-8 wander.
                    let t = elapsed * 0.42 + c.wander_seed * 17.3;
                    let wander_angle =
                        c.wander_seed * std::f32::consts::TAU + (t * 0.7).sin() * 1.6 + t * 0.28;
                    steer_xz += Vec2::new(wander_angle.cos(), wander_angle.sin()) * 0.85;

                    // Gentle attraction toward the die (stronger as `die_affinity` or `excitement` grows!).
                    let comfort_r = (3.8 - c.die_affinity * 1.5 - excitement * 0.8).clamp(1.3, 4.0);
                    if dist_to_die > comfort_r {
                        let pull_strength =
                            ((dist_to_die - comfort_r) * 0.42 * (0.65 + c.die_affinity))
                                .clamp(0.0, 2.3);
                        steer_xz += (to_die_xz / dist_to_die) * pull_strength;
                        // Catch up a little quicker if the player rolled far across the glass!
                        if dist_to_die > 6.5 {
                            desired_speed *= 1.45;
                        }
                    } else if dist_to_die < 2.2
                        && die_is_resting
                        && ((elapsed * 0.5 + c.wander_seed * 13.0).sin() > 0.78
                            || excitement > 0.35)
                    {
                        // Periodically get curious and swim up near the glass to stare at the die!
                        c.mood = CreatureMood::Curious;
                        c.mood_timer = 2.6 + c.die_affinity * 2.2;
                    }

                    // Gentle cozy drift around nearby lily pads & kelp sanctuaries!
                    if let Some(h) = self.habitats.iter().min_by(|a, b| {
                        a.pos_xz
                            .distance_squared(c_xz)
                            .total_cmp(&b.pos_xz.distance_squared(c_xz))
                    }) {
                        let to_h = h.pos_xz - c_xz;
                        let dh = to_h.length();
                        if dh > 0.65 && dh < 3.4 && dist_to_die < 4.8 {
                            let tang = Vec2::new(-to_h.y, to_h.x) / dh;
                            steer_xz += tang * 0.32 + (to_h / dh) * 0.16;
                        }
                    }

                    // If the die is actively tumbling nearby, perk up and rise slightly to watch!
                    if !die_is_resting && die_speed > 1.2 && dist_to_die < 4.5 {
                        target_y = (c.preferred_depth + 0.22).min(-0.36);
                    } else {
                        target_y =
                            c.preferred_depth + (elapsed * 0.8 + c.wander_seed * 9.0).sin() * 0.14;
                    }
                }
            }

            // Personal-space separation + Minnow schooling boids forces.
            let mut sep = Vec2::ZERO;
            let mut align = Vec2::ZERO;
            let mut coh_sum = Vec2::ZERO;
            let mut school_neighbors = 0usize;

            for j in 0..n {
                if i == j {
                    continue;
                }
                let diff = c_xz - Vec2::new(snap_pos[j].x, snap_pos[j].z);
                let dist_sq = diff.length_squared();
                let min_sep = (snap_rad[i] + snap_rad[j]) * 0.72;
                if dist_sq > 1e-5 && dist_sq < min_sep * min_sep {
                    let dist = dist_sq.sqrt();
                    sep += (diff / dist) * ((min_sep - dist) / min_sep) * 2.1;
                }

                // Minnows form cohesive, aligned little darting schools!
                if c.kind == CreatureKind::Minnow
                    && snap_kind[j] == CreatureKind::Minnow
                    && dist_sq < 2.6 * 2.6
                {
                    align += Vec2::new(snap_vel[j].x, snap_vel[j].z);
                    coh_sum += Vec2::new(snap_pos[j].x, snap_pos[j].z);
                    school_neighbors += 1;
                }
            }

            steer_xz += sep;
            if school_neighbors > 0 && c.mood != CreatureMood::Feeding {
                let inv = 1.0 / school_neighbors as f32;
                let align_dir = (align * inv).normalize_or_zero();
                let coh_dir = ((coh_sum * inv) - c_xz).normalize_or_zero();
                steer_xz += align_dir * 0.65 + coh_dir * 0.48;
            }

            // Convert desired horizontal heading into smooth angular steering + banking.
            let desired_dir = if steer_xz.length_squared() > 1e-4 {
                steer_xz.normalize()
            } else {
                c.forward_xz()
            };
            let desired_heading = (-desired_dir.y).atan2(desired_dir.x);
            let angle_diff = wrap_angle(desired_heading - c.heading);
            let max_turn = c.turn_rate() * dt;
            let turn_step = angle_diff.clamp(-max_turn, max_turn);
            c.heading = wrap_angle(c.heading + turn_step);

            // Smooth roll bank into turns (hilarious and graceful!).
            let target_bank = (angle_diff * 0.35).clamp(-0.32, 0.32);
            c.bank += (target_bank - c.bank) * (6.0 * dt).min(1.0);

            // Blend velocity smoothly along facing direction & vertical target depth.
            let fwd = c.forward_xz();
            let target_vx = fwd.x * desired_speed;
            let target_vz = fwd.y * desired_speed;
            let target_vy = ((target_y - c.pos.y) * 2.4).clamp(-1.35, 1.35);

            let blend = (4.6 * dt).min(1.0);
            c.vel.x += (target_vx - c.vel.x) * blend;
            c.vel.z += (target_vz - c.vel.z) * blend;
            c.vel.y += (target_vy - c.vel.y) * blend;

            c.pos += c.vel * dt;
            c.pos.y = c.pos.y.clamp(POND_BED_Y + 0.34, -0.22);

            // Nose pitch tracks vertical climb/dive cleanly.
            let horiz_spd = Vec2::new(c.vel.x, c.vel.z).length().max(0.25);
            let target_pitch = (c.vel.y / horiz_spd).atan().clamp(-0.42, 0.42);
            c.pitch += (target_pitch - c.pitch) * (7.0 * dt).min(1.0);

            // Advance swimming wag / flipper paddle phase proportionally to speed!
            let speed_mag = c.vel.length();
            let phase_rate = match c.kind {
                CreatureKind::Koi => 4.2 + speed_mag * 4.8,
                CreatureKind::Minnow => 6.8 + speed_mag * 6.5,
                CreatureKind::Turtle => 2.8 + speed_mag * 5.2,
                CreatureKind::Leviathan => 2.8 + speed_mag * 3.4,
            };
            let wiggle_boost = if c.mood == CreatureMood::HappyWiggle {
                2.2
            } else {
                1.0
            };
            c.swim_phase += dt * phase_rate * wiggle_boost;

            // Occasional cute ambient bubble when curious right under the glass or paddling hard!
            let bubble_chance = if c.mood == CreatureMood::Curious && c.pos.y > -0.45 {
                0.28
            } else if c.kind == CreatureKind::Turtle || c.kind == CreatureKind::Leviathan {
                0.14
            } else {
                0.04
            };
            let tick = ((elapsed * 10.0 + c.wander_seed * 97.0).sin() * 43758.547).fract();
            if tick.abs() < bubble_chance * dt * 2.5 {
                let mouth = c.pos + Vec3::new(fwd.x * 0.25, 0.05, fwd.y * 0.25);
                new_bubbles.push((mouth, 0.036 + (c.base_scale * 0.015)));
            }

            // Softly nudge lily pads if a creature brushes close underneath one.
            if c.pos.y > -0.52 {
                for h in &mut self.habitats {
                    if h.has_lily_pad && h.pos_xz.distance_squared(c_xz) < 0.42 * 0.42 {
                        h.bob_vel += 0.35 * dt;
                    }
                }
            }
        }

        // Emit queued bubbles & ripples outside the mutable creature loop.
        for (bpos, br) in new_bubbles {
            self.spawn_bubble(bpos, br);
        }
        for (origin, kind, speed, max_age, strength) in new_ripples {
            self.spawn_pond_ripple(origin, kind, speed, max_age, strength);
        }
        let _ = die_pos;
    }

    fn spawn_creature_at(
        &mut self,
        kind: CreatureKind,
        pos: Vec3,
        heading: f32,
        base_scale: f32,
        emerge: f32,
    ) {
        if self.creatures.len() >= MAX_CREATURES {
            // Retire the oldest/farthest non-leviathan (or oldest overall if all leviathans).
            let pos_xz = Vec2::new(pos.x, pos.z);
            let victim = self
                .creatures
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    c.kind != CreatureKind::Leviathan || kind == CreatureKind::Leviathan
                })
                .max_by(|(_, a), (_, b)| {
                    let da = Vec2::new(a.pos.x, a.pos.z).distance_squared(pos_xz) + a.age * 0.4;
                    let db = Vec2::new(b.pos.x, b.pos.z).distance_squared(pos_xz) + b.age * 0.4;
                    da.total_cmp(&db)
                })
                .map(|(idx, _)| idx)
                .unwrap_or(0);
            self.creatures.remove(victim);
        }

        let id = self.next_creature_id;
        self.next_creature_id += 1;
        let preferred_depth = match kind {
            CreatureKind::Koi => self.rand_range(-0.68, -1.12),
            CreatureKind::Minnow => self.rand_range(-0.52, -0.96),
            CreatureKind::Turtle => self.rand_range(-0.58, -1.04),
            CreatureKind::Leviathan => self.rand_range(-1.12, -1.52),
        };
        let wander_seed = self.next_rand();
        let color_variant = self.next_rand();
        let fwd = Vec2::new(heading.cos(), -heading.sin());
        let init_spd = match kind {
            CreatureKind::Koi => 1.05,
            CreatureKind::Minnow => 1.55,
            CreatureKind::Turtle => 0.65,
            CreatureKind::Leviathan => 0.85,
        };

        self.creatures.push(PondCreature {
            id,
            kind,
            mood: CreatureMood::Cruise,
            pos,
            vel: Vec3::new(fwd.x * init_spd, 0.0, fwd.y * init_spd),
            heading,
            pitch: 0.0,
            bank: 0.0,
            base_scale,
            growth: 1.0,
            meals_eaten: 0,
            swim_phase: wander_seed * std::f32::consts::TAU,
            age: 0.0,
            emerge,
            pulse: 1.0,
            mood_timer: 0.0,
            wander_seed,
            preferred_depth,
            die_affinity: 0.42,
            color_variant,
            startle_cooldown: 0.6,
        });
    }

    fn drop_food_cluster(&mut self, center_xz: Vec2, count: usize, yaw: f32) {
        for i in 0..count {
            let slot = self.alloc_pellet_slot();
            let ang = yaw
                + (i as f32) * (std::f32::consts::TAU / count.max(1) as f32)
                + self.rand_range(-0.28, 0.28);
            let spread = if i == 0 {
                self.rand_range(0.05, 0.18)
            } else {
                self.rand_range(0.28, 0.88)
            };
            let dir = Vec2::new(ang.cos(), -ang.sin());
            let target_depth = self.rand_range(-0.36, -0.22);
            let spin_seed = self.next_rand();
            let out_spd = self.rand_range(0.55, 1.35);

            self.pellets[slot] = FoodPellet {
                pos: Vec3::new(
                    center_xz.x + dir.x * (spread * 0.45),
                    -0.16,
                    center_xz.y + dir.y * (spread * 0.45),
                ),
                vel: Vec3::new(dir.x * out_spd, -1.15, dir.y * out_spd),
                target_depth,
                age: 0.0,
                max_age: 28.0,
                pulse: 1.0,
                spin_seed,
                active: true,
            };
        }
    }

    fn alloc_pellet_slot(&mut self) -> usize {
        for i in 0..MAX_PELLETS {
            let idx = (self.pellet_cursor + i) % MAX_PELLETS;
            if !self.pellets[idx].active {
                self.pellet_cursor = (idx + 1) % MAX_PELLETS;
                return idx;
            }
        }
        let idx = self.pellet_cursor;
        self.pellet_cursor = (idx + 1) % MAX_PELLETS;
        idx
    }

    fn spawn_bubble(&mut self, pos: Vec3, radius: f32) {
        let slot = self.bubble_cursor;
        self.bubble_cursor = (self.bubble_cursor + 1) % MAX_BUBBLES;
        let wobble_seed = self.next_rand();
        let rise_speed = self.rand_range(0.42, 0.78);
        self.bubbles[slot] = PondBubble {
            pos,
            rise_speed,
            radius,
            wobble_seed,
            age: 0.0,
            glass_cling: 0.0,
            active: true,
        };
    }

    fn spawn_pond_ripple(
        &mut self,
        origin_xz: Vec2,
        kind: u8,
        speed: f32,
        max_age: f32,
        strength: f32,
    ) {
        let slot = self.ripple_cursor;
        self.ripple_cursor = (self.ripple_cursor + 1) % MAX_POND_RIPPLES;
        self.pond_ripples[slot] = PondRipple {
            origin_xz,
            age: 0.0,
            max_age,
            speed,
            strength,
            kind,
            prev_radius: 0.0,
            echo_count: 0,
            active: true,
        };
    }

    fn find_habitat_spot(&self, center: Vec2, preferred_angle: f32) -> Vec2 {
        let offsets = [0.0, 0.45, -0.45, 0.95, -0.95, 1.5, -1.5, 2.2];
        for r in [0.95_f32, 1.35, 1.75] {
            for &da in &offsets {
                let a = preferred_angle + da;
                let candidate = center + Vec2::new(a.cos(), -a.sin()) * r;
                let clear = self
                    .habitats
                    .iter()
                    .all(|h| h.pos_xz.distance(candidate) >= 1.05);
                if clear {
                    return candidate;
                }
            }
        }
        center + Vec2::new(preferred_angle.cos(), -preferred_angle.sin()) * 1.4
    }
}

impl Default for WorldState {
    fn default() -> Self {
        Self::new()
    }
}

fn wrap_angle(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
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
    fn starter_pond_is_immediately_alive() {
        let world = WorldState::new();
        assert!(
            world.creatures.len() >= 3,
            "mystery pond should start with welcoming starter fish"
        );
        assert!(
            world.creatures.iter().all(|c| c.pos.y < -0.2),
            "all pond creatures must swim beneath the glass pane"
        );
        assert!(
            !world.habitats.is_empty(),
            "pond should start with a subtle habitat reference for depth parallax"
        );
    }

    #[test]
    fn all_six_faces_populate_distinct_pond_elements() {
        let mut world = WorldState::new();
        let initial_koi = world
            .creatures
            .iter()
            .filter(|c| c.kind == CreatureKind::Koi)
            .count();
        let initial_minnows = world
            .creatures
            .iter()
            .filter(|c| c.kind == CreatureKind::Minnow)
            .count();
        let initial_habitats = world.habitats.len();

        // Face 1: Drops food shower beneath the glass.
        world.on_die_settled(1, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);
        assert_eq!(world.active_pellet_count(), 7);

        // Face 2: Spawns Twin Koi.
        world.on_die_settled(2, Vec3::new(2.0, 0.5, 0.0), 0.0, Vec2::X);
        assert_eq!(
            world
                .creatures
                .iter()
                .filter(|c| c.kind == CreatureKind::Koi)
                .count(),
            initial_koi + 2
        );

        // Face 3: Spawns a school of 3 Minnows.
        world.on_die_settled(3, Vec3::new(4.0, 0.5, 0.0), 0.0, Vec2::X);
        assert_eq!(
            world
                .creatures
                .iter()
                .filter(|c| c.kind == CreatureKind::Minnow)
                .count(),
            initial_minnows + 3
        );

        // Face 4: Sprouts a Lily Pad & Kelp sanctuary.
        world.on_die_settled(4, Vec3::new(2.0, 0.5, 2.5), 0.0, Vec2::X);
        assert_eq!(world.habitats.len(), initial_habitats + 1);

        // Face 5: Spawns a Paddling Pond Turtle.
        world.on_die_settled(5, Vec3::new(-2.0, 0.5, 1.0), 0.0, Vec2::X);
        assert_eq!(
            world
                .creatures
                .iter()
                .filter(|c| c.kind == CreatureKind::Turtle)
                .count(),
            1
        );

        // Face 6: Summons Giant Mystery Leviathan + 3 royal pellets + Grand Call Wave.
        world.on_die_settled(6, Vec3::new(0.0, 0.5, -2.5), 0.0, Vec2::X);
        assert_eq!(
            world
                .creatures
                .iter()
                .filter(|c| c.kind == CreatureKind::Leviathan)
                .count(),
            1
        );
        assert_eq!(world.active_pellet_count(), 10);
        assert!(world.pond_ripples.iter().any(|r| r.active && r.kind == 2));
    }

    #[test]
    fn fish_swarm_to_dropped_food_and_grow_plumper() {
        let mut world = WorldState::new();
        // Add extra koi nearby and drop a Face-1 food shower right at the origin.
        world.on_die_settled(2, Vec3::new(0.8, 0.5, 0.4), 0.0, Vec2::X);
        world.on_die_settled(1, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);
        assert_eq!(world.active_pellet_count(), 7);

        let mut eaten_events = 0usize;
        for _ in 0..360 {
            let evs = world.update(1.0 / 60.0, Vec3::new(0.0, 0.5, 0.0), true, 0.0, &[]);
            for ev in evs {
                if matches!(ev, WorldEvent::FoodEaten { .. }) {
                    eaten_events += 1;
                }
            }
        }

        assert!(
            world.active_pellet_count() < 7,
            "creatures should swarm and eat dropped food pellets"
        );
        assert!(eaten_events > 0, "eating food should emit FoodEaten events");
        assert!(
            world
                .creatures
                .iter()
                .any(|c| c.meals_eaten > 0 && c.growth > 1.05),
            "fed creatures should grow visibly plumper"
        );
    }

    #[test]
    fn creatures_follow_the_die_as_it_travels_across_glass() {
        let mut world = WorldState::new();
        let far_die = Vec3::new(8.0, 0.5, 0.0);
        // Drop a snack at the new die spot to build affinity and draw the pond over.
        world.on_die_settled(1, far_die, 0.0, Vec2::X);

        let initial_avg_dist: f32 = world
            .creatures
            .iter()
            .map(|c| Vec2::new(c.pos.x, c.pos.z).distance(Vec2::new(far_die.x, far_die.z)))
            .sum::<f32>()
            / world.creatures.len() as f32;

        for _ in 0..300 {
            world.update(1.0 / 60.0, far_die, true, 0.0, &[]);
        }

        let final_avg_dist: f32 = world
            .creatures
            .iter()
            .map(|c| Vec2::new(c.pos.x, c.pos.z).distance(Vec2::new(far_die.x, far_die.z)))
            .sum::<f32>()
            / world.creatures.len() as f32;

        assert!(
            final_avg_dist < initial_avg_dist - 2.0,
            "pond creatures should swim toward the die (start={initial_avg_dist:.2}, end={final_avg_dist:.2})"
        );
    }

    #[test]
    fn creature_heading_matches_model_matrix_forward_axis() {
        let mut world = WorldState::new();
        world.on_die_settled(2, Vec3::new(0.0, 0.5, 0.0), 0.7, Vec2::X);
        let c = world.creatures.last().expect("spawned koi");
        let m = c.model_matrix();
        let world_x = m.transform_vector3(Vec3::X).normalize();
        let fwd = c.forward_xz();
        assert!((world_x.x - fwd.x).abs() < 0.05);
        assert!((world_x.z - fwd.y).abs() < 0.05);
    }

    #[test]
    fn face_six_pond_call_wave_echoes_across_inhabitants() {
        let mut world = WorldState::new();
        world.on_die_settled(4, Vec3::new(1.5, 0.5, 0.0), 0.0, Vec2::X);
        for _ in 0..25 {
            world.update(1.0 / 60.0, Vec3::new(3.0, 0.5, 0.0), true, 0.0, &[]);
        }
        world.on_die_settled(6, Vec3::new(3.0, 0.5, 0.0), 0.0, Vec2::X);

        let mut echoes = 0usize;
        for _ in 0..140 {
            let evs = world.update(1.0 / 60.0, Vec3::new(3.0, 0.5, 0.0), true, 0.0, &[]);
            for ev in evs {
                if matches!(ev, WorldEvent::PondCallEcho { .. }) {
                    echoes += 1;
                }
            }
        }
        assert!(
            echoes >= 2,
            "Face-6 pond call wave should echo across existing pond life, got {echoes}"
        );
    }
}
