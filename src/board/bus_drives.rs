use super::SIDES;
use yog_script_native::YsBoardBusDriveState;

/// World-side adapter: the generated model owns channel state and changes.
/// Faces without any driven channel never allocate a model.
#[derive(Default)]
pub(super) struct BoardBusDrives {
    faces: [Option<Box<YsBoardBusDriveState>>; SIDES.len()],
    published_faces: u8,
    staged_faces: u8,
}

impl BoardBusDrives {
    pub(super) fn stage(&mut self, side: u8, channel: u8, level: u8) {
        let Some(face) = self.faces.get_mut(usize::from(side)) else {
            return;
        };
        self.staged_faces |= 1 << side;
        face.get_or_insert_with(|| Box::new(YsBoardBusDriveState::new()))
            .ys_Stage(i32::from(channel), i32::from(level));
    }

    /// Publish changed and new channels before clearing removed channels,
    /// as the original world adapter did. All six faces are staged first.
    pub(super) fn commit(&mut self, mut emit: impl FnMut(u8, u8, u8)) {
        let touched = self.published_faces | self.staged_faces;
        if touched == 0 {
            return;
        }
        let sides = || (0..SIDES.len()).filter(|side| touched & (1 << side) != 0);
        for side in sides() {
            if let Some(face) = &mut self.faces[side] {
                face.ys_Commit();
            }
        }
        for side in sides() {
            if let Some(face) = &self.faces[side] {
                for change in 0..face.ys_Updates() {
                    emit(
                        side as u8,
                        face.ys_Channel(change) as u8,
                        face.ys_Level(change) as u8,
                    );
                }
            }
        }
        for side in sides() {
            if let Some(face) = &self.faces[side] {
                for change in face.ys_Updates()..face.ys_Changes() {
                    emit(
                        side as u8,
                        face.ys_Channel(change) as u8,
                        face.ys_Level(change) as u8,
                    );
                }
            }
        }
        self.published_faces = self.staged_faces;
        self.staged_faces = 0;
    }
}
