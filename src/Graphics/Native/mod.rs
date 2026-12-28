//! The Display's GPU: a screen of up to 1024 × 1024 pixels behind 16-bit
//! registers written over a digital bus a byte at a time (`display.rs` reads
//! the bus; this is what the writes do).
//!
//! A write is `REG ← DATA`, a byte. A register's high byte is what was
//! written to [`reg::HIGH`] just before; without one the byte stands for a
//! small number — sign-extended for the signed registers (coordinates,
//! spins), so an 8-bit machine writes -100 in one go.
//!
//! A program fills a **vertex buffer** (x, y, z — signed 16-bit) and an
//! **index buffer** (16-bit, each a vertex), sets the transform, and draws
//! a range of indices as lines, wire triangles or flat-shaded faces. Draws
//! go into the back frame; SWAP shows it. Spin registers keep the shown
//! frame turning on their own — every tick, as long as nothing replaces it.
//!
//! Colors are RGB332 bytes (`rrrgggbb`). Turns are in 256ths of a turn.

use yog_api::Schema;
use yog_script_native::{
    YsMeshBufferCursor, YsPerspectiveProjection, YsProjectedVertex, YsRasterTriangle,
    YsRgb332Color, YsRgbaPixel, YsScreenVertex, YsViewTransform,
};

/// The widest and tallest a screen can be, in pixels.
pub const MAX_SIZE: u16 = 1024;
/// A new screen's width and height.
pub const DEFAULT_SIZE: u16 = 256;
/// Vertices and indices the buffers hold.
pub const BUFFER: usize = yog_script_native::YsMeshBufferWindow::k_Capacity as usize;
/// Draw calls a frame keeps (a program that never clears stops adding).
const MAX_OPS: usize = 1024;

pub mod cmd;
mod mesh_snapshot;
#[cfg(test)]
mod mesh_snapshot_tests;
pub mod mode;
pub mod reg;

#[cfg(test)]
mod color_tests;
#[cfg(test)]
mod cursor_tests;
#[cfg(test)]
mod frame_buffer_tests;
#[cfg(test)]
mod lighting_tests;
#[cfg(test)]
mod mesh_window_tests;
#[cfg(test)]
mod projection_tests;
#[cfg(test)]
mod raster_tests;
#[cfg(test)]
mod register_tests;
#[cfg(test)]
mod triangle_tests;

/// A mesh drawn with a transform.
#[derive(Debug, Clone, PartialEq, Schema)]
pub struct Draw {
    pub mode: u16,
    pub color: u8,
    /// Yaw, pitch, roll when drawn; then the spin they gain each tick.
    pub turn: [u16; 3],
    pub spin: [i16; 3],
    pub scale: u16,
    pub vertices: Vec<[i16; 3]>,
    pub indices: Vec<u16>,
}

/// One thing drawn into a frame.
#[derive(Debug, Clone, PartialEq, Schema)]
pub enum Op {
    Clear {
        color: u8,
        width: u16,
        height: u16,
    },
    Pixel {
        x: u16,
        y: u16,
        color: u8,
    },
    Line {
        from: (u16, u16),
        to: (u16, u16),
        color: u8,
    },
    Draw(Draw),
}

/// The GPU's state.
#[derive(Debug, Clone, Schema)]
#[data(default)]
pub struct Gpu {
    pub regs: Vec<u16>,
    /// A high byte waiting for the next write.
    high: Option<u8>,
    pub vertices: Vec<[i16; 3]>,
    pub indices: Vec<u16>,
    vptr: u16,
    /// The coordinate VDATA writes next (0 x, 1 y, 2 z).
    component: u8,
    iptr: u16,
    back: Vec<Op>,
    /// What's shown, and a number that changes when it does.
    pub front: Vec<Op>,
    pub version: u64,
}

fn blank() -> Vec<Op> {
    vec![Op::Clear {
        color: 0,
        width: DEFAULT_SIZE,
        height: DEFAULT_SIZE,
    }]
}

impl Default for Gpu {
    fn default() -> Self {
        let mut regs = vec![0; reg::COUNT_OF];
        regs[reg::COLOR as usize] = 0xFF;
        regs[reg::SCALE as usize] = 32;
        regs[reg::WIDTH as usize] = DEFAULT_SIZE;
        regs[reg::HEIGHT as usize] = DEFAULT_SIZE;
        Gpu {
            regs,
            high: None,
            vertices: vec![[0; 3]; BUFFER],
            indices: vec![0; BUFFER],
            vptr: 0,
            component: 0,
            iptr: 0,
            back: blank(),
            front: blank(),
            version: 0,
        }
    }
}

