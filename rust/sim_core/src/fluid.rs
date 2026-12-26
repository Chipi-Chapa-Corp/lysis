use crate::types::Vec2;
use core::ops::Range;

#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

pub const GRID_SIZE: usize = 192;
const N: usize = GRID_SIZE;

const WATER_DENSITY: f32 = 2.6;
const PRESSURE_SWEEPS: usize = 4;
const OVER_RELAXATION: f32 = 1.72;
const VORTICITY_CONFINEMENT: f32 = 1.1;
const DISSIPATION: f32 = 0.42;
const SPEED_LIMIT: f32 = 26.0;

const HALF: usize = N / 2;
const CURL_RING: usize = 4;
const DIV_RING: usize = 16;
const DIV_STRIDE: usize = HALF + 8;

pub struct FluidGrid {
    pub world_extent: f32,
    pub calm_water: bool,
    cell_size: f32,
    inv_cell: f32,
    push_scale: f32,
    band: Range<usize>,
    active_radius: f32,
    active_bound: f32,
    row_k: [(usize, usize); N],
    pending_dt: f32,
    generation: u64,
    u: Vec<f32>,
    v: Vec<f32>,
    next_u: Vec<f32>,
    next_v: Vec<f32>,
    pressure: [Vec<f32>; 2],
}

impl FluidGrid {
    pub fn new(world_extent: f32) -> Self {
        let cell_size = world_extent * 2.0 / N as f32;
        let inv_cell = N as f32 / (world_extent * 2.0);
        let push_scale = 1.0 / (WATER_DENSITY * cell_size * cell_size);
        let field = || vec![0.0; N * N];
        let checker = || [vec![0.0; N * HALF + 8], vec![0.0; N * HALF + 8]];
        let default_radius = (world_extent - cell_size * 2.0).min(47.0);
        let mut grid = Self {
            world_extent,
            calm_water: false,
            cell_size,
            inv_cell,
            push_scale,
            band: 1..N - 1,
            active_radius: default_radius,
            active_bound: world_extent,
            row_k: [(1, HALF - 1); N],
            pending_dt: 0.0,
            generation: 0,
            u: field(),
            v: field(),
            next_u: field(),
            next_v: field(),
            pressure: checker(),
        };
        grid.rebuild_spans(default_radius);
        grid
    }

    fn rebuild_spans(&mut self, radius: f32) {
        self.active_radius = radius;
        let half = N as f32 * 0.5;
        let r2 = radius * radius;
        let mut y_lo = N - 1;
        let mut y_hi = 1;
        let mut max_k_dist = 0usize;
        for y in 0..N {
            self.row_k[y] = (0, 0);
        }
        for y in 2..N - 2 {
            let dy = (y as f32 + 0.5 - half) * self.cell_size;
            let rem = r2 - dy * dy;
            if rem <= 0.0 {
                continue;
            }
            let half_w = rem.sqrt() * self.inv_cell;
            let x_lo = ((half - half_w).floor() as isize).clamp(2, (N - 2) as isize) as usize;
            let x_hi = ((half + half_w).ceil() as isize).clamp(2, (N - 2) as isize) as usize;
            let k_lo = (x_lo / 2).max(1);
            let k_hi = ((x_hi + 1) / 2).min(HALF - 1);
            if k_lo < k_hi {
                let w = ((k_hi - k_lo + 7) & !7).min((HALF - 2) & !7);
                if w > 0 {
                    let mid = (k_lo + k_hi) / 2;
                    let k0 = mid.saturating_sub(w / 2).max(1).min(HALF - 1 - w);
                    let k1 = k0 + w;
                    self.row_k[y] = (k0, k1);
                    y_lo = y_lo.min(y);
                    y_hi = y_hi.max(y + 1);
                    max_k_dist = max_k_dist.max(k1.abs_diff(HALF / 2)).max(k0.abs_diff(HALF / 2));
                }
            }
        }
        self.band = y_lo..y_hi;
        self.active_bound = (max_k_dist as f32 * 2.0 + 2.0) * self.cell_size;
    }

