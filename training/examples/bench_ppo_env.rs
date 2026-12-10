//! Sample a PPO workload once, then replay only the environment on one CPU thread.
use cards3k_rs::{Action, Event};
use std::{
    env,
    fs::File,
    hint::black_box,
    io::{BufWriter, Write},
    path::Path,
    time::{Duration, Instant},
};
use tch::{Device, nn, nn::OptimizerConfig};
use training::{
    encoding::DecisionEncoder, network::build_network_with_size, policy::LegalPolicyActions,
    teacher::training_game,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[allow(dead_code)] // This benchmark only exercises the PPO target.
#[path = "../src/bin/train_ppo/batch.rs"]
mod batch;
#[allow(dead_code)]
#[path = "../src/bin/train_ppo/rollout.rs"]
mod rollout;

struct ShortRun {
    games: Vec<Vec<usize>>,
    rollout_s: f64,
    update_s: f64,
    metrics: Vec<[f64; 4]>,
}

fn train(checkpoint: &Path, steps: usize, seed: u64) -> Result<ShortRun> {
    tch::set_num_threads(1);
    let mut store = nn::VarStore::new(Device::Cpu);
    let net = build_network_with_size(&store.root(), 4, 192);
    store.load(checkpoint)?;
    let mut optimizer = nn::Adam::default().build(&store, 1e-5)?;
    tch::manual_seed(seed as i64);
    let mut episodes = Vec::new();
    let mut games = Vec::new();
    let mut left = steps;
    let start = Instant::now();
    while left > 0 {
        let deal = seed.wrapping_add(games.len() as u64);
        let episode = rollout::rollout(&net, None, deal, 1, Device::Cpu)?
            .pop()
            .unwrap();
        let mut decisions: Vec<_> = episode.players.iter().flat_map(|p| &p.decisions).collect();
        decisions.sort_unstable_by_key(|d| d.position);
        decisions.truncate(left);
        left -= decisions.len();
        games.push(decisions.iter().map(|d| d.action as usize).collect());
        episodes.push(episode);
    }
    let sampled = Instant::now();
    let prefix = games.last().map(Vec::len).unwrap();
    let batch = batch::Batch::from_games(
        &episodes,
        false,
        batch::PolicyTargets::Returns,
        Device::Cpu,
        prefix,
    )?;
    assert_eq!(batch.positions.size()[0], steps as i64);
    drop(episodes);
    let mut metrics = Vec::new();
    for pass in 1..=2 {
        metrics.push(
            batch
                .update(&net, &mut optimizer, pass, batch::PolicyClip::STANDARD)?
                .0,
        );
    }
    Ok(ShortRun {
        games,
        rollout_s: (sampled - start).as_secs_f64(),
        update_s: sampled.elapsed().as_secs_f64(),
        metrics,
    })
}

fn replay(
    games: &[Vec<usize>],
    seed: u64,
    mut trace: Option<&mut dyn Write>,
) -> Result<[Duration; 4]> {
    let mut elapsed = [Duration::ZERO; 4];
    for (offset, ids) in games.iter().enumerate() {
        let deal = seed.wrapping_add(offset as u64);
        let mut game = training_game(deal);
        let mut encoders = game
            .avatars()
            .each_ref()
            .map(|p| DecisionEncoder::new(p.id()));
        let game_start = Instant::now();
        for &id in ids {
            let seat = game.current_avatar();
            let start = Instant::now();
            let tokens = encoders.each_mut().map(|e| e.token(&game).unwrap());
            black_box(&tokens);
            let encoded = Instant::now();
            let choices = LegalPolicyActions::new(&game);
            let mask = choices.mask();
            black_box(&mask);
            let judged = Instant::now();
            let action = choices
                .get(id)
                .ok_or("sampled action missing on replay")?
                .clone();
            let spent = match &action {
                Action::PlayCards { cards, .. } => cards.len(),
                _ => 0,
            };
            let events = game.next_events(action);
            let winner = events.iter().find_map(|e| match e {
                Event::GameEnded { .. } => Some(seat),
                _ => None,
            });
            let advanced = Instant::now();
            elapsed[0] += encoded - start;
            elapsed[1] += judged - encoded;
            elapsed[2] += advanced - judged;
            if let Some(out) = trace.as_deref_mut() {
                let legal: Vec<_> = choices.iter().map(|(i, _)| i).collect();
                let winner = winner.map_or(-1, |s| s as i32);
                writeln!(
                    out,
                    "{{\"seed\":{deal},\"seat\":{seat},\"action\":{id},\"legal\":{legal:?},\"tokens\":{tokens:?},\"spent\":{spent},\"winner\":{winner}}}"
                )?;
            }
        }
        elapsed[3] += game_start.elapsed();
    }
    Ok(elapsed)
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [checkpoint, output, steps, seed, repeats] = args.as_slice() else {
        return Err("expected CHECKPOINT TRACE.jsonl STEPS SEED REPEATS".into());
    };
    let steps = steps.to_str().unwrap().parse()?;
    let seed = seed.to_str().unwrap().parse()?;
    let repeats: usize = repeats.to_str().unwrap().parse()?;
    if steps == 0 || repeats == 0 {
        return Err("steps and repeats must be positive".into());
    }
    let run = train(Path::new(checkpoint), steps, seed)?;
    let mut out = BufWriter::new(File::create(output)?);
    replay(&run.games, seed, Some(&mut out))?;
    for _ in 0..repeats {
        let timings = replay(&run.games, seed, None)?.map(|t| t.as_secs_f64());
        writeln!(out, "{{\"rust_seconds\":{timings:?}}}")?;
    }
    writeln!(
        out,
        "{{\"rust_rollout_s\":{},\"rust_update_s\":{},\"metrics\":{:?}}}",
        run.rollout_s, run.update_s, run.metrics
    )?;
    out.flush()?;
    println!(
        "Recorded {steps} decisions from {} deals and timed {repeats} Rust replays.",
        run.games.len()
    );
    Ok(())
}