impl Gpu {
    fn r(&self, r: u8) -> u16 {
        self.regs[r as usize]
    }

    /// `REG ← DATA`: a byte off the bus.
    pub fn write_register(&mut self, r: u8, data: u8) {
        if r == reg::HIGH {
            self.high = Some(data);
            return;
        }
        let value = reg::decode(r, data, self.high.take());
        self.set(r, value);
    }

    /// A register gets a 16-bit value.
    pub fn set(&mut self, r: u8, value: u16) {
        if (r as usize) < reg::COUNT_OF {
            self.regs[r as usize] = value;
        }
        match r {
            reg::CMD => self.command(value),
            reg::VPTR => {
                let cursor = YsMeshBufferCursor::new(
                    i32::from(self.vptr),
                    i32::from(self.component),
                    BUFFER as i32,
                    3,
                )
                .ys_Seek(i32::from(value));
                self.vptr = cursor.ys_Address() as u16;
                self.component = cursor.ys_Component() as u8;
            }
            reg::VDATA => {
                self.vertices[self.vptr as usize][self.component as usize] = value as i16;
                let cursor = YsMeshBufferCursor::new(
                    i32::from(self.vptr),
                    i32::from(self.component),
                    BUFFER as i32,
                    3,
                )
                .ys_Advance();
                self.vptr = cursor.ys_Address() as u16;
                self.component = cursor.ys_Component() as u8;
            }
            reg::IPTR => {
                self.iptr = YsMeshBufferCursor::new(i32::from(self.iptr), 0, BUFFER as i32, 1)
                    .ys_Seek(i32::from(value))
                    .ys_Address() as u16;
            }
            reg::IDATA => {
                let cursor = YsMeshBufferCursor::new(i32::from(self.iptr), 0, BUFFER as i32, 1);
                self.indices[self.iptr as usize] =
                    cursor.ys_Seek(i32::from(value)).ys_Address() as u16;
                self.iptr = cursor.ys_Advance().ys_Address() as u16;
            }
            _ => {}
        }
    }

    /// Copy the two checked contiguous spans from the existing u16 buffer.
    #[inline(always)]
    fn draw_indices(&self) -> Vec<u16> {
        let window = yog_script_native::YsMeshBufferWindow::new(
            i32::from(self.r(reg::FIRST)),
            i32::from(self.r(reg::COUNT)),
        );
        let count = window.ys_Count() as usize;
        // For a few words, scalar indexed loads beat two memcpy calls.
        const DIRECT_INDEX_LIMIT: usize = 4;
        if count <= DIRECT_INDEX_LIMIT {
            return (0..count)
                .map(|offset| self.indices[window.ys_get_Item(offset as i32) as usize])
                .collect();
        }
        let mut indices = Vec::with_capacity(count);
        let start = window.ys_Start() as usize;
        let first = window.ys_FirstLength() as usize;
        let second = window.ys_SecondLength() as usize;
        indices.extend_from_slice(&self.indices[start..start + first]);
        indices.extend_from_slice(&self.indices[..second]);
        indices
    }

    /// Captures only referenced vertices and renumbers indices for transport.
    fn snapshot_draw(&self, indices: Vec<u16>) -> Draw {
        let (vertices, indices) = self.snapshot_mesh(indices);
        Draw {
            mode: self.r(reg::MODE),
            color: self.r(reg::COLOR) as u8,
            turn: [self.r(reg::YAW), self.r(reg::PITCH), self.r(reg::ROLL)],
            spin: [
                self.r(reg::SPIN_YAW) as i16,
                self.r(reg::SPIN_PITCH) as i16,
                self.r(reg::SPIN_ROLL) as i16,
            ],
            scale: self.r(reg::SCALE),
            vertices,
            indices,
        }
    }

    fn command(&mut self, c: u16) {
        let op = match c {
            cmd::CLEAR => {
                self.back.clear();
                let size = |r| self.r(r).clamp(1, MAX_SIZE);
                Op::Clear {
                    color: self.r(reg::BG) as u8,
                    width: size(reg::WIDTH),
                    height: size(reg::HEIGHT),
                }
            }
            cmd::DRAW => Op::Draw(self.snapshot_draw(self.draw_indices())),
            cmd::SWAP => {
                self.front = self.back.clone();
                self.version += 1;
                return;
            }
            cmd::PIXEL => Op::Pixel {
                x: self.r(reg::X),
                y: self.r(reg::Y),
                color: self.r(reg::COLOR) as u8,
            },
            cmd::LINE => Op::Line {
                from: (self.r(reg::X), self.r(reg::Y)),
                to: (self.r(reg::X2), self.r(reg::Y2)),
                color: self.r(reg::COLOR) as u8,
            },
            _ => return,
        };
        if self.back.len() < MAX_OPS {
            self.back.push(op);
        }
    }

