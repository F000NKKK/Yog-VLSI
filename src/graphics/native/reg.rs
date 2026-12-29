//! Rust wire aliases for the register model compiled from Yog Script.

use yog_script_native::YsRegisterWrite;

/// Writing runs a command: [`super::cmd`].
pub const CMD: u8 = YsRegisterWrite::k_Command as u8;
pub const COLOR: u8 = YsRegisterWrite::k_Color as u8;
/// The color CLEAR fills with.
pub const BG: u8 = YsRegisterWrite::k_Background as u8;
pub const X: u8 = YsRegisterWrite::k_X as u8;
pub const Y: u8 = YsRegisterWrite::k_Y as u8;
pub const X2: u8 = YsRegisterWrite::k_SecondX as u8;
pub const Y2: u8 = YsRegisterWrite::k_SecondY as u8;
/// Points the vertex buffer's writes at a vertex (and its x).
pub const VPTR: u8 = YsRegisterWrite::k_VertexPointer as u8;
/// The next coordinate: x, y, z, then the next vertex.
pub const VDATA: u8 = YsRegisterWrite::k_VertexData as u8;
/// Points the index buffer's writes at an index.
pub const IPTR: u8 = YsRegisterWrite::k_IndexPointer as u8;
/// The next index.
pub const IDATA: u8 = YsRegisterWrite::k_IndexData as u8;
/// What DRAW draws: [`super::mode`].
pub const MODE: u8 = YsRegisterWrite::k_Mode as u8;
/// The first index DRAW reads, and how many.
pub const FIRST: u8 = YsRegisterWrite::k_FirstIndex as u8;
pub const COUNT: u8 = YsRegisterWrite::k_IndexCount as u8;
/// Turns about y, x and z.
pub const YAW: u8 = YsRegisterWrite::k_Yaw as u8;
pub const PITCH: u8 = YsRegisterWrite::k_Pitch as u8;
pub const ROLL: u8 = YsRegisterWrite::k_Roll as u8;
/// Pixels per 16 units.
pub const SCALE: u8 = YsRegisterWrite::k_Scale as u8;
/// What the turns gain each tick.
pub const SPIN_YAW: u8 = YsRegisterWrite::k_SpinYaw as u8;
pub const SPIN_PITCH: u8 = YsRegisterWrite::k_SpinPitch as u8;
pub const SPIN_ROLL: u8 = YsRegisterWrite::k_SpinRoll as u8;
/// The screen's size in pixels (1–1024), from the next CLEAR on.
pub const WIDTH: u8 = YsRegisterWrite::k_Width as u8;
pub const HEIGHT: u8 = YsRegisterWrite::k_Height as u8;
pub const COUNT_OF: usize = YsRegisterWrite::k_Count as usize;
/// The high byte of the next write.
pub const HIGH: u8 = YsRegisterWrite::k_HighByte as u8;

/// Decode the actual bus word using the generated native model. A missing
/// high byte is represented by -1 at the Rust-to-script boundary.
pub(super) fn decode(address: u8, data: u8, high: Option<u8>) -> u16 {
    YsRegisterWrite::new(
        i32::from(address),
        i32::from(data),
        high.map_or(-1, i32::from),
    )
    .ys_Value() as u16
}
