//! Pond creatures.

use glam::Vec3;

use crate::builder::{x_ring, MeshBuilder};
use crate::materials::{MAT_CHARCOAL, MAT_COBALT, MAT_LUMINOUS, MAT_STOCK, MAT_VERMILION};
use crate::mesh::CpuMesh;

/// Native Pond Inhabitant: Sculpted Origami Calico Koi (facing `+X`, ivory stock with bold vermilion patches & swept fins).
#[must_use]
pub(crate) fn build_koi_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    let rings = [
        x_ring(0.32, 0.075, -0.065, 0.115),  // head crown
        x_ring(0.14, 0.125, -0.100, 0.165),  // plump shoulders
        x_ring(-0.08, 0.115, -0.090, 0.135), // mid-saddle
        x_ring(-0.28, 0.068, -0.055, 0.068), // tail taper
        x_ring(-0.42, 0.036, -0.030, 0.028), // peduncle
    ];
    let top_mats = [MAT_VERMILION, MAT_STOCK, MAT_VERMILION, MAT_COBALT];
    let bot_mats = [MAT_STOCK, MAT_STOCK, MAT_STOCK, MAT_STOCK];

    b.loft_x_rings(&rings, &top_mats, &bot_mats);
    b.cap_x_ring(
        rings[0],
        Vec3::new(0.45, 0.01, 0.0),
        true,
        MAT_STOCK,
        MAT_STOCK,
    );
    b.cap_x_ring(
        rings[4],
        Vec3::new(-0.46, 0.0, 0.0),
        false,
        MAT_VERMILION,
        MAT_STOCK,
    );

    // Expressive charcoal eyes on both sides of the snout.
    b.tiny_octa(Vec3::new(0.33, 0.038, 0.088), 0.026, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.33, 0.038, -0.088), 0.026, MAT_CHARCOAL);

    // Graceful swept pectoral fins (left +Z and right -Z).
    for sign in [1.0_f32, -1.0] {
        let root_f = Vec3::new(0.20, -0.01, sign * 0.13);
        let root_b = Vec3::new(0.02, -0.02, sign * 0.13);
        let mid_out = Vec3::new(0.04, -0.03, sign * 0.34);
        let tip = Vec3::new(-0.15, -0.04, sign * 0.27);
        b.fin_quad(root_f, mid_out, tip, root_b, MAT_STOCK, MAT_VERMILION);
    }

    // Upright sculpted vermilion dorsal fin ridge.
    b.fin_quad(
        Vec3::new(0.14, 0.115, 0.0),
        Vec3::new(0.02, 0.225, 0.0),
        Vec3::new(-0.20, 0.185, 0.0),
        Vec3::new(-0.18, 0.085, 0.0),
        MAT_VERMILION,
        MAT_VERMILION,
    );

    // Sweeping forked origami koi tail fin!
    let t_root = Vec3::new(-0.40, 0.0, 0.0);
    let t_mid = Vec3::new(-0.52, 0.0, 0.0);
    let t_up = Vec3::new(-0.68, 0.12, 0.09);
    let t_dn = Vec3::new(-0.68, -0.06, -0.09);
    let t_up_l = Vec3::new(-0.68, 0.12, -0.09);
    let t_dn_l = Vec3::new(-0.68, -0.06, 0.09);
    b.fin_tri(t_root, t_up, t_mid, MAT_VERMILION, MAT_STOCK);
    b.fin_tri(t_root, t_up_l, t_mid, MAT_VERMILION, MAT_STOCK);
    b.fin_tri(t_root, t_mid, t_dn, MAT_STOCK, MAT_VERMILION);
    b.fin_tri(t_root, t_mid, t_dn_l, MAT_STOCK, MAT_VERMILION);

    b.build()
}

