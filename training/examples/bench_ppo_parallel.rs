//! Rust worker for training/python/bench_ppo_parallel.py. The driver assigns identical deals to each backend.
use std::{
    env,
    hint::black_box,
    io::{self, BufRead},
    sync::Barrier,
    thread,
    time::Instant,
};

use cards3k_rs::{Action, Event, GameSession};
use training::{encoding::DecisionEncoder, policy::LegalPolicyActions, teacher::training_game};

#[derive(Debug, PartialEq, Default)]
struct Outcome {
    legal_count: usize,
    spent: usize,
    winner: Option<usize>,
}

struct Deal {
    seed: u64,
    actions: Vec<usize>,
    expected: Outcome,
}

fn play(
    game: &mut GameSession,
    encoders: &mut [DecisionEncoder; 2],
    ids: &[usize],
) -> Result<Outcome, String> {
    let mut outcome = Outcome::default();
    for &id in ids {
        for encoder in &mut *encoders {
            black_box(encoder.token(game).ok_or("missing pre-action token")?);
        }
        let legal = LegalPolicyActions::new(game);
        outcome.legal_count += legal.iter().len();
        black_box(legal.mask());
        let action = legal.get(id).ok_or("illegal trace action")?.clone();
        if let Action::PlayCards { cards, .. } = &action {
            outcome.spent += cards.len();
        }
        let seat = game.current_avatar();
        if game
            .next_events(action)
            .iter()
            .any(|e| matches!(e, Event::GameEnded { .. }))
        {
            outcome.winner = Some(seat);
        }
    }
    Ok(outcome)
}

fn worker(
    deals: &[Deal],
    gate: &Barrier,
    repeats: usize,
) -> Result<Vec<(Instant, Instant)>, String> {
    let mut times = Vec::with_capacity(repeats);
    let mut error = None;
    for round in 0..=repeats {
        let mut games: Vec<_> = deals
            .iter()
            .map(|d| {
                let game = training_game(d.seed);
                let encoders = game
                    .avatars()
                    .each_ref()
                    .map(|p| DecisionEncoder::new(p.id()));
                (game, encoders)
            })
            .collect();
        // Each worker owns its games. Only their decision loops fall inside the wall-time window.
        gate.wait();
        let start = Instant::now();
        let outcomes: Vec<_> = deals
            .iter()
            .zip(&mut games)
            .map(|(d, (game, encoders))| play(game, encoders, &d.actions))
            .collect();
        let end = Instant::now();
        gate.wait(); // No worker starts the next deal setup while another is being measured.
        for (result, deal) in outcomes.into_iter().zip(deals) {
            if result.as_ref() != Ok(&deal.expected) {
                error = Some(format!(
                    "deal {}: expected {:?}, got {:?}",
                    deal.seed, deal.expected, result
                ));
            }
        }
        if round > 0 {
            times.push((start, end));
        }
    }
    error.map_or(Ok(times), Err)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let workers: usize = args.next().ok_or("expected WORKERS REPEATS")?.parse()?;
    let repeats: usize = args.next().ok_or("expected REPEATS")?.parse()?;
    if workers == 0 || repeats == 0 || args.next().is_some() {
        return Err("expected positive WORKERS REPEATS".into());
    }
    let mut shards: Vec<Vec<Deal>> = (0..workers).map(|_| Vec::new()).collect();
    // One line per deal: worker seed total_legal total_spent winner(-1 for unfinished) action_ids...
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_whitespace();
        let shard: usize = fields.next().ok_or("missing shard")?.parse()?;
        let seed = fields.next().ok_or("missing seed")?.parse()?;
        let legal_count = fields.next().ok_or("missing legal count")?.parse()?;
        let spent = fields.next().ok_or("missing spent count")?.parse()?;
        let winner = match fields.next() {
            Some("-1") => None,
            Some("0") => Some(0),
            Some("1") => Some(1),
            _ => return Err("invalid winner".into()),
        };
        let actions = fields.map(str::parse).collect::<Result<Vec<_>, _>>()?;
        if actions.is_empty() {
            return Err("empty deal".into());
        }
        shards.get_mut(shard).ok_or("invalid shard")?.push(Deal {
            seed,
            actions,
            expected: Outcome {
                legal_count,
                spent,
                winner,
            },
        });
    }
    if shards.iter().any(Vec::is_empty) {
        return Err("empty worker shard".into());
    }
    let gate = Barrier::new(workers);
    let times = thread::scope(|scope| {
        let handles: Vec<_> = shards
            .iter()
            .map(|shard| scope.spawn(|| worker(shard, &gate, repeats)))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("worker panicked"))
            .collect::<Result<Vec<_>, _>>()
    })?;
    for round in 0..repeats {
        let first = times.iter().map(|t| t[round].0).min().unwrap();
        let last = times.iter().map(|t| t[round].1).max().unwrap();
        println!("{}", (last - first).as_secs_f64());
    }
    Ok(())
}
