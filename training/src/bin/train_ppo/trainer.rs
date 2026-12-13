use std::{env, fs, io::Write, path::PathBuf, time::Instant};
use tch::{Cuda, Device, nn, nn::OptimizerConfig};
use training::network::build_network_with_size;

#[path = "batch.rs"]
mod batch;
use batch::{Batch, GroupStats, PolicyClip, PolicyTargets};

#[path = "rollout.rs"]
mod rollout;
use rollout::{Episode, grouped_self_play, rollout};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const GAMES: usize = 128;
const EVAL_DEALS: usize = 128;
const LR: f64 = 1e-5;
const DEFAULT_GROUP_SIZE: usize = 4;

#[allow(dead_code)] // Each binary selects one mode.
#[derive(Clone, Copy, PartialEq)]
pub enum TrainingMode {
    Ppo,
    SoftplusPpo,
    Grpo,
    CorrectedGrpo,
    GroupMeanPpo,
    Gspo,
}

/// Consecutive games replay the same deal. Compare each seat only with itself.
fn group_stats(episodes: &[Episode], group_size: usize) -> (Vec<[GroupStats; 2]>, usize) {
    assert!(episodes.len().is_multiple_of(group_size));
    let mut stats = vec![[GroupStats::default(); 2]; episodes.len()];
    let mut tied = 0;
    for (group, output) in episodes
        .chunks_exact(group_size)
        .zip(stats.chunks_exact_mut(group_size))
    {
        for seat in 0..2 {
            let mean = group.iter().map(|game| game.score(seat)).sum::<f32>() / group_size as f32;
            let variance = group
                .iter()
                .map(|game| (game.score(seat) - mean).powi(2))
                .sum::<f32>()
                / group_size as f32;
            let stat = GroupStats {
                mean,
                std: variance.sqrt(),
            };
            if stat.std == 0. {
                tied += 1;
            }
            for row in &mut *output {
                row[seat] = stat;
            }
        }
    }
    (stats, tied)
}