/// Native Pond Inhabitant: Zippy Schooling Minnow / Tadpole (facing `+X`, deep cobalt back, ivory belly, vermilion tail flick).
#[must_use]
pub(crate) fn build_minnow_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    let rings = [
        x_ring(0.16, 0.055, -0.048, 0.082),
        x_ring(0.04, 0.068, -0.056, 0.090),
        x_ring(-0.10, 0.045, -0.038, 0.048),
        x_ring(-0.22, 0.022, -0.018, 0.018),
    ];
    let top_mats = [MAT_COBALT, MAT_COBALT, MAT_CHARCOAL];
    let bot_mats = [MAT_STOCK, MAT_STOCK, MAT_COBALT];

    b.loft_x_rings(&rings, &top_mats, &bot_mats);
    b.cap_x_ring(
        rings[0],
        Vec3::new(0.25, 0.005, 0.0),
        true,
        MAT_COBALT,
        MAT_STOCK,
    );
    b.cap_x_ring(
        rings[3],
        Vec3::new(-0.25, 0.0, 0.0),
        false,
        MAT_CHARCOAL,
        MAT_COBALT,
    );

    // Cute bright eyes on plump tadpole-minnow head.
    b.tiny_octa(Vec3::new(0.16, 0.026, 0.068), 0.020, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.16, 0.026, -0.068), 0.020, MAT_CHARCOAL);

    // Tiny darting side fins.
    for sign in [1.0_f32, -1.0] {
        b.fin_tri(
            Vec3::new(0.07, -0.01, sign * 0.08),
            Vec3::new(-0.04, -0.02, sign * 0.19),
            Vec3::new(-0.06, -0.01, sign * 0.06),
            MAT_STOCK,
            MAT_COBALT,
        );
    }

    // Lively vermilion-tipped darting tail fin.
    b.fin_tri(
        Vec3::new(-0.21, 0.0, 0.0),
        Vec3::new(-0.38, 0.065, 0.0),
        Vec3::new(-0.35, -0.055, 0.0),
        MAT_VERMILION,
        MAT_COBALT,
    );

    b.build()
}

/// Native Pond Inhabitant: Charming Domed-Shell Pond Turtle (facing `+X`, 4 paddling flippers animated in Mode 2).
#[must_use]
pub(crate) fn build_turtle_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Domed hexagonal carapace: ivory underside rim, cobalt faceted plates, vermilion dorsal crest!
    let sides = 6usize;
    let step = std::f32::consts::TAU / sides as f32;
    let shell_pt = |i: usize, rx: f32, rz: f32, y: f32| {
        let a = (i as f32) * step;
        Vec3::new(a.cos() * rx, y, -a.sin() * rz)
    };
    let top_center = Vec3::new(0.0, 0.185, 0.0);
    let bot_center = Vec3::new(0.0, -0.075, 0.0);

    for i in 0..sides {
        let next = (i + 1) % sides;
        let rim0 = shell_pt(i, 0.29, 0.24, 0.0);
        let rim1 = shell_pt(next, 0.29, 0.24, 0.0);
        let mid0 = shell_pt(i, 0.20, 0.165, 0.115);
        let mid1 = shell_pt(next, 0.20, 0.165, 0.115);
        let low0 = shell_pt(i, 0.23, 0.19, -0.05);
        let low1 = shell_pt(next, 0.23, 0.19, -0.05);

        // Upper carapace facets (cobalt sides + vermilion crown plates along front/back ridge).
        let crown_mat = if i == 0 || i == 2 || i == 3 || i == 5 {
            MAT_VERMILION
        } else {
            MAT_COBALT
        };
        b.quad(rim0, rim1, mid1, mid0, MAT_COBALT);
        b.tri(mid0, mid1, top_center, crown_mat);

        // Warm ivory plastron belly & rim lip.
        b.quad(low0, low1, rim1, rim0, MAT_STOCK);
        b.tri(bot_center, low1, low0, MAT_STOCK);
    }

    // Cute poking-out faceted turtle head at `+X`.
    let head_rings = [
        x_ring(0.44, 0.055, -0.025, 0.068),
        x_ring(0.35, 0.062, -0.032, 0.075),
        x_ring(0.24, 0.048, -0.030, 0.055),
    ];
    b.loft_x_rings(
        &head_rings,
        &[MAT_STOCK, MAT_STOCK],
        &[MAT_STOCK, MAT_STOCK],
    );
    b.cap_x_ring(
        head_rings[0],
        Vec3::new(0.50, 0.015, 0.0),
        true,
        MAT_STOCK,
        MAT_STOCK,
    );
    b.tiny_octa(Vec3::new(0.43, 0.038, 0.058), 0.022, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.43, 0.038, -0.058), 0.022, MAT_CHARCOAL);

    // Little pointed tail at `-X`.
    let tail_base = x_ring(-0.26, 0.018, -0.022, 0.032);
    b.cap_x_ring(
        tail_base,
        Vec3::new(-0.39, -0.01, 0.0),
        false,
        MAT_CHARCOAL,
        MAT_STOCK,
    );

    // 4 broad diamond paddling flippers extending out to |z| = 0.44 (animated by Mode 2!).
    for sign in [1.0_f32, -1.0] {
        // Front flipper
        let f_in_f = Vec3::new(0.20, -0.01, sign * 0.16);
        let f_in_b = Vec3::new(0.05, -0.02, sign * 0.16);
        let f_mid = Vec3::new(0.22, -0.015, sign * 0.34);
        let f_tip = Vec3::new(0.07, -0.03, sign * 0.45);
        b.fin_quad(f_in_f, f_mid, f_tip, f_in_b, MAT_STOCK, MAT_COBALT);

        // Rear flipper
        let r_in_f = Vec3::new(-0.10, -0.015, sign * 0.15);
        let r_in_b = Vec3::new(-0.23, -0.02, sign * 0.14);
        let r_mid = Vec3::new(-0.18, -0.025, sign * 0.32);
        let r_tip = Vec3::new(-0.32, -0.035, sign * 0.36);
        b.fin_quad(r_in_f, r_mid, r_tip, r_in_b, MAT_COBALT, MAT_STOCK);
    }

    b.build()
}

