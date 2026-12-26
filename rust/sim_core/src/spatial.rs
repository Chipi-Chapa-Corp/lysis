use crate::types::Vec2;

const BUCKETS: usize = 1024;

pub struct SpatialHash {
    cell_size: f32,
    inv_cell: f32,
    heads: [i32; BUCKETS],
    next: Vec<i32>,
}

impl SpatialHash {
    pub fn new(cell_size: f32, capacity: usize) -> Self {
        Self {
            cell_size,
            inv_cell: 1.0 / cell_size,
            heads: [-1; BUCKETS],
            next: vec![-1; capacity],
        }
    }

    #[inline]
    fn hash_cell(cx: i32, cy: i32) -> usize {
        let h = cx.wrapping_mul(73856093).wrapping_add(cy.wrapping_mul(19349663));
        (h as usize) & (BUCKETS - 1)
    }

    pub fn clear(&mut self, count: usize) {
        self.heads.fill(-1);
        if self.next.len() < count {
            self.next.resize(count, -1);
        }
    }

    #[inline]
    pub fn insert(&mut self, idx: usize, pos: Vec2) {
        let cx = (pos.x * self.inv_cell).floor() as i32;
        let cy = (pos.y * self.inv_cell).floor() as i32;
        let b = Self::hash_cell(cx, cy);
        self.next[idx] = self.heads[b];
        self.heads[b] = idx as i32;
    }

    #[inline]
    pub fn query<F: FnMut(usize)>(&self, pos: Vec2, radius: f32, mut cb: F) {
        let r_cells = (radius * self.inv_cell).ceil() as i32;
        let cx0 = (pos.x * self.inv_cell).floor() as i32;
        let cy0 = (pos.y * self.inv_cell).floor() as i32;
        let _ = self.cell_size;
        for dy in -r_cells..=r_cells {
            for dx in -r_cells..=r_cells {
                let b = Self::hash_cell(cx0 + dx, cy0 + dy);
                let mut cur = self.heads[b];
                while cur >= 0 {
                    let i = cur as usize;
                    cb(i);
                    cur = self.next[i];
                }
            }
        }
    }
}
