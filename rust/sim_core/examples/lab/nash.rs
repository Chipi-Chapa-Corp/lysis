pub const PRECISION: f64 = 1e-4;
const CHECK_EVERY: usize = 64;
const MAX_ITERATIONS: usize = 400_000;
const REPLICATOR_STEPS: usize = 40_000;
const REPLICATOR_PACE: f64 = 0.05;
pub const SUPPORT_FLOOR: f64 = 0.01;

pub type Payoff = [Vec<f64>];

#[derive(Clone, Debug)]
pub struct Equilibrium {
    pub row: Vec<f64>,
    pub column: Vec<f64>,
    pub value: f64,
    pub exploitability: f64,
}

pub fn against(payoff: &Payoff, column: &[f64]) -> Vec<f64> {
    payoff.iter().map(|row| row.iter().zip(column).map(|(x, p)| x * p).sum()).collect()
}

fn facing(payoff: &Payoff, row: &[f64]) -> Vec<f64> {
    let mut gains = vec![0.0; payoff[0].len()];
    for (line, p) in payoff.iter().zip(row) {
        gains.iter_mut().zip(line).for_each(|(g, x)| *g += x * p);
    }
    gains
}

fn best(gains: &[f64]) -> f64 {
    gains.iter().copied().fold(f64::MIN, f64::max)
}

pub fn best_reply_gain(payoff: &Payoff, mixture: &[f64]) -> f64 {
    let gains = against(payoff, mixture);
    best(&gains) - gains.iter().zip(mixture).map(|(g, p)| g * p).sum::<f64>()
}

fn normalized(weights: &[f64]) -> Vec<f64> {
    let total: f64 = weights.iter().sum();
    if total > 0.0 { weights.iter().map(|w| w / total).collect() } else { vec![1.0 / weights.len() as f64; weights.len()] }
}

fn regret(sums: &mut [f64], gains: &[f64], earned: f64) {
    sums.iter_mut().zip(gains).for_each(|(sum, gain)| *sum = (*sum + gain - earned).max(0.0));
}

pub fn regret_matching(payoff: &Payoff) -> Equilibrium {
    let (rows, columns) = (payoff.len(), payoff[0].len());
    let (mut row_regret, mut column_regret) = (vec![0.0; rows], vec![0.0; columns]);
    let (mut row_sum, mut column_sum) = (vec![0.0; rows], vec![0.0; columns]);
    let mut column = normalized(&column_regret);
    let mut iteration = 0;
    loop {
        iteration += 1;
        let row = normalized(&row_regret);
        let losses: Vec<f64> = facing(payoff, &row).iter().map(|g| -g).collect();
        let earned = losses.iter().zip(&column).map(|(g, p)| g * p).sum();
        regret(&mut column_regret, &losses, earned);
        column = normalized(&column_regret);
        let gains = against(payoff, &column);
        let earned = gains.iter().zip(&row).map(|(g, p)| g * p).sum();
        regret(&mut row_regret, &gains, earned);
        let weight = iteration as f64;
        row_sum.iter_mut().zip(&row).for_each(|(sum, p)| *sum += p * weight);
        column_sum.iter_mut().zip(&column).for_each(|(sum, p)| *sum += p * weight);
        if iteration % CHECK_EVERY == 0 {
            let (row, column) = (normalized(&row_sum), normalized(&column_sum));
            let (ceiling, floor) = (best(&against(payoff, &column)), -best(&facing(payoff, &row).iter().map(|g| -g).collect::<Vec<_>>()));
            if ceiling - floor < PRECISION || iteration >= MAX_ITERATIONS {
                return Equilibrium { row, column, value: (ceiling + floor) * 0.5, exploitability: ceiling - floor };
            }
        }
    }
}

pub fn symmetric_nash(payoff: &Payoff) -> (Vec<f64>, f64) {
    let e = regret_matching(payoff);
    let mixture: Vec<f64> = e.row.iter().zip(&e.column).map(|(a, b)| (a + b) * 0.5).collect();
    let gain = best_reply_gain(payoff, &mixture);
    (mixture, gain)
}

pub fn replicator(payoff: &Payoff) -> Vec<f64> {
    let mut share = vec![1.0 / payoff.len() as f64; payoff.len()];
    let mut average = vec![0.0; payoff.len()];
    for _ in 0..REPLICATOR_STEPS {
        let fitness = against(payoff, &share);
        let grown: Vec<f64> = share.iter().zip(&fitness).map(|(p, f)| p * (f * REPLICATOR_PACE).exp()).collect();
        share = normalized(&grown);
        average.iter_mut().zip(&share).for_each(|(sum, p)| *sum += p);
    }
    normalized(&average)
}

pub fn diversity(mixture: &[f64]) -> f64 {
    mixture.iter().filter(|p| **p > 0.0).map(|p| -p * p.ln()).sum::<f64>().exp()
}

pub fn support(mixture: &[f64]) -> usize {
    mixture.iter().filter(|p| **p >= SUPPORT_FLOOR).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_mixture(found: &[f64], wanted: &[f64], slack: f64) {
        let close = found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < slack);
        assert!(close, "{found:?} instead of {wanted:?}");
    }

    #[test]
    fn rock_paper_scissors_is_played_evenly() {
        let rps = [vec![0.0, -1.0, 1.0], vec![1.0, 0.0, -1.0], vec![-1.0, 1.0, 0.0]];
        let (mixture, gain) = symmetric_nash(&rps);
        assert_mixture(&mixture, &[1.0 / 3.0; 3], 1e-3);
        assert!(gain < PRECISION && (diversity(&mixture) - 3.0).abs() < 1e-3 && support(&mixture) == 3);
    }

    #[test]
    fn a_costly_loss_shifts_the_weights_as_theory_says() {
        let weighted = [vec![0.0, -1.0, 2.0], vec![1.0, 0.0, -3.0], vec![-2.0, 3.0, 0.0]];
        let (mixture, gain) = symmetric_nash(&weighted);
        assert_mixture(&mixture, &[0.5, 1.0 / 3.0, 1.0 / 6.0], 2e-3);
        assert!(gain < PRECISION);
        assert_mixture(&replicator(&weighted), &mixture, 0.03);
    }

    #[test]
    fn an_asymmetric_game_has_the_textbook_equilibrium_and_value() {
        let e = regret_matching(&[vec![3.0, -1.0, 2.0], vec![-2.0, 4.0, 5.0]]);
        assert_mixture(&e.row, &[0.6, 0.4], 1e-3);
        assert_mixture(&e.column, &[0.5, 0.5, 0.0], 1e-3);
        assert!((e.value - 1.0).abs() < 1e-3 && e.exploitability < PRECISION);
    }

    #[test]
    fn a_dominant_strategy_takes_everything_and_a_uniform_field_is_exploitable() {
        let game = [vec![0.0, 0.3, 0.3], vec![-0.3, 0.0, 0.1], vec![-0.3, -0.1, 0.0]];
        let (mixture, _) = symmetric_nash(&game);
        assert_mixture(&mixture, &[1.0, 0.0, 0.0], 1e-3);
        assert!((best_reply_gain(&game, &[1.0 / 3.0; 3]) - 0.2).abs() < 1e-9);
        assert_mixture(&replicator(&game), &mixture, 0.03);
    }
}