/// Native Deep Basin Inhabitant: Giant Whiskered Mystery Carp / Royal Pond Leviathan (facing `+X`).
#[must_use]
pub(crate) fn build_leviathan_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    let rings = [
        x_ring(0.56, 0.115, -0.095, 0.185),  // broad noble snout
        x_ring(0.28, 0.185, -0.145, 0.255),  // massive shoulders
        x_ring(-0.04, 0.175, -0.135, 0.220), // royal mid-body
        x_ring(-0.34, 0.125, -0.095, 0.145), // rear taper
        x_ring(-0.58, 0.068, -0.055, 0.068), // tail base
        x_ring(-0.74, 0.042, -0.036, 0.035), // peduncle
    ];
    let top_mats = [
        MAT_VERMILION,
        MAT_STOCK,
        MAT_VERMILION,
        MAT_STOCK,
        MAT_VERMILION,
    ];
    let bot_mats = [MAT_STOCK, MAT_STOCK, MAT_STOCK, MAT_COBALT, MAT_STOCK];

    b.loft_x_rings(&rings, &top_mats, &bot_mats);
    b.cap_x_ring(
        rings[0],
        Vec3::new(0.74, 0.01, 0.0),
        true,
        MAT_VERMILION,
        MAT_STOCK,
    );
    b.cap_x_ring(
        rings[5],
        Vec3::new(-0.80, 0.0, 0.0),
        false,
        MAT_VERMILION,
        MAT_STOCK,
    );

    // Bold eyes & royal cobalt forehead diamond.
    b.tiny_octa(Vec3::new(0.54, 0.065, 0.145), 0.038, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.54, 0.065, -0.145), 0.038, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.46, 0.135, 0.0), 0.048, MAT_COBALT);

    // Sweeping twin catfish/carp whisker barbels curving gracefully back from the snout!
    for sign in [1.0_f32, -1.0] {
        let w0 = Vec3::new(0.64, 0.00, sign * 0.12);
        let w1 = Vec3::new(0.56, 0.02, sign * 0.34);
        let w2 = Vec3::new(0.32, 0.01, sign * 0.46);
        let w0b = Vec3::new(0.58, -0.02, sign * 0.12);
        let w1b = Vec3::new(0.50, -0.01, sign * 0.30);
        b.fin_quad(w0, w1, w1b, w0b, MAT_CHARCOAL, MAT_CHARCOAL);
        b.fin_tri(w1, w2, w1b, MAT_VERMILION, MAT_CHARCOAL);
    }

    // Wide flowing wing-like pectoral fins.
    for sign in [1.0_f32, -1.0] {
        let r0 = Vec3::new(0.34, -0.02, sign * 0.21);
        let r1 = Vec3::new(0.06, -0.03, sign * 0.20);
        let m0 = Vec3::new(0.14, -0.04, sign * 0.54);
        let tip = Vec3::new(-0.22, -0.05, sign * 0.46);
        b.fin_quad(r0, m0, tip, r1, MAT_VERMILION, MAT_STOCK);
    }

    // Tall royal cobalt-and-vermilion dorsal ridge.
    b.fin_quad(
        Vec3::new(0.28, 0.175, 0.0),
        Vec3::new(0.08, 0.345, 0.0),
        Vec3::new(-0.34, 0.285, 0.0),
        Vec3::new(-0.30, 0.120, 0.0),
        MAT_COBALT,
        MAT_VERMILION,
    );

    // Grand sweeping double-lobed ribbon tail!
    let t_root = Vec3::new(-0.72, 0.0, 0.0);
    let t_mid = Vec3::new(-0.92, 0.0, 0.0);
    let upper_left = Vec3::new(-1.18, 0.18, 0.15);
    let upper_right = Vec3::new(-1.18, 0.18, -0.15);
    let lower_left = Vec3::new(-1.14, -0.10, 0.14);
    let lower_right = Vec3::new(-1.14, -0.10, -0.14);
    b.fin_tri(t_root, upper_left, t_mid, MAT_VERMILION, MAT_STOCK);
    b.fin_tri(t_root, upper_right, t_mid, MAT_VERMILION, MAT_STOCK);
    b.fin_tri(t_root, t_mid, lower_left, MAT_STOCK, MAT_VERMILION);
    b.fin_tri(t_root, t_mid, lower_right, MAT_STOCK, MAT_VERMILION);

    b.build()
}