    /// A tick: the turns gain their spin, so the next draw goes on from
    /// where the shown one has turned to.
    pub fn tick(&mut self) {
        for (turn, spin) in [
            (reg::YAW, reg::SPIN_YAW),
            (reg::PITCH, reg::SPIN_PITCH),
            (reg::ROLL, reg::SPIN_ROLL),
        ] {
            self.regs[turn as usize] = self.r(turn).wrapping_add(self.r(spin));
        }
    }
}

/// Saturate and serialize the generated channels to the renderer's bytes.
#[inline]
fn rgba_bytes(pixel: YsRgbaPixel) -> [u8; 4] {
    [
        pixel.ys_Red() as u8,
        pixel.ys_Green() as u8,
        pixel.ys_Blue() as u8,
        pixel.ys_Alpha() as u8,
    ]
}

fn rgba(c: u8, light: f32) -> [u8; 4] {
    rgba_bytes(YsRgb332Color::new(i32::from(c)).ys_Decode().ys_Shade(light))
}

/// A screen being drawn: colors and depths.
struct Raster {
    w: i32,
    h: i32,
    px: Vec<[u8; 4]>,
    depth: Vec<f32>,
}

impl Raster {
    fn new(w: u16, h: u16, c: u8) -> Self {
        let n = w as usize * h as usize;
        Raster {
            w: w as i32,
            h: h as i32,
            px: vec![rgba(c, 1.0); n],
            depth: Vec::new(),
        }
    }

    /// Only filled faces need depth. Once materialized, keep its storage
    /// through clears for subsequent faces of the same frame.
    fn ensure_depth(&mut self) {
        if self.depth.is_empty() {
            self.depth.resize(self.px.len(), f32::MIN);
        }
    }

    fn clear(&mut self, color: u8) {
        self.px.fill(rgba(color, 1.0));
        self.depth.fill(f32::MIN);
    }

    fn into_pixels(self) -> Vec<u8> {
        self.px.into_flattened()
    }

