use crate::types::Vec2;
use crate::world::SporeBomb;

pub const PLUME_SIZE: usize = 256;
pub const PLUME_HALF_EXTENT: f32 = 26.0;
const LAYER_REACH: f32 = 4.5;

pub fn rasterize_plume(bombs: &[SporeBomb], focus: Vec2, y: f32, out: &mut Vec<u8>) {
    let mut density = vec![[0.0_f32; 2]; PLUME_SIZE * PLUME_SIZE];
    let texel = PLUME_HALF_EXTENT * 2.0 / PLUME_SIZE as f32;
    for b in bombs.iter().filter(|b| b.active && (b.y - y).abs() < LAYER_REACH) {
        let center = (b.pos - focus + Vec2::new(PLUME_HALF_EXTENT, PLUME_HALF_EXTENT)) * (1.0 / texel);
        let reach = b.radius * 1.35 / texel;
        let span = |c: f32| (c - reach).clamp(0.0, PLUME_SIZE as f32) as usize..(c + reach + 1.0).clamp(0.0, PLUME_SIZE as f32) as usize;
        let strength = (b.ttl / b.max_ttl * 2.5).min(1.0) * 0.55;
        let kind = (b.owner_peer == 0) as usize;
        for row in span(center.y) {
            for column in span(center.x) {
                let gap = Vec2::new(column as f32 + 0.5, row as f32 + 0.5) - center;
                let falloff = (1.0 - gap.len_sq() / (reach * reach)).max(0.0);
                density[row * PLUME_SIZE + column][kind] += strength * falloff * falloff;
            }
        }
    }
    out.clear();
    out.extend(density.iter().flatten().map(|d| (255.0 * (1.0 - (-d * 1.6).exp())) as u8));
}