/// Native Deep-Water Inhabitant: Luminous Lantern Fish (facing `+X`, delicate veil fins & glowing bio-lantern lure).
#[must_use]
pub(crate) fn build_lantern_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    let rings = [
        x_ring(0.24, 0.072, -0.068, 0.095),
        x_ring(0.08, 0.118, -0.105, 0.125),
        x_ring(-0.10, 0.095, -0.088, 0.092),
        x_ring(-0.26, 0.048, -0.044, 0.042),
        x_ring(-0.38, 0.025, -0.022, 0.020),
    ];
    let top_mats = [MAT_COBALT, MAT_STOCK, MAT_LUMINOUS, MAT_COBALT];
    let bot_mats = [MAT_LUMINOUS, MAT_LUMINOUS, MAT_STOCK, MAT_STOCK];

    b.loft_x_rings(&rings, &top_mats, &bot_mats);
    b.cap_x_ring(
        rings[0],
        Vec3::new(0.35, 0.008, 0.0),
        true,
        MAT_STOCK,
        MAT_LUMINOUS,
    );
    b.cap_x_ring(
        rings[4],
        Vec3::new(-0.42, 0.0, 0.0),
        false,
        MAT_LUMINOUS,
        MAT_STOCK,
    );

    // Expressive dark eyes + glowing lateral flank ember gems.
    b.tiny_octa(Vec3::new(0.25, 0.036, 0.078), 0.024, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.25, 0.036, -0.078), 0.024, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.06, -0.015, 0.118), 0.028, MAT_LUMINOUS);
    b.tiny_octa(Vec3::new(0.06, -0.015, -0.118), 0.028, MAT_LUMINOUS);

    // Graceful arching forehead filament & suspended glowing lantern orb ahead of the snout!
    let f0 = Vec3::new(0.22, 0.082, 0.0);
    let f1 = Vec3::new(0.34, 0.175, 0.0);
    let f2 = Vec3::new(0.47, 0.125, 0.0);
    b.fin_tri(
        f0,
        f1,
        f0 + Vec3::new(0.04, -0.015, 0.0),
        MAT_CHARCOAL,
        MAT_CHARCOAL,
    );
    b.fin_tri(
        f1,
        f2,
        f1 + Vec3::new(0.02, -0.022, 0.0),
        MAT_CHARCOAL,
        MAT_CHARCOAL,
    );
    b.tiny_octa(Vec3::new(0.48, 0.105, 0.0), 0.056, MAT_LUMINOUS);

    // Flowing translucent pectoral veil fins.
    for sign in [1.0_f32, -1.0] {
        let root_f = Vec3::new(0.14, -0.015, sign * 0.10);
        let root_b = Vec3::new(-0.04, -0.025, sign * 0.09);
        let mid_out = Vec3::new(-0.02, -0.04, sign * 0.30);
        let tip = Vec3::new(-0.24, -0.05, sign * 0.25);
        b.fin_quad(root_f, mid_out, tip, root_b, MAT_STOCK, MAT_LUMINOUS);
    }

    // Tall sweeping lantern-tipped dorsal ribbon fin.
    b.fin_quad(
        Vec3::new(0.10, 0.112, 0.0),
        Vec3::new(-0.04, 0.255, 0.0),
        Vec3::new(-0.30, 0.215, 0.0),
        Vec3::new(-0.20, 0.068, 0.0),
        MAT_LUMINOUS,
        MAT_STOCK,
    );

    // Long, ethereal forked veil tail fin catching light in the dark water.
    let t_root = Vec3::new(-0.36, 0.0, 0.0);
    let t_mid = Vec3::new(-0.50, 0.0, 0.0);
    let t_up = Vec3::new(-0.76, 0.16, 0.06);
    let t_up_r = Vec3::new(-0.76, 0.16, -0.06);
    let t_dn = Vec3::new(-0.74, -0.14, -0.06);
    let t_dn_r = Vec3::new(-0.74, -0.14, 0.06);
    b.fin_tri(t_root, t_up, t_mid, MAT_LUMINOUS, MAT_STOCK);
    b.fin_tri(t_root, t_up_r, t_mid, MAT_LUMINOUS, MAT_STOCK);
    b.fin_tri(t_root, t_mid, t_dn, MAT_STOCK, MAT_LUMINOUS);
    b.fin_tri(t_root, t_mid, t_dn_r, MAT_STOCK, MAT_LUMINOUS);

    b.build()
}