    fn put(&mut self, x: i32, y: i32, c: [u8; 4]) {
        if (0..self.w).contains(&x) && (0..self.h).contains(&y) {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    fn line(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), c: [u8; 4]) {
        let segment = yog_script_native::YsRasterSegment::new(x0, y0, x1, y1);
        // Borrow the existing RGBA allocation as bytes, no repacking/scratch.
        segment.ys_Draw(self.px.as_flattened_mut(), self.w, self.h, &c);
    }

    /// A filled triangle of screen points with depths (bigger is nearer).
    #[cfg(test)]
    fn triangle(&mut self, p: [[f32; 3]; 3], c: [u8; 4]) {
        self.paint_triangle(&triangle_model(p), c);
    }

    fn paint_triangle(&mut self, triangle: &YsRasterTriangle, c: [u8; 4]) {
        self.ensure_depth();
        triangle.ys_Draw(
            self.px.as_flattened_mut(),
            &mut self.depth,
            self.w,
            self.h,
            &c,
        );
    }
}

/// A whole turn in the registers' units.
const TURN: f32 = 256.0;

/// The host retains the existing paired binary32 trigonometric operation.
/// Scale, rotation and perspective are executed by the generated models.
fn project_mesh(d: &Draw, turn: [f32; 3], width: i32, height: i32) -> Vec<YsProjectedVertex> {
    let a = |t: f32| t * std::f32::consts::TAU / TURN;
    let (sy, cy) = a(turn[0]).sin_cos();
    let (sp, cp) = a(turn[1]).sin_cos();
    let (sr, cr) = a(turn[2]).sin_cos();
    let transform = YsViewTransform::new(sy, cy, sp, cp, sr, cr, i32::from(d.scale));
    let projection = YsPerspectiveProjection::new(width, height, i32::from(DEFAULT_SIZE));
    d.vertices
        .iter()
        .map(|&[x, y, z]| {
            let view = transform.ys_Transform(i32::from(x), i32::from(y), i32::from(z));
            projection.ys_Project(view)
        })
        .collect()
}

/// Extract the existing rasterizer's screen coordinate representation.
fn screen_point(p: YsScreenVertex) -> [f32; 3] {
    [p.ys_X(), p.ys_Y(), p.ys_Z()]
}

/// A frame as an image `ticks` after it was shown: its width, height and
/// RGBA bytes, rows from the top.
pub fn render(ops: &[Op], ticks: f32) -> (u16, u16, Vec<u8>) {
    let raster = rasterize(ops, ticks);
    (raster.w as u16, raster.h as u16, raster.into_pixels())
}

fn rasterize(ops: &[Op], ticks: f32) -> Raster {
    let (w, h) = ops
        .iter()
        .find_map(|op| match op {
            Op::Clear { width, height, .. } => Some((*width, *height)),
            _ => None,
        })
        .unwrap_or((DEFAULT_SIZE, DEFAULT_SIZE));
    let (w, h) = (w.clamp(1, MAX_SIZE), h.clamp(1, MAX_SIZE));
    // A leading clear is exactly the initial background, including the
    // implicit untouched depth. Avoid writing the entire color buffer twice.
    let (background, remaining) = match ops.split_first() {
        Some((Op::Clear { color, .. }, rest)) => (*color, rest),
        _ => (0, ops),
    };
    let mut r = Raster::new(w, h, background);
    for op in remaining {
        match op {
            Op::Clear { color, .. } => r.clear(*color),
            Op::Pixel { x, y, color } => r.put(*x as i32, *y as i32, rgba(*color, 1.0)),
            Op::Line { from, to, color } => r.line(
                (from.0 as i32, from.1 as i32),
                (to.0 as i32, to.1 as i32),
                rgba(*color, 1.0),
            ),
            Op::Draw(d) => r.mesh(d, ticks),
        }
    }
    r
}

fn triangle_model(p: [[f32; 3]; 3]) -> YsRasterTriangle {
    YsRasterTriangle::new(
        p[0][0], p[0][1], p[0][2], p[1][0], p[1][1], p[1][2], p[2][0], p[2][1], p[2][2],
    )
}

impl Raster {
    /// A draw `ticks` after it was shown: turned by its spin, seen from the
    /// eye, drawn as its mode says.
    fn mesh(&mut self, d: &Draw, ticks: f32) {
        let turn = [0, 1, 2].map(|i| d.turn[i] as f32 + d.spin[i] as f32 * ticks);
        let vertices = project_mesh(d, turn, self.w, self.h);
        let at = |i: u16| vertices.get(i as usize).map(|p| p.ys_Screen());
        let xy = |p: YsScreenVertex| (p.ys_X().round() as i32, p.ys_Y().round() as i32);
        let color = rgba(d.color, 1.0);
        match d.mode {
            mode::LINES => {
                for &[i, j] in d.indices.as_chunks::<2>().0 {
                    if let (Some(a), Some(b)) = (at(i), at(j)) {
                        self.line(xy(a), xy(b), color);
                    }
                }
            }
            mode::WIRE => {
                for &[i, j, k] in d.indices.as_chunks::<3>().0 {
                    if let (Some(a), Some(b), Some(c)) = (at(i), at(j), at(k)) {
                        self.line(xy(a), xy(b), color);
                        self.line(xy(b), xy(c), color);
                        self.line(xy(c), xy(a), color);
                    }
                }
            }
            mode::FACES => self.faces(d, &vertices),
            _ => {}
        }
    }

