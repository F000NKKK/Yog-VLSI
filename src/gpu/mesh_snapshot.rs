use super::Gpu;
use yog_script_native::YsMeshVertexMap;

/// With at least this many references, dense ranking beats sorting and
/// binary searching across all tested address distributions. Smaller draws
/// retain the sparse path; the threshold never changes the wire format.
const DENSE_REFERENCE_MINIMUM: usize = 256;

impl Gpu {
    /// Capture the referenced vertices in ascending address order and reuse
    /// the draw's owned index buffer for its compact transport ranks.
    pub(super) fn snapshot_mesh(&self, indices: Vec<u16>) -> (Vec<[i16; 3]>, Vec<u16>) {
        if indices.len() >= DENSE_REFERENCE_MINIMUM {
            self.dense_mesh(indices)
        } else {
            self.sparse_mesh(indices)
        }
    }

    fn sparse_mesh(&self, mut indices: Vec<u16>) -> (Vec<[i16; 3]>, Vec<u16>) {
        let mut used = indices.clone();
        used.sort_unstable();
        used.dedup();
        let vertices = used.iter().map(|&v| self.vertices[v as usize]).collect();
        indices.retain_mut(|index| {
            let Ok(rank) = used.binary_search(index) else {
                return false;
            };
            *index = rank as u16;
            true
        });
        (vertices, indices)
    }

    fn dense_mesh(&self, mut indices: Vec<u16>) -> (Vec<[i16; 3]>, Vec<u16>) {
        let addresses: Vec<i32> = indices.iter().copied().map(i32::from).collect();
        let mut map = YsMeshVertexMap::new();
        if !map.ys_Rebuild(&addresses) {
            return self.sparse_mesh(indices);
        }
        let vertices = (0..map.ys_Count())
            .map(|rank| self.vertices[map.ys_get_Item(rank) as usize])
            .collect();
        for index in &mut indices {
            *index = map.ys_Rank(i32::from(*index)) as u16;
        }
        (vertices, indices)
    }
}