fn zero_value_output(store: &nn::VarStore) -> Result<()> {
    let _no_grad = tch::no_grad_guard();
    let output = store.root() / "value" / "out";
    for name in ["weight", "bias"] {
        let _ = output
            .get(name)
            .ok_or("missing value output parameter")?
            .f_zero_()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_correction_is_zero_and_groups_keep_separate_seat_statistics() -> Result<()> {
        let device = Device::Cpu;
        let store = nn::VarStore::new(device);
        let net = build_network_with_size(&store.root(), 1, 16);
        zero_value_output(&store)?;
        let mut games = grouped_self_play(&net, 17, 1, DEFAULT_GROUP_SIZE, true, device)?;
        for (i, game) in games.iter_mut().enumerate() {
            for seat in &game.players {
                assert!(!seat.decisions.is_empty());
                assert!(seat.decisions.iter().all(|d| d.value == 0.));
            }
            game.winner = Some(0);
            game.players[0].played = [2, 2, 6, 6][i];
            game.players[1].played = 6;
        }
        let (groups, tied) = group_stats(&games, DEFAULT_GROUP_SIZE);
        assert_eq!(tied, 1);
        for [first, second] in groups {
            assert_eq!((first.mean, first.std), (4., 2.));
            assert_eq!((second.mean, second.std), (3., 0.));
            assert_eq!(second.advantage(3., 1.), 0.);
        }
        let (pairs, tied) = group_stats(&games, 2);
        assert_eq!(tied, 4);
        assert_eq!(
            pairs.iter().map(|row| row[0].mean).collect::<Vec<_>>(),
            [2., 2., 6., 6.]
        );
        Ok(())
    }
}

pub fn train(mode: TrainingMode) -> Result<()> {
    let started = Instant::now();
    let mut args = env::args_os().skip(1).peekable();
    let group_size = if args.next_if(|a| a == "--group-size").is_some() {
        if !matches!(mode, TrainingMode::Grpo | TrainingMode::Gspo) {
            return Err("--group-size is supported by train_grpo and train_gspo".into());
        }
        let size: usize = args
            .next()
            .ok_or("expected --group-size N")?
            .to_string_lossy()
            .parse()?;
        if size < 2 || !GAMES.is_multiple_of(size) {
            return Err(format!(
                "group size must be at least 2 and divide the {GAMES} games per round"
            )
            .into());
        }
        size
    } else {
        DEFAULT_GROUP_SIZE
    };
    let clip = if args.next_if(|a| a == "--clip-range").is_some() {
        if mode != TrainingMode::Gspo {
            return Err("--clip-range is supported by train_gspo".into());
        }
        let mut bound = || -> Result<f64> {
            Ok(args
                .next()
                .ok_or("expected --clip-range LOW HIGH")?
                .to_string_lossy()
                .parse()?)
        };
        let (low, high) = (bound()?, bound()?);
        if !(0. < low && low < 1. && 1. < high && high.is_finite()) {
            return Err("clip bounds must be finite and satisfy 0 < LOW < 1 < HIGH".into());
        }
        PolicyClip::Hard { low, high }
    } else if mode == TrainingMode::SoftplusPpo {
        PolicyClip::Softplus { tau: 0.02 }
    } else {
        PolicyClip::STANDARD
    };
    let checkpoint =
        PathBuf::from(args.next().ok_or(
            "expected BC_CHECKPOINT NEW_RUN_DIRECTORY [TOTAL_ROUNDS] [SEED] [SAVE_EVERY] [PREVIOUS_RUN COMPLETED_ROUNDS]",
        )?);
    let output = PathBuf::from(args.next().ok_or("missing run directory")?);
    let rounds: usize = args
        .next()
        .map(|s| s.to_string_lossy().parse())
        .transpose()?
        .unwrap_or(10);
    let seed: u64 = args
        .next()
        .map(|s| s.to_string_lossy().parse())
        .transpose()?
        .unwrap_or_else(rand::random);
    let save_every: Option<usize> = args
        .next()
        .map(|s| s.to_string_lossy().parse())
        .transpose()?;
    let previous_run = args.next().map(PathBuf::from);
    let completed_rounds = match &previous_run {
        Some(_) => args
            .next()
            .ok_or("previous run requires its completed round number")?
            .to_string_lossy()
            .parse::<usize>()?,
        None => 0,
    };
    if completed_rounds >= rounds
        || (previous_run.is_some() && completed_rounds == 0)
        || save_every == Some(0)
        || args.next().is_some()
    {
        return Err(
            "expected a positive save interval and total rounds greater than completed rounds"
                .into(),
        );
    }
    let device = if cfg!(feature = "cuda") {
        if !Cuda::is_available() {
            return Err("CUDA unavailable".into());
        }
        Device::Cuda(0)
    } else {
        Device::Cpu
    };

    // This trainer starts from the four-layer, width-192 sequence BC policy.
    tch::manual_seed(seed as i64);
    let mut store = nn::VarStore::new(device);
    let net = build_network_with_size(&store.root(), 4, 192);
    store.load(&checkpoint)?;
    let mut reference_store = nn::VarStore::new(device);
    let reference = build_network_with_size(&reference_store.root(), 4, 192);
    reference_store.copy(&store)?;
    let group_value = matches!(
        mode,
        TrainingMode::CorrectedGrpo | TrainingMode::GroupMeanPpo
    );
    if let Some(previous_run) = &previous_run {
        store.load(previous_run.join(format!("round-{completed_rounds:05}.safetensors")))?;
        tch::manual_seed(seed.wrapping_add((completed_rounds * GAMES) as u64) as i64);
    } else if group_value {
        // Keep the BC encoder and hidden features; every initial correction must be zero.
        zero_value_output(&store)?;
    }
    let use_groups = group_value || matches!(mode, TrainingMode::Grpo | TrainingMode::Gspo);
    let sequence_level = mode == TrainingMode::Gspo;
    let deals = if use_groups {
        GAMES / group_size
    } else {
        GAMES
    };
    let mut optimizer = nn::Adam::default().build(&store, LR)?;
    fs::create_dir(&output)?;
    let (low, high) = clip.bounds();
    let clip_setting = if clip.bounds() == PolicyClip::STANDARD.bounds() {
        "0.2".to_owned()
    } else {
        format!("[{low},{high}]")
    };
    let mut settings = format!(
        "device={device:?} BC={} seed={seed} rounds={rounds} games={GAMES} steps=128 epochs=2 lr={LR} clip={clip_setting} gamma=1 value_weight={} grad_norm=1 eval_deals={EVAL_DEALS} save_every={}",
        checkpoint.display(),
        if use_groups && !group_value { 0. } else { 0.5 },
        save_every.unwrap_or(1)
    );
    if use_groups {
        let algorithm = match mode {
            TrainingMode::CorrectedGrpo => "corrected_GRPO",
            TrainingMode::GroupMeanPpo => "group_mean_PPO",
            TrainingMode::Gspo => "GSPO",
            _ => "GRPO",
        };
        let scaling = if mode == TrainingMode::GroupMeanPpo {
            "none"
        } else {
            "population"
        };
        settings.push_str(&format!(" algorithm={algorithm} deals_per_round={deals} group_size={group_size} std={scaling} kl_beta=0"));
    }
    if mode == TrainingMode::GroupMeanPpo {
        settings.push_str(" R=group_mean_terminal_score_per_seat policy_advantage=G_t-R-V_old value_prediction=R+V value_head_target=G_t-R fresh_value_output=zero");
    } else if mode == TrainingMode::CorrectedGrpo {
        settings.push_str(
            " policy_advantage=(R_i-mu+V_old)/sigma z_t=mu-past_rewards value_prediction=z_t-V value_target=G_t tied_policy_advantage=0 fresh_value_output=zero",
        );
    }
    if sequence_level {
        settings.push_str(&format!(" ratio=seat_geometric_mean clip_low={low} clip_high={high} reduction=mean_over_seat_trajectories"));
    }
    if let PolicyClip::Softplus { tau } = clip {
        settings.push_str(&format!(" algorithm=softplus_ppo tau={tau}"));
    }
    if let Some(previous_run) = previous_run {
        settings.push_str(&format!(
            " previous_run={} completed_rounds={completed_rounds} optimizer=fresh_adam",
            previous_run.display()
        ));
    }
    println!("{settings}");
    fs::write(output.join("run.txt"), settings)?;
    let mut log = fs::File::create_new(output.join("training.csv"))?;
    writeln!(
        log,
        "round,pass,decisions,seat0_wins,mean_score,max_ratio_error,clip_fraction,policy_loss,{}",
        if sequence_level {
            "tied_seat_groups,trajectories,active_clip_count,clipped_decisions"
        } else if group_value {
            "tied_seat_groups,value_mse"
        } else if use_groups {
            "tied_seat_groups"
        } else {
            "value_mse"
        }
    )?;
    for round in completed_rounds..rounds {
        let first_seed = seed.wrapping_add((round * deals) as u64);
        let episodes = if use_groups {
            grouped_self_play(&net, first_seed, deals, group_size, group_value, device)?
        } else {
            rollout(&net, None, first_seed, deals, device)?
        };
        let seat0_wins = episodes.iter().filter(|e| e.winner == Some(0)).count();
        let mean_score = episodes
            .iter()
            .map(|e| e.score(0) + e.score(1))
            .sum::<f32>()
            / (2 * GAMES) as f32;
        let grouped = use_groups.then(|| group_stats(&episodes, group_size));
        let targets = match &grouped {
            Some((a, _)) if sequence_level => PolicyTargets::SeatSequences(a),
            Some((a, _)) if mode == TrainingMode::GroupMeanPpo => {
                PolicyTargets::GroupMeanReturns(a)
            }
            Some((a, _)) if mode == TrainingMode::CorrectedGrpo => {
                PolicyTargets::CorrectedGroupedActions(a)
            }
            Some((a, _)) => PolicyTargets::GroupedActions(a),
            None => PolicyTargets::Returns,
        };
        let batch = Batch::from_games(&episodes, round == 0, targets, device, usize::MAX)?;
        drop(episodes);
        let decisions = batch.positions.size()[0];
        for pass in 1..=2 {
            let ([max_delta, clipped, policy_loss, value_mse], sequence_clips) =
                batch.update(&net, &mut optimizer, pass, clip)?;
            let (metric_name, metric) = grouped
                .as_ref()
                .map_or(("value_mse", value_mse), |(_, tied)| {
                    ("tied_seat_groups", *tied as f64)
                });
            println!(
                "round={} pass={pass} decisions={decisions} max_ratio_error={max_delta:.6} clip_fraction={clipped:.4} {metric_name}={metric:.3}",
                round + 1
            );
            write!(
                log,
                "{},{pass},{decisions},{seat0_wins},{mean_score},{max_delta},{clipped},{policy_loss},{metric}",
                round + 1
            )?;
            if group_value {
                write!(log, ",{value_mse}")?;
            }
            if let Some(stats) = sequence_clips {
                write!(
                    log,
                    ",{},{},{}",
                    stats.trajectories, stats.active, stats.clipped_decisions
                )?;
            }
            writeln!(log)?;
            log.flush()?;
        }
        let completed = round + 1;
        if completed % save_every.unwrap_or(1) == 0 || completed == rounds {
            let pending = output.join("pending.safetensors");
            let latest = output.join("latest.safetensors");
            store.save(&pending)?;
            if save_every.is_some() {
                let snapshot = output.join(format!("round-{completed:05}.safetensors"));
                fs::rename(&pending, &snapshot)?;
                fs::copy(&snapshot, &pending)?;
                println!(
                    "saved round={completed} elapsed_seconds={:.3}",
                    started.elapsed().as_secs_f64()
                );
            }
            fs::rename(pending, latest)?;
        }
    }
    // Verify the actual saved weights, then evaluate them on separate deals.
    store.load(output.join("latest.safetensors"))?;
    let eval_seed = seed ^ (1u64 << 63);
    let eval = rollout(&net, Some(&reference), eval_seed, EVAL_DEALS, device)?;
    let mut results = fs::File::create_new(output.join("evaluation.csv"))?;
    writeln!(results, "seed,learner_seat,won,learner_score,bc_score")?;
    let mut wins = [0; 2];
    let mut scores = [0.; 2];
    for (i, e) in eval.iter().enumerate() {
        let seat = i % 2;
        let won = usize::from(e.winner == Some(seat));
        wins[seat] += won;
        scores[0] += e.score(seat);
        scores[1] += e.score(1 - seat);
        writeln!(
            results,
            "{},{seat},{won},{},{}",
            eval_seed.wrapping_add((i / 2) as u64),
            e.score(seat),
            e.score(1 - seat)
        )?;
    }
    println!(
        "paired greedy evaluation vs BC: wins={wins:?} out of {EVAL_DEALS} each; mean scores learner={:.3} bc={:.3}",
        scores[0] / eval.len() as f32,
        scores[1] / eval.len() as f32
    );
    println!(
        "total_elapsed_seconds={:.3}",
        started.elapsed().as_secs_f64()
    );
    Ok(())
}