    /// A draw's triangles that face the eye, lit by how they face the light.
    fn faces(&mut self, d: &Draw, vertices: &[YsProjectedVertex]) {
        let lighting = yog_script_native::YsFaceLighting::new();
        let color = YsRgb332Color::new(i32::from(d.color)).ys_Decode();
        let at = |i: u16| vertices.get(i as usize).copied();
        for &[i, j, k] in d.indices.as_chunks::<3>().0 {
            let (Some(a), Some(b), Some(c)) = (at(i), at(j), at(k)) else {
                continue;
            };
            let (va, vb, vc) = (a.ys_View(), b.ys_View(), c.ys_View());
            let (a, b, c) = (
                screen_point(a.ys_Screen()),
                screen_point(b.ys_Screen()),
                screen_point(c.ys_Screen()),
            );
            let triangle = triangle_model([a, b, c]);
            if !triangle.ys_FacesViewer() {
                continue;
            }
            let shade = lighting.ys_Shade(va, vb, vc);
            self.paint_triangle(&triangle, rgba_bytes(color.ys_Shade(shade)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An RGB332 color byte from its red (0–7), green (0–7), blue (0–3).
    const fn rgb332(r: u8, g: u8, b: u8) -> u8 {
        r << 5 | g << 2 | b
    }

    fn px(img: &(u16, u16, Vec<u8>), x: usize, y: usize) -> [u8; 4] {
        let i = (y * img.0 as usize + x) * 4;
        [img.2[i], img.2[i + 1], img.2[i + 2], img.2[i + 3]]
    }

    fn cube(g: &mut Gpu, half: i8) {
        g.write_register(reg::VPTR, 0);
        for v in [
            [-1, -1, -1],
            [1, -1, -1],
            [1, 1, -1],
            [-1, 1, -1],
            [-1, -1, 1],
            [1, -1, 1],
            [1, 1, 1],
            [-1, 1, 1],
        ] {
            for c in v {
                g.write_register(reg::VDATA, (c * half) as u8);
            }
        }
        g.write_register(reg::IPTR, 0);
        // Counter-clockwise seen from outside.
        let faces = [
            [4, 5, 6],
            [4, 6, 7],
            [1, 0, 3],
            [1, 3, 2],
            [5, 1, 2],
            [5, 2, 6],
            [0, 4, 7],
            [0, 7, 3],
            [7, 6, 2],
            [7, 2, 3],
            [0, 1, 5],
            [0, 5, 4],
        ];
        for f in faces {
            for i in f {
                g.write_register(reg::IDATA, i);
            }
        }
        g.write_register(reg::COUNT, 36);
    }

    fn frame(g: &mut Gpu) {
        g.write_register(reg::CMD, cmd::CLEAR as u8);
        g.write_register(reg::CMD, cmd::DRAW as u8);
        g.write_register(reg::CMD, cmd::SWAP as u8);
    }

    #[test]
    fn a_pixel_and_a_line_land_where_asked() {
        let mut g = Gpu::default();
        g.write_register(reg::BG, rgb332(0, 0, 1));
        g.write_register(reg::CMD, cmd::CLEAR as u8);
        g.write_register(reg::COLOR, rgb332(7, 0, 0));
        g.write_register(reg::X, 10);
        g.write_register(reg::Y, 20);
        g.write_register(reg::CMD, cmd::PIXEL as u8);
        g.write_register(reg::X2, 50);
        g.write_register(reg::Y2, 20);
        g.write_register(reg::CMD, cmd::LINE as u8);
        // Not shown till SWAP.
        assert_eq!(g.front, blank());
        g.write_register(reg::CMD, cmd::SWAP as u8);
        let img = render(&g.front, 0.0);
        assert_eq!(px(&img, 10, 20), [255, 0, 0, 255]);
        assert_eq!(px(&img, 30, 20), [255, 0, 0, 255]);
        assert_eq!(px(&img, 30, 21), [0, 0, 85, 255]);
    }

    #[test]
    fn sixteen_bits_reach_a_big_screen() {
        let mut g = Gpu::default();
        for (r, v) in [
            (reg::WIDTH, 1024u16),
            (reg::HEIGHT, 600),
            (reg::X, 1000),
            (reg::Y, 590),
        ] {
            g.write_register(reg::HIGH, (v >> 8) as u8);
            g.write_register(r, v as u8);
        }
        g.write_register(reg::CMD, cmd::CLEAR as u8);
        g.write_register(reg::CMD, cmd::PIXEL as u8);
        g.write_register(reg::CMD, cmd::SWAP as u8);
        let img = render(&g.front, 0.0);
        assert_eq!((img.0, img.1, img.2.len()), (1024, 600, 1024 * 600 * 4));
        assert_eq!(px(&img, 1000, 590), [255, 255, 255, 255]);
        // A byte alone: small and, for a coordinate, signed.
        g.write_register(reg::VPTR, 0);
        g.write_register(reg::VDATA, -100i8 as u8);
        g.write_register(reg::HIGH, 0x12);
        g.write_register(reg::VDATA, 0x34);
        assert_eq!(&g.vertices[0][..2], &[-100, 0x1234]);
        assert_eq!(g.regs[reg::X as usize], 1000);
    }

    #[test]
    fn a_cube_of_faces_covers_the_middle_and_hides_its_back() {
        let mut g = Gpu::default();
        cube(&mut g, 40);
        g.write_register(reg::MODE, mode::FACES as u8);
        g.write_register(reg::COLOR, rgb332(7, 7, 3));
        frame(&mut g);
        let Op::Draw(d) = &g.front[1] else { panic!() };
        assert_eq!((d.vertices.len(), d.indices.len()), (8, 36));
        let img = render(&g.front, 0.0);
        // Face on: the front face, lit, fills the middle; the corners stay clear.
        let mid = px(&img, 128, 128);
        assert!(mid[0] > 100 && mid == px(&img, 140, 110), "{mid:?}");
        assert_eq!(px(&img, 5, 5), [0, 0, 0, 255]);
        // Turned an eighth about y, two faces show, lit differently.
        g.write_register(reg::YAW, 32);
        frame(&mut g);
        let img = render(&g.front, 0.0);
        assert_ne!(px(&img, 108, 128), px(&img, 148, 128));
    }

    #[test]
    fn spin_turns_the_shown_frame_and_the_registers() {
        let mut g = Gpu::default();
        cube(&mut g, 40);
        g.write_register(reg::MODE, mode::WIRE as u8);
        g.write_register(reg::SPIN_YAW, 4);
        frame(&mut g);
        assert_ne!(render(&g.front, 0.0), render(&g.front, 3.0));
        // 64 ticks of 4: a full turn, the cube as it was.
        assert_eq!(render(&g.front, 0.0), render(&g.front, 64.0));
        g.tick();
        assert_eq!(g.regs[reg::YAW as usize], 4);
        // A negative spin turns back.
        g.write_register(reg::SPIN_YAW, -4i8 as u8);
        g.tick();
        assert_eq!(g.regs[reg::YAW as usize], 0);
    }

    #[test]
    fn the_buffers_fill_in_order_and_wrap() {
        let mut g = Gpu::default();
        g.write_register(reg::HIGH, 0x0F);
        g.write_register(reg::VPTR, 0xFF);
        for c in [1, 2, 3, 4] {
            g.write_register(reg::VDATA, c);
        }
        assert_eq!(g.vertices[BUFFER - 1], [1, 2, 3]);
        assert_eq!(g.vertices[0], [4, 0, 0]);
        g.write_register(reg::HIGH, 0x0F);
        g.write_register(reg::IPTR, 0xFE);
        for i in [7, 8, 9] {
            g.write_register(reg::IDATA, i);
        }
        assert_eq!(
            (g.indices[BUFFER - 2], g.indices[BUFFER - 1], g.indices[0]),
            (7, 8, 9)
        );
    }

    /// `WRITES=file OUT=dir`: (register, byte) writes replayed, every shown
    /// frame a PPM picture.
    #[test]
    fn replay_writes() {
        let (Ok(file), Ok(dir)) = (std::env::var("WRITES"), std::env::var("OUT")) else {
            return;
        };
        let writes: Vec<(u8, u8)> =
            yog_api::yog_data::from_text(&std::fs::read_to_string(file).unwrap())
                .unwrap()
                .value;
        let mut g = Gpu::default();
        for (r, d) in writes {
            let shown = g.version;
            g.write_register(r, d);
            if g.version != shown {
                let (w, h, img) = render(&g.front, 10.0);
                let rgb: Vec<u8> = img
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|&[r, g, b, _]| [r, g, b])
                    .collect();
                let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
                ppm.extend(rgb);
                std::fs::write(format!("{dir}/frame-{}.ppm", g.version), ppm).unwrap();
            }
        }
    }

    /// `OUT=dir`: the cube in each mode, as PPM pictures (for the docs).
    #[test]
    fn render_cubes() {
        let Ok(dir) = std::env::var("OUT") else {
            return;
        };
        for (name, m, color) in [
            ("lines", mode::WIRE, rgb332(0, 7, 0)),
            ("faces", mode::FACES, rgb332(7, 5, 0)),
        ] {
            let mut g = Gpu::default();
            cube(&mut g, 30);
            g.write_register(reg::MODE, m as u8);
            g.write_register(reg::COLOR, color);
            g.write_register(reg::YAW, 20);
            g.write_register(reg::PITCH, 18);
            frame(&mut g);
            let (w, h, img) = render(&g.front, 0.0);
            let rgb: Vec<u8> = img
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|&[r, g, b, _]| [r, g, b])
                .collect();
            let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
            ppm.extend(rgb);
            std::fs::write(format!("{dir}/cube-{name}.ppm"), ppm).unwrap();
        }
    }
}
