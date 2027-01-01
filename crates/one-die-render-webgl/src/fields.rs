//! GPU copies of the scene's terrain fields.

use js_sys::Float32Array;
use one_die_scene::FieldFrame;
use web_sys::{WebGl2RenderingContext as GL, WebGlTexture};

/// A float texture holding one toroidal terrain field, kept current from [`FieldFrame`] patches.
pub(crate) struct FieldTexture {
    texture: WebGlTexture,
    resolution: u32,
    channels: u32,
    format: u32,
}

impl FieldTexture {
    /// Allocates a `resolution`-square float texture with `channels` (1 or 2) floats per texel.
    pub(crate) fn new(gl: &GL, resolution: u32, channels: u32) -> Result<Self, String> {
        let (internal_format, format) = match channels {
            1 => (GL::R32F, GL::RED),
            2 => (GL::RG32F, GL::RG),
            other => return Err(format!("unsupported terrain field channel count {other}")),
        };
        let texture = gl
            .create_texture()
            .ok_or("failed to create terrain field texture")?;
        gl.bind_texture(GL::TEXTURE_2D, Some(&texture));
        let side = resolution.cast_signed();
        gl.tex_storage_2d(GL::TEXTURE_2D, 1, internal_format, side, side);
        // Shaders read texels directly and interpolate themselves, so no float filtering
        // extension is needed.
        for (param, value) in [
            (GL::TEXTURE_MIN_FILTER, GL::NEAREST),
            (GL::TEXTURE_MAG_FILTER, GL::NEAREST),
            (GL::TEXTURE_WRAP_S, GL::REPEAT),
            (GL::TEXTURE_WRAP_T, GL::REPEAT),
        ] {
            gl.tex_parameteri(GL::TEXTURE_2D, param, value.cast_signed());
        }
        Ok(Self {
            texture,
            resolution,
            channels,
            format,
        })
    }

    /// Binds the field to texture `unit` and writes this frame's patches into it.
    pub(crate) fn update(&self, gl: &GL, unit: u32, frame: &FieldFrame) -> Result<(), String> {
        if frame.grid.resolution != self.resolution || frame.grid.channels != self.channels {
            return Err(format!(
                "terrain field layout changed: texture is {}x{}, frame is {}x{}",
                self.resolution, self.channels, frame.grid.resolution, frame.grid.channels
            ));
        }
        gl.active_texture(GL::TEXTURE0 + unit);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.texture));
        for patch in &frame.patches {
            let texels = Float32Array::from(patch.texels.as_slice());
            gl.tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_array_buffer_view(
                GL::TEXTURE_2D,
                0,
                patch.x.cast_signed(),
                patch.y.cast_signed(),
                patch.width.cast_signed(),
                patch.height.cast_signed(),
                self.format,
                GL::FLOAT,
                Some(&texels),
            )
            .map_err(|err| format!("terrain field upload failed: {err:?}"))?;
        }
        Ok(())
    }
}