    pub(crate) fn constrain_radius(&mut self, radius: f32) {
        let target = radius.clamp(16.0, 47.0);
        if target + 4.0 <= self.active_radius {
            self.u.fill(0.0);
            self.v.fill(0.0);
            self.next_u.fill(0.0);
            self.next_v.fill(0.0);
            self.pressure[0].fill(0.0);
            self.pressure[1].fill(0.0);
            self.rebuild_spans(target);
            self.generation = self.generation.wrapping_add(1);
        } else if target > self.active_radius {
            self.rebuild_spans(target);
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn narrow(&mut self, low: f32, high: f32) {
        let row = |y: f32| ((y + self.world_extent) * self.inv_cell) as usize;
        let lo = row(low).max(2);
        let hi = row(high).min(N - 2);
        self.band = lo.max(self.band.start)..hi.min(self.band.end);
    }

    #[inline]
    fn locate(&self, p: Vec2) -> (usize, f32, f32) {
        let limit = N as f32 - 1.001;
        let gx = ((p.x + self.world_extent) * self.inv_cell - 0.5).clamp(0.0, limit);
        let gy = ((p.y + self.world_extent) * self.inv_cell - 0.5).clamp(0.0, limit);
        let (x, y) = (gx as usize, gy as usize);
        (y * N + x, gx - x as f32, gy - y as f32)
    }

    #[inline]
    pub(crate) fn locate_weights(&self, p: Vec2) -> (usize, [f32; 4]) {
        let (i, tx, ty) = self.locate(p);
        let omt = 1.0 - tx;
        let omy = 1.0 - ty;
        (i, [omt * omy, tx * omy, omt * ty, tx * ty])
    }

    #[inline]
    pub(crate) fn sample_at(&self, i: usize, w: [f32; 4]) -> Vec2 {
        debug_assert!(i + N + 1 < N * N);
        unsafe {
            let u = self.u.as_ptr();
            let v = self.v.as_ptr();
            let ux = *u.add(i) * w[0] + *u.add(i + 1) * w[1] + *u.add(i + N) * w[2] + *u.add(i + N + 1) * w[3];
            let vy = *v.add(i) * w[0] + *v.add(i + 1) * w[1] + *v.add(i + N) * w[2] + *v.add(i + N + 1) * w[3];
            Vec2::new(ux, vy)
        }
    }

    #[inline]
    pub(crate) fn push_at(&mut self, i: usize, w: [f32; 4], impulse: Vec2) {
        debug_assert!(i + N + 1 < N * N);
        let dvx = impulse.x * self.push_scale;
        let dvy = impulse.y * self.push_scale;
        unsafe {
            let u = self.u.as_mut_ptr();
            let v = self.v.as_mut_ptr();
            *u.add(i) += dvx * w[0];
            *u.add(i + 1) += dvx * w[1];
            *u.add(i + N) += dvx * w[2];
            *u.add(i + N + 1) += dvx * w[3];
            *v.add(i) += dvy * w[0];
            *v.add(i + 1) += dvy * w[1];
            *v.add(i + N) += dvy * w[2];
            *v.add(i + N + 1) += dvy * w[3];
        }
    }

    #[inline]
    pub fn sample(&self, p: Vec2) -> Vec2 {
        if self.calm_water || p.x.abs() > self.active_bound || p.y.abs() > self.active_bound {
            return Vec2::ZERO;
        }
        let (i, tx, ty) = self.locate(p);
        debug_assert!(i + N + 1 < N * N);
        unsafe { Vec2::new(blend_unchecked(&self.u, i, tx, ty), blend_unchecked(&self.v, i, tx, ty)) }
    }

    #[inline]
    pub fn push(&mut self, at: Vec2, impulse: Vec2) {
        if self.calm_water {
            return;
        }
        let (i, w) = self.locate_weights(at);
        self.push_at(i, w, impulse);
    }

    pub fn inject_vortex(&mut self, center: Vec2, radius: f32, swirl: f32, pull: f32) {
        if self.calm_water {
            return;
        }
        let cell = self.cell_size;
        let half = N as f32 * 0.5;
        let inv_cell = self.inv_cell;
        let inv_radius = 1.0 / radius;
        let r2 = radius * radius;
        let span = |c: f32| {
            let lo = ((c - radius) * inv_cell + half).max(1.0) as usize;
            let hi = ((c + radius) * inv_cell + half).clamp(1.0, N as f32 - 1.0) as usize;
            lo..hi
        };
        let x_span = span(center.x);
        for y in span(center.y) {
            let (k0, k1) = self.row_k[y];
            if k0 >= k1 {
                continue;
            }
            let x_lo = x_span.start.max(k0 * 2);
            let x_hi = x_span.end.min(k1 * 2);
            if x_lo >= x_hi {
                continue;
            }
            let ry = (y as f32 + 0.5 - half) * cell - center.y;
            let ry2 = ry * ry;
            let row = y * N;
            for x in x_lo..x_hi {
                let rx = (x as f32 + 0.5 - half) * cell - center.x;
                let dist_sq = rx * rx + ry2;
                if dist_sq > 0.04 && dist_sq < r2 {
                    let dist = dist_sq.sqrt();
                    let factor = (1.0 - dist * inv_radius) / dist;
                    let du = (-ry * swirl - rx * pull) * factor;
                    let dv = (rx * swirl - ry * pull) * factor;
                    let idx = row + x;
                    unsafe {
                        *self.u.get_unchecked_mut(idx) += du;
                        *self.v.get_unchecked_mut(idx) += dv;
                    }
                }
            }
        }
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn step(&mut self, dt: f32, time: f32) {
        if self.calm_water {
            return;
        }
        self.pending_dt += dt;
        if self.pending_dt < 1.0 / 65.0 {
            return;
        }
        let dt = self.pending_dt;
        self.pending_dt = 0.0;

        let band = self.band.clone();
        if band.is_empty() {
            return;
        }

        let gain = 0.16 * dt;
        let (step_s, step_c) = 0.053_f32.sin_cos();
        let (mut cs, mut cc) = (-time * 0.09).sin_cos();
        let mut columns = [0.0_f32; N];
        for col in &mut columns {
            *col = cc * gain;
            let ns = cs * step_c + cc * step_s;
            cc = cc * step_c - cs * step_s;
            cs = ns;
        }
        let (mut rs, mut rc) = (band.start as f32 * 0.053 + time * 0.11).sin_cos();

        let vort_start = band.start.max(2);
        let vort_end = band.end.min(N - 2);
        let vort_scale = VORTICITY_CONFINEMENT * dt;

        let keep = (-DISSIPATION * dt).exp();
        let reach = dt * self.inv_cell;
        let limit = N as f32 - 1.001;

        let mut curl_ring = [[0.0_f32; N]; CURL_RING];
        let mut curl_span = [(0usize, 0usize); CURL_RING];
        let mut div_ring = [[[0.0_f32; DIV_STRIDE]; DIV_RING]; 2];

        let stages = PRESSURE_SWEEPS * 2;
        let grad_lag = 3 + stages;
        let advect_lag = 4 + stages;
        let total_steps = band.len() + advect_lag;
        let row_k = &self.row_k;

        for step in 0..total_steps {
            let y_stir = band.start + step;
            if y_stir < band.end {
                let row_gain = rs * gain;
                let ns = rs * step_c + rc * step_s;
                rc = rc * step_c - rs * step_s;
                rs = ns;
                let (k0, k1) = row_k[y_stir];
                if k0 < k1 {
                    stir_row(&mut self.u, &mut self.v, &columns, y_stir, row_gain, k0 * 2, k1 * 2);
                }
            }
            if step >= 1 {
                let y_curl = band.start + step - 1;
                if y_curl < band.end {
                    let slot = y_curl & (CURL_RING - 1);
                    let (old_x0, old_x1) = curl_span[slot];
                    let (k0, k1) = row_k[y_curl];
                    let (x0, x1) = (k0 * 2, k1 * 2);
                    if old_x0 < x0 {
                        curl_ring[slot][old_x0..x0.min(old_x1)].fill(0.0);
                    }
                    if old_x1 > x1 {
                        curl_ring[slot][x1.max(old_x0)..old_x1].fill(0.0);
                    }
                    curl_span[slot] = (x0, x1);
                    if k0 < k1 {
                        compute_curl_row(&self.u, &self.v, &mut curl_ring[slot], y_curl, x0, x1);
                    }
                }
            }
            if step >= 2 {
                let y_vort = band.start + step - 2;
                if y_vort >= vort_start && y_vort < vort_end {
                    let (k0, k1) = row_k[y_vort];
                    if k0 < k1 {
                        let ca = &curl_ring[(y_vort - 1) & (CURL_RING - 1)];
                        let ch = &curl_ring[y_vort & (CURL_RING - 1)];
                        let cb = &curl_ring[(y_vort + 1) & (CURL_RING - 1)];
                        apply_vorticity_row(ca, ch, cb, &mut self.u, &mut self.v, y_vort, vort_scale, k0 * 2, k1 * 2);
                    }
                }
            }
            if step >= 3 {
                let y_div = band.start + step - 3;
                if y_div < band.end {
                    let (k0, k1) = row_k[y_div];
                    if k0 < k1 {
                        let slot = y_div & (DIV_RING - 1);
                        let [d0, d1] = &mut div_ring;
                        compute_divergence_row(&self.u, &self.v, &mut d0[slot], &mut d1[slot], y_div, k0, k1);
                    }
                }
                for k in 0..stages {
                    if step >= 3 + k {
                        let y = band.start + step - 3 - k;
                        if y < band.end {
                            let (k0, k1) = row_k[y];
                            if k0 < k1 {
                                let color = 1 - (k & 1);
                                let [even, odd] = &mut self.pressure;
                                let (mine, other) = if color == 0 { (even, &*odd) } else { (odd, &*even) };
                                relax_row(mine, other, &div_ring[color][y & (DIV_RING - 1)], y, color, k0, k1);
                            }
                        }
                    }
                }
            }
            if step >= grad_lag {
                let y_grad = band.start + step - grad_lag;
                if y_grad < band.end {
                    let (k0, k1) = row_k[y_grad];
                    if k0 < k1 {
                        apply_gradient_row(&self.pressure, &mut self.u, &mut self.v, y_grad, k0, k1);
                    }
                }
            }
            if step >= advect_lag {
                let y_adv = band.start + step - advect_lag;
                if y_adv < band.end {
                    let (k0, k1) = row_k[y_adv];
                    if k0 < k1 {
                        advect_row(&self.u, &self.v, &mut self.next_u, &mut self.next_v, y_adv, reach, keep, limit, k0 * 2, k1 * 2);
                    }
                }
            }
        }

        core::mem::swap(&mut self.u, &mut self.next_u);
        core::mem::swap(&mut self.v, &mut self.next_v);
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn mean_divergence(&self) -> f32 {
        let mut total = 0.0;
        for y in 2..N - 2 {
            for i in y * N + 2..y * N + N - 2 {
                total += (self.u[i + 1] - self.u[i - 1] + self.v[i + N] - self.v[i - N]).abs() * 0.5;
            }
        }
        total / (N * N) as f32
    }

    pub fn write_velocities(&self, out: &mut [u8]) {
        let count = (out.len() / 8).min(N * N);
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        unsafe {
            let up = self.u.as_ptr();
            let vp = self.v.as_ptr();
            let op = out.as_mut_ptr() as *mut f32;
            let mut i = 0;
            while i + 8 <= count {
                let u = _mm256_loadu_ps(up.add(i));
                let v = _mm256_loadu_ps(vp.add(i));
                let lo = _mm256_unpacklo_ps(u, v);
                let hi = _mm256_unpackhi_ps(u, v);
                let r0 = _mm256_permute2f128_ps(lo, hi, 0x20);
                let r1 = _mm256_permute2f128_ps(lo, hi, 0x31);
                _mm256_storeu_ps(op.add(i * 2), r0);
                _mm256_storeu_ps(op.add(i * 2 + 8), r1);
                i += 8;
            }
            while i < count {
                let texel = &mut out[i * 8..i * 8 + 8];
                texel[..4].copy_from_slice(&self.u[i].to_le_bytes());
                texel[4..].copy_from_slice(&self.v[i].to_le_bytes());
                i += 1;
            }
        }
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        {
            for ((texel, u), v) in out.chunks_exact_mut(8).zip(&self.u).zip(&self.v) {
                texel[..4].copy_from_slice(&u.to_le_bytes());
                texel[4..].copy_from_slice(&v.to_le_bytes());
            }
        }
    }
}

#[inline]
unsafe fn blend_unchecked(field: &[f32], i: usize, tx: f32, ty: f32) -> f32 {
    unsafe {
        let p = field.as_ptr().add(i);
        let a = *p;
        let b = *p.add(1);
        let c = *p.add(N);
        let d = *p.add(N + 1);
        let near = a + (b - a) * tx;
        let far = c + (d - c) * tx;
        near + (far - near) * ty
    }
}

#[inline]
fn stir_row(u: &mut [f32], v: &mut [f32], columns: &[f32; N], y: usize, row_gain: f32, x0: usize, x1: usize) {
    let base = y * N;
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    unsafe {
        let rv = _mm256_set1_ps(row_gain);
        let up = u.as_mut_ptr().add(base);
        let vp = v.as_mut_ptr().add(base);
        let cp = columns.as_ptr();
        let mut x = x0;
        while x < x1 {
            _mm256_storeu_ps(up.add(x), _mm256_add_ps(_mm256_loadu_ps(up.add(x)), rv));
            _mm256_storeu_ps(vp.add(x), _mm256_add_ps(_mm256_loadu_ps(vp.add(x)), _mm256_loadu_ps(cp.add(x))));
            x += 8;
        }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    {
        let inner = base + x0..base + x1;
        u[inner.clone()].iter_mut().for_each(|val| *val += row_gain);
        v[inner].iter_mut().zip(&columns[x0..x1]).for_each(|(val, col)| *val += col);
    }
}

#[inline]
fn compute_curl_row(u: &[f32], v: &[f32], curl_row: &mut [f32; N], y: usize, x0: usize, x1: usize) {
    let row = y * N;
    let above = (y - 1) * N;
    let below = (y + 1) * N;
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    unsafe {
        let half = _mm256_set1_ps(0.5);
        let vp = v.as_ptr().add(row);
        let ua = u.as_ptr().add(above);
        let ub = u.as_ptr().add(below);
        let cp = curl_row.as_mut_ptr();
        let mut x = x0;
        while x < x1 {
            let dv = _mm256_sub_ps(_mm256_loadu_ps(vp.add(x + 1)), _mm256_loadu_ps(vp.add(x - 1)));
            let du = _mm256_sub_ps(_mm256_loadu_ps(ua.add(x)), _mm256_loadu_ps(ub.add(x)));
            _mm256_storeu_ps(cp.add(x), _mm256_mul_ps(_mm256_add_ps(dv, du), half));
            x += 8;
        }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    {
        for x in x0..x1 {
            curl_row[x] = (v[row + x + 1] - v[row + x - 1] - u[below + x] + u[above + x]) * 0.5;
        }
    }
}

#[inline]
fn apply_vorticity_row(above: &[f32; N], here: &[f32; N], below: &[f32; N], u: &mut [f32], v: &mut [f32], y: usize, scale: f32, x0: usize, x1: usize) {
    let row = y * N;
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    unsafe {
        let sign_mask = _mm256_set1_ps(-0.0);
        let eps2 = _mm256_set1_ps(1e-6);
        let vscale = _mm256_set1_ps(scale);
        let ch = here.as_ptr();
        let ca = above.as_ptr();
        let cb = below.as_ptr();
        let up = u.as_mut_ptr().add(row);
        let vp = v.as_mut_ptr().add(row);
        let mut x = x0;
        while x < x1 {
            let sx = _mm256_sub_ps(
                _mm256_andnot_ps(sign_mask, _mm256_loadu_ps(ch.add(x + 1))),
                _mm256_andnot_ps(sign_mask, _mm256_loadu_ps(ch.add(x - 1))),
            );
            let sy = _mm256_sub_ps(
                _mm256_andnot_ps(sign_mask, _mm256_loadu_ps(cb.add(x))),
                _mm256_andnot_ps(sign_mask, _mm256_loadu_ps(ca.add(x))),
            );
            let inv_mag = _mm256_rsqrt_ps(_mm256_fmadd_ps(sx, sx, _mm256_fmadd_ps(sy, sy, eps2)));
            let gain = _mm256_mul_ps(_mm256_mul_ps(_mm256_loadu_ps(ch.add(x)), vscale), inv_mag);
            _mm256_storeu_ps(up.add(x), _mm256_fmadd_ps(sy, gain, _mm256_loadu_ps(up.add(x))));
            _mm256_storeu_ps(vp.add(x), _mm256_fnmadd_ps(sx, gain, _mm256_loadu_ps(vp.add(x))));
            x += 8;
        }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    {
        for x in x0..x1 {
            let sx = here[x + 1].abs() - here[x - 1].abs();
            let sy = below[x].abs() - above[x].abs();
            let gain = here[x] * scale / ((sx * sx + sy * sy).sqrt() + 1e-3);
            u[row + x] += sy * gain;
            v[row + x] -= sx * gain;
        }
    }
}

#[inline]
fn compute_divergence_row(u: &[f32], v: &[f32], div0: &mut [f32; DIV_STRIDE], div1: &mut [f32; DIV_STRIDE], y: usize, k0: usize, k1: usize) {
    let row = y * N;
    let above = (y - 1) * N;
    let below = (y + 1) * N;
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    unsafe {
        let half = _mm256_set1_ps(0.5);
        let up = u.as_ptr().add(row);
        let va = v.as_ptr().add(above);
        let vb = v.as_ptr().add(below);
        let (p0, p1) = if y & 1 == 0 {
            (div0.as_mut_ptr(), div1.as_mut_ptr())
        } else {
            (div1.as_mut_ptr(), div0.as_mut_ptr())
        };
        let mut k = k0;
        while k < k1 {
            let x = k * 2;
            let du0 = _mm256_sub_ps(_mm256_loadu_ps(up.add(x + 1)), _mm256_loadu_ps(up.add(x - 1)));
            let dv0 = _mm256_sub_ps(_mm256_loadu_ps(vb.add(x)), _mm256_loadu_ps(va.add(x)));
            let lo = _mm256_mul_ps(_mm256_add_ps(du0, dv0), half);
            let du1 = _mm256_sub_ps(_mm256_loadu_ps(up.add(x + 9)), _mm256_loadu_ps(up.add(x + 7)));
            let dv1 = _mm256_sub_ps(_mm256_loadu_ps(vb.add(x + 8)), _mm256_loadu_ps(va.add(x + 8)));
            let hi = _mm256_mul_ps(_mm256_add_ps(du1, dv1), half);
            let a = _mm256_permute2f128_ps(lo, hi, 0x20);
            let b = _mm256_permute2f128_ps(lo, hi, 0x31);
            _mm256_storeu_ps(p0.add(k), _mm256_shuffle_ps(a, b, 0x88));
            _mm256_storeu_ps(p1.add(k), _mm256_shuffle_ps(a, b, 0xDD));
            k += 8;
        }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    {
        let (even_out, odd_out) = if y & 1 == 0 { (div0, div1) } else { (div1, div0) };
        for k in k0..k1 {
            let x0 = k * 2;
            even_out[k] = (u[row + x0 + 1] - u[row + x0 - 1] + v[below + x0] - v[above + x0]) * 0.5;
            let x1 = x0 + 1;
            odd_out[k] = (u[row + x1 + 1] - u[row + x1 - 1] + v[below + x1] - v[above + x1]) * 0.5;
        }
    }
}

#[inline]
fn relax_row(mine: &mut [f32], other: &[f32], div_row: &[f32; DIV_STRIDE], y: usize, color: usize, k0: usize, k1: usize) {
    let start = (y + color) & 1;
    let row = y * HALF;
    let keep_old = 1.0 - OVER_RELAXATION;
    let omega_q = OVER_RELAXATION * 0.25;
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    unsafe {
        let vkeep = _mm256_set1_ps(keep_old);
        let vomega = _mm256_set1_ps(omega_q);
        let lp = other.as_ptr().add(row + start - 1);
        let rp = other.as_ptr().add(row + start);
        let ap = other.as_ptr().add(row - HALF);
        let bp = other.as_ptr().add(row + HALF);
        let dp = div_row.as_ptr();
        let hp = mine.as_mut_ptr().add(row);
        let mut k = k0;
        while k < k1 {
            let s0 = _mm256_add_ps(_mm256_loadu_ps(lp.add(k)), _mm256_loadu_ps(rp.add(k)));
            let s1 = _mm256_add_ps(_mm256_loadu_ps(ap.add(k)), _mm256_loadu_ps(bp.add(k)));
            let diff = _mm256_sub_ps(_mm256_add_ps(s0, s1), _mm256_loadu_ps(dp.add(k)));
            let cur = _mm256_loadu_ps(hp.add(k));
            _mm256_storeu_ps(hp.add(k), _mm256_fmadd_ps(vomega, diff, _mm256_mul_ps(vkeep, cur)));
            k += 8;
        }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    {
        for k in k0..k1 {
            let around = other[row + k + start - 1] + other[row + k + start] + other[row - HALF + k] + other[row + HALF + k];
            mine[row + k] = keep_old * mine[row + k] + omega_q * (around - div_row[k]);
        }
    }
}

#[inline]
fn apply_gradient_row(pressure: &[Vec<f32>; 2], u: &mut [f32], v: &mut [f32], y: usize, k0: usize, k1: usize) {
    let row_p = y * HALF;
    let row_u = y * N;
    let (pe, po) = if y & 1 == 0 { (&pressure[1], &pressure[0]) } else { (&pressure[0], &pressure[1]) };
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    unsafe {
        let half = _mm256_set1_ps(0.5);
        let pep = pe.as_ptr().add(row_p);
        let pea = pe.as_ptr().add(row_p - HALF);
        let peb = pe.as_ptr().add(row_p + HALF);
        let pop = po.as_ptr().add(row_p);
        let poa = po.as_ptr().add(row_p - HALF);
        let pob = po.as_ptr().add(row_p + HALF);
        let up = u.as_mut_ptr().add(row_u);
        let vp = v.as_mut_ptr().add(row_u);

        let mut k = k0;
        while k < k1 {
            let due = _mm256_mul_ps(_mm256_sub_ps(_mm256_loadu_ps(pep.add(k)), _mm256_loadu_ps(pep.add(k - 1))), half);
            let duo = _mm256_mul_ps(_mm256_sub_ps(_mm256_loadu_ps(pop.add(k + 1)), _mm256_loadu_ps(pop.add(k))), half);
            let ulo = _mm256_unpacklo_ps(due, duo);
            let uhi = _mm256_unpackhi_ps(due, duo);
            let du0 = _mm256_permute2f128_ps(ulo, uhi, 0x20);
            let du1 = _mm256_permute2f128_ps(ulo, uhi, 0x31);
            let x = k * 2;
            _mm256_storeu_ps(up.add(x), _mm256_sub_ps(_mm256_loadu_ps(up.add(x)), du0));
            _mm256_storeu_ps(up.add(x + 8), _mm256_sub_ps(_mm256_loadu_ps(up.add(x + 8)), du1));

            let dve = _mm256_mul_ps(_mm256_sub_ps(_mm256_loadu_ps(peb.add(k)), _mm256_loadu_ps(pea.add(k))), half);
            let dvo = _mm256_mul_ps(_mm256_sub_ps(_mm256_loadu_ps(pob.add(k)), _mm256_loadu_ps(poa.add(k))), half);
            let vlo = _mm256_unpacklo_ps(dve, dvo);
            let vhi = _mm256_unpackhi_ps(dve, dvo);
            let dv0 = _mm256_permute2f128_ps(vlo, vhi, 0x20);
            let dv1 = _mm256_permute2f128_ps(vlo, vhi, 0x31);
            _mm256_storeu_ps(vp.add(x), _mm256_sub_ps(_mm256_loadu_ps(vp.add(x)), dv0));
            _mm256_storeu_ps(vp.add(x + 8), _mm256_sub_ps(_mm256_loadu_ps(vp.add(x + 8)), dv1));
            k += 8;
        }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    {
        for k in k0..k1 {
            let x = k * 2;
            u[row_u + x] -= (pe[row_p + k] - pe[row_p + k - 1]) * 0.5;
            v[row_u + x] -= (pe[row_p + HALF + k] - pe[row_p - HALF + k]) * 0.5;
            u[row_u + x + 1] -= (po[row_p + k + 1] - po[row_p + k]) * 0.5;
            v[row_u + x + 1] -= (po[row_p + HALF + k] - po[row_p - HALF + k]) * 0.5;
        }
    }
}

#[cold]
#[inline(never)]
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
unsafe fn advect_chunk_fallback(
    u: &[f32],
    v: &[f32],
    nup: *mut f32,
    nvp: *mut f32,
    y: usize,
    x: usize,
    reach: f32,
    keep: f32,
    limit: f32,
    limit_sq: f32,
) {
    let row = y * N;
    unsafe {
        let up = u.as_ptr();
        let vp = v.as_ptr();
        for k in 0..8 {
            let cx = x + k;
            let idx = row + cx;
            let fx = (cx as f32 - *up.add(idx) * reach).max(0.0).min(limit);
            let fy = (y as f32 - *vp.add(idx) * reach).max(0.0).min(limit);
            let ix = fx as usize;
            let iy = fy as usize;
            let tx = fx - ix as f32;
            let ty = fy - iy as f32;
            let from = iy * N + ix;
            let mut nu = blend_unchecked(u, from, tx, ty) * keep;
            let mut nv = blend_unchecked(v, from, tx, ty) * keep;
            let s2 = nu * nu + nv * nv;
            if s2 > limit_sq {
                let slow = SPEED_LIMIT / s2.sqrt();
                nu *= slow;
                nv *= slow;
            }
            *nup.add(cx) = nu;
            *nvp.add(cx) = nv;
        }
    }
}

#[inline]
fn advect_row(
    u: &[f32],
    v: &[f32],
    next_u: &mut [f32],
    next_v: &mut [f32],
    y: usize,
    reach: f32,
    keep: f32,
    limit: f32,
    x0: usize,
    x1: usize,
) {
    let row = y * N;
    let limit_sq = SPEED_LIMIT * SPEED_LIMIT;
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    unsafe {
        let vreach = _mm256_set1_ps(reach);
        let vkeep = _mm256_set1_ps(keep);
        let vsign = _mm256_set1_ps(-0.0);
        let vone = _mm256_set1_ps(1.0);
        let vlim = _mm256_set1_ps(SPEED_LIMIT);
        let vlim_sq = _mm256_set1_ps(limit_sq);
        let up = u.as_ptr();
        let vp = v.as_ptr();
        let nup = next_u.as_mut_ptr().add(row);
        let nvp = next_v.as_mut_ptr().add(row);
        let above = row - N;
        let below = row + N;

        let mut x = x0;
        while x < x1 {
            let uc = _mm256_loadu_ps(up.add(row + x));
            let vc = _mm256_loadu_ps(vp.add(row + x));
            let ux = _mm256_mul_ps(uc, vreach);
            let vy = _mm256_mul_ps(vc, vreach);
            let wx = _mm256_andnot_ps(vsign, ux);
            let wy = _mm256_andnot_ps(vsign, vy);
            let far = _mm256_cmp_ps(_mm256_max_ps(wx, wy), vone, _CMP_GE_OQ);
            if _mm256_movemask_ps(far) == 0 {
                let u_xnb = _mm256_blendv_ps(_mm256_loadu_ps(up.add(row + x - 1)), _mm256_loadu_ps(up.add(row + x + 1)), ux);
                let u_row = _mm256_fmadd_ps(_mm256_sub_ps(u_xnb, uc), wx, uc);
                let u_yc = _mm256_blendv_ps(_mm256_loadu_ps(up.add(above + x)), _mm256_loadu_ps(up.add(below + x)), vy);
                let u_at_nb = _mm256_blendv_ps(_mm256_loadu_ps(up.add(above + x - 1)), _mm256_loadu_ps(up.add(above + x + 1)), ux);
                let u_ab_nb = _mm256_blendv_ps(_mm256_loadu_ps(up.add(below + x - 1)), _mm256_loadu_ps(up.add(below + x + 1)), ux);
                let u_ynb = _mm256_blendv_ps(u_at_nb, u_ab_nb, vy);
                let u_far = _mm256_fmadd_ps(_mm256_sub_ps(u_ynb, u_yc), wx, u_yc);
                let mut out_u = _mm256_mul_ps(_mm256_fmadd_ps(_mm256_sub_ps(u_far, u_row), wy, u_row), vkeep);

                let v_xnb = _mm256_blendv_ps(_mm256_loadu_ps(vp.add(row + x - 1)), _mm256_loadu_ps(vp.add(row + x + 1)), ux);
                let v_row = _mm256_fmadd_ps(_mm256_sub_ps(v_xnb, vc), wx, vc);
                let v_yc = _mm256_blendv_ps(_mm256_loadu_ps(vp.add(above + x)), _mm256_loadu_ps(vp.add(below + x)), vy);
                let v_at_nb = _mm256_blendv_ps(_mm256_loadu_ps(vp.add(above + x - 1)), _mm256_loadu_ps(vp.add(above + x + 1)), ux);
                let v_ab_nb = _mm256_blendv_ps(_mm256_loadu_ps(vp.add(below + x - 1)), _mm256_loadu_ps(vp.add(below + x + 1)), ux);
                let v_ynb = _mm256_blendv_ps(v_at_nb, v_ab_nb, vy);
                let v_far = _mm256_fmadd_ps(_mm256_sub_ps(v_ynb, v_yc), wx, v_yc);
                let mut out_v = _mm256_mul_ps(_mm256_fmadd_ps(_mm256_sub_ps(v_far, v_row), wy, v_row), vkeep);

                let speed_sq = _mm256_fmadd_ps(out_u, out_u, _mm256_mul_ps(out_v, out_v));
                if _mm256_movemask_ps(_mm256_cmp_ps(speed_sq, vlim_sq, _CMP_GT_OQ)) != 0 {
                    let slow = _mm256_div_ps(vlim, _mm256_max_ps(_mm256_sqrt_ps(speed_sq), vlim));
                    out_u = _mm256_mul_ps(out_u, slow);
                    out_v = _mm256_mul_ps(out_v, slow);
                }
                _mm256_storeu_ps(nup.add(x), out_u);
                _mm256_storeu_ps(nvp.add(x), out_v);
            } else {
                advect_chunk_fallback(u, v, nup, nvp, y, x, reach, keep, limit, limit_sq);
            }
            x += 8;
        }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    {
        for x in x0..x1 {
            let idx = row + x;
            let fx = (x as f32 - u[idx] * reach).max(0.0).min(limit);
            let fy = (y as f32 - v[idx] * reach).max(0.0).min(limit);
            let ix = fx as usize;
            let iy = fy as usize;
            let tx = fx - ix as f32;
            let ty = fy - iy as f32;
            let from = iy * N + ix;
            let mut nu = unsafe { blend_unchecked(u, from, tx, ty) } * keep;
            let mut nv = unsafe { blend_unchecked(v, from, tx, ty) } * keep;
            let s2 = nu * nu + nv * nv;
            if s2 > limit_sq {
                let slow = SPEED_LIMIT / s2.sqrt();
                nu *= slow;
                nv *= slow;
            }
            next_u[idx] = nu;
            next_v[idx] = nv;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_push_becomes_a_travelling_vortex_pair_not_a_source() {
        let mut water = FluidGrid::new(72.0);
        for _ in 0..12 {
            water.push(Vec2::ZERO, Vec2::new(3.0, 0.0));
            water.step(1.0 / 60.0, 0.0);
        }
        let after_push = water.mean_divergence();
        for _ in 0..40 {
            water.step(1.0 / 60.0, 0.0);
        }
        let front = (1..24).map(|i| water.sample(Vec2::new(i as f32 * 0.5, 0.0)).x).fold(0.0, f32::max);
        assert!(front > 1.0, "jet must travel forward, fastest {front}");
        let (above, below) = (water.sample(Vec2::new(0.5, 3.0)), water.sample(Vec2::new(0.5, -3.0)));
        assert!(above.x < 0.0 && below.x < 0.0, "water must return around the jet: {above:?} {below:?}");
        assert!(after_push < 0.01, "divergence {after_push}");
    }
}
