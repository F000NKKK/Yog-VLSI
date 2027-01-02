//! Drawing what the server sends on the Displays' faces.
use std::time::{Duration, Instant};
use yog_api::sync::{LazyLock, Mutex};
use yog_api::yog_ids::time::TICKS_PER_SECOND;

use yog_api::core::BlockPos;
use yog_api::gfx_core::{
    DataType, DrawMode, TEXTURED_QUAD_BYTES, TEXTURED_QUAD_VERTICES, TEXTURED_VERTEX_STRIDE,
    TEXTURED_VERTEX_UV_OFFSET, textured_quad_bytes,
};
use yog_api::gfx_gl::{Attrib, Buffer, ShaderProgram, VertexArray};
use yog_api::graphics::Vec3;

use yog_api::{GfxContext, Registry};

use super::{FRAME_CHANNEL, Frame, Key};
use yog_script_native::YsDisplaySurface;

#[cfg(test)]
mod tests;

mod frames;
use crate::gpu;
use frames::DisplayFrames;

/// How often a turning picture is drawn again.
const REDRAW_EVERY: Duration = Duration::from_millis(33);

struct Gl {
    program: ShaderProgram,
    vao: VertexArray,
    vbo: Buffer,
}

static SHOWN: LazyLock<Mutex<DisplayFrames>> = LazyLock::new(Default::default);
static GL: Mutex<Option<Gl>> = Mutex::new(None);

const VERT: &str = "#version 330 core
layout(location = 0) in vec3 pos;
layout(location = 1) in vec2 uv;
uniform mat4 view_proj;
out vec2 v_uv;
void main() {
v_uv = uv;
gl_Position = view_proj * vec4(pos, 1.0);
}";
const FRAG: &str = "#version 330 core
in vec2 v_uv;
uniform sampler2D screen;
out vec4 color;
void main() {
color = texture(screen, v_uv);
}";

fn received(frame: Frame) {
    SHOWN.lock().receive(frame, Instant::now());
}

fn local_state() -> Option<yog_api::core::LocalState> {
    yog_api::call(&yog_api::event::client::local::State {}).flatten()
}

fn render(gfx: &GfxContext) {
    let mut shown = SHOWN.lock();
    if !shown.visible.is_empty() {
        // The SDK call enters the host. Do not hold the cache lock across it,
        // and avoid a host call in every frame when no displays are visible.
        drop(shown);
        let state = local_state();
        shown = SHOWN.lock();
        shown.retain_dimension(state.as_ref().map(|state| state.dimension.as_str()));
    }
    let now = Instant::now();
    shown.expire(now);
    // Texture handles must be deleted on the graphics thread, even if the
    // last display was removed by a packet before this render.
    for texture in shown.retired.drain(..) {
        gfx.delete_texture(texture);
    }
    if shown.visible.is_empty() {
        return;
    }
    let mut gl = GL.lock();
    if gl.is_none() {
        let Ok(program) = gfx.create_shader(VERT, FRAG) else {
            return;
        };
        let vao = gfx.create_vao();
        let vbo = gfx.create_buffer();
        vbo.upload_bytes(gfx, &[0u8; TEXTURED_QUAD_BYTES], true);
        let attrib = |index, components, offset| Attrib {
            index,
            components,
            dtype: DataType::F32,
            normalized: false,
            stride: TEXTURED_VERTEX_STRIDE,
            offset,
        };
        vao.attrib(gfx, &vbo, attrib(0, 3, 0));
        vao.attrib(gfx, &vbo, attrib(1, 2, TEXTURED_VERTEX_UV_OFFSET));
        *gl = Some(Gl { program, vao, vbo });
    }
    let Some(gl) = gl.as_ref() else { return };
    let cam = Vec3::from_array(gfx.camera_pos());
    gl.program.uniform_mat4(gfx, "view_proj", &gfx.view_proj());
    gl.program.uniform_1i(gfx, "screen", 0);
    gfx.set_depth(true, true);
    gfx.set_blend(false, 0, 0);
    for s in shown.visible.values_mut() {
        let stale = match s.drawn {
            None => true,
            Some(at) => s.spins && now - at >= REDRAW_EVERY,
        };
        if stale {
            let ticks = s.frame.age as f32
                + now
                    .saturating_duration_since(s.heard_at_creation)
                    .as_secs_f32()
                    * TICKS_PER_SECOND as f32;
            let (w, h, pixels) = gpu::render(&s.frame.ops, ticks);
            if let Some(t) = s.texture.take() {
                gfx.delete_texture(t);
            }
            s.texture = Some(gfx.create_texture_rgba(w as u32, h as u32, &pixels, false));
            s.aspect = w as f32 / h as f32;
            s.drawn = Some(now);
        }
        let Some(texture) = &s.texture else { continue };
        let size = s.frame.size as f32;
        let (x, y, z) = s.frame.pos;
        let surface = YsDisplaySurface::ys_OnFace(
            BlockPos { x, y, z },
            s.frame.facing.word(),
            size,
            size / s.aspect,
        );
        let data = textured_quad_bytes(
            surface.ys_Origin(),
            surface.ys_Right(),
            surface.ys_Up(),
            cam,
        );
        gl.vbo.subdata_bytes(gfx, 0, &data);
        gfx.bind_texture(0, texture);
        gfx.draw_arrays(
            &gl.vao,
            &gl.program,
            DrawMode::Triangles,
            0,
            TEXTURED_QUAD_VERTICES,
        );
    }
}

pub fn register(registry: &mut Registry) {
    registry.on_client_packet(FRAME_CHANNEL, |ev| {
        if let Ok(frame) = yog_api::yog_data::read_bytes::<Frame>(&ev.payload) {
            received(frame);
        }
    });
    registry.on::<yog_api::event::client::game::Tick, _>(|_, _| {
        // Clear an old world even when no world-render callbacks are issued.
        let has_frames = SHOWN.lock().has_cached_frames();
        if has_frames && local_state().is_none() {
            SHOWN.lock().retain_dimension(None);
        }
        true
    });
    registry.on_world_render(render);
}
