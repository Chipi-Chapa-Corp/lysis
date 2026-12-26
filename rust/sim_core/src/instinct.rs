pub const TRAITS: usize = 18;

pub type Genes = [u8; TRAITS];

pub const GREENHORN: Genes = [0, 40, 60, 45, 0, 45, 35, 60, 20, 60, 20, 60, 30, 80, 30, 30, 80, 60];

#[derive(Clone, Copy, Debug)]
pub struct Instinct {
    pub stand: f32,
    pub orbit: f32,
    pub patience: f32,
    pub runup: f32,
    pub shield: f32,
    pub strike: f32,
    pub reserve: f32,
    pub spray: f32,
    pub feast: f32,
    pub rush: f32,
    pub bolt: f32,
    pub nerve: f32,
    pub guard: f32,
    pub gulp: f32,
    pub lead: f32,
    pub flank: f32,
    pub lash: f32,
    pub grasp: f32,
}

impl Instinct {
    pub fn read(genes: &Genes) -> Self {
        let mut traits = genes.iter();
        let mut next = |low: f32, high: f32| low + (high - low) * *traits.next().unwrap() as f32 * 0.01;
        Self {
            stand: next(-1.5, 9.0),
            orbit: next(0.0, 1.5),
            patience: next(0.0, 1.0),
            runup: next(1.5, 9.0),
            shield: next(0.0, 1.0),
            strike: next(0.3, 12.0),
            reserve: next(8.0, 75.0),
            spray: next(0.5, 9.0),
            feast: next(4.0, 40.0),
            rush: next(1.0, 16.0),
            bolt: next(0.0, 5.0),
            nerve: next(0.0, 0.55),
            guard: next(0.0, 0.35),
            gulp: next(0.3, 2.2),
            lead: next(0.0, 1.8),
            flank: next(0.0, 5.0),
            lash: next(0.5, 5.0),
            grasp: next(0.0, 1.0),
        }
    }
}
