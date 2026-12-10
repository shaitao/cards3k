use std::{
    env, fs,
    io::{BufWriter, Write},
    path::PathBuf,
};

use rand::{SeedableRng, rngs::StdRng, seq::SliceRandom};
use tch::{Cuda, Device, Kind, Tensor, nn, nn::OptimizerConfig};
use training::{
    ActorCritic,
    network::{
        ATTENTION_HEADS, DEFAULT_DEPTH, DEFAULT_WIDTH, build_network_with_size,
        load_network_for_inference,
    },
};

#[path = "train_bc/trajectory.rs"]
mod trajectory;
use trajectory::{Trajectory, decision_batches, decisions, demonstrations, supervised_states};

const TRAIN_GAMES: usize = 8192;
const VALID_GAMES: usize = 1024;
const EPOCHS: usize = 12;
const BATCH_SIZE: usize = 256;
const INITIAL_LR: f64 = 5e-4;
const LR_DECAY: f64 = 0.85;
const PLATEAU_DELTA: f64 = 0.001;
const CONFIRM_EPOCHS: usize = 6;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default)]
struct Metrics {
    loss_sum: f64,
    correct: usize,
    samples: usize,
    by_action: [(usize, usize); 3],
    random_choices: usize,
    changed_ids: usize,
}

impl Metrics {
    fn loss(&self) -> f64 {
        self.loss_sum / self.samples as f64
    }

    fn top1(&self) -> f64 {
        self.correct as f64 / self.samples as f64
    }

    fn write_groups(&self, log: &mut impl Write, split: &str, epoch: usize) -> Result<()> {
        for (name, &(correct, total)) in ["pass", "illusion", "play"].iter().zip(&self.by_action) {
            writeln!(log, "{split},{epoch},{name},{correct},{total}")?;
        }
        Ok(())
    }
}

fn run_epoch(
    net: &ActorCritic,
    device: Device,
    samples: &[Trajectory],
    mut optimizer: Option<&mut nn::Optimizer>,
) -> Result<Metrics> {
    let _eval = optimizer.is_none().then(tch::no_grad_guard);
    let mut metrics = Metrics::default();
    for batch in decision_batches(samples, BATCH_SIZE) {
        let labels: Vec<i64> = batch
            .iter()
            .flat_map(|row| row.targets.iter().map(|&(_, id)| id))
            .collect();
        for row in batch {
            metrics.random_choices += row.random_choices;
            metrics.changed_ids += row.changed_ids;
        }
        let size = labels.len();
        let targets = Tensor::from_slice(&labels).to_device(device);
        let state = supervised_states(net, batch, device);
        let logits = net.raw_policy_logits(&state);
        let loss = logits.cross_entropy_for_logits(&targets);
        let mean_loss = loss.double_value(&[]);
        if !mean_loss.is_finite() {
            return Err(format!("non-finite CE after {} decisions", metrics.samples).into());
        }
        if let Some(opt) = optimizer.as_deref_mut() {
            opt.backward_step(&loss);
        }
        metrics.loss_sum += mean_loss * size as f64;
        let preds = logits.argmax(-1, false);
        if optimizer.is_none() {
            let predictions = Vec::<i64>::try_from(preds.to_device(Device::Cpu))?;
            for (pred, label) in predictions.into_iter().zip(labels) {
                let hit = usize::from(pred == label);
                let group = &mut metrics.by_action[label.min(2) as usize];
                group.0 += hit;
                group.1 += 1;
                metrics.correct += hit;
            }
        } else {
            metrics.correct += preds.eq_tensor(&targets).sum(Kind::Int64).int64_value(&[]) as usize;
        }
        metrics.samples += size;
    }
    Ok(metrics)
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let root = PathBuf::from(args.next().unwrap_or_else(|| "output/training".into()));
    let seed: u64 = args
        .next()
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or_else(rand::random);
    let mut epochs = EPOCHS;
    let mut initial_lr = INITIAL_LR;
    let mut decay = LR_DECAY;
    let mut warm_start = None;
    let mut fresh_deals = false;
    let mut test_games: usize = 0;
    let mut depth = DEFAULT_DEPTH;
    let mut width = DEFAULT_WIDTH;
    let mut exploration = 0.0_f64;
    let mut patience: Option<usize> = None;
    let mut lr_floor = 0.0_f64;
    let mut comparison: Option<(usize, PathBuf)> = None;
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--epochs" => epochs = args.next().ok_or("missing epoch count")?.parse()?,
            "--lr" => initial_lr = args.next().ok_or("missing learning rate")?.parse()?,
            "--decay" => decay = args.next().ok_or("missing LR decay")?.parse()?,
            "--warm-start" => {
                warm_start = Some(PathBuf::from(args.next().ok_or("missing checkpoint")?))
            }
            "--fresh-deals" => fresh_deals = true,
            "--layers" => depth = args.next().ok_or("missing layer count")?.parse()?,
            "--width" => width = args.next().ok_or("missing hidden width")?.parse()?,
            "--exploration" => {
                exploration = args
                    .next()
                    .ok_or("missing random action probability")?
                    .parse()?
            }
            "--patience" => {
                patience = Some(args.next().ok_or("missing validation patience")?.parse()?)
            }
            "--lr-floor" => lr_floor = args.next().ok_or("missing learning rate floor")?.parse()?,
            "--test-games" => test_games = args.next().ok_or("missing test game count")?.parse()?,
            "--compare-checkpoint" => {
                let layers = args
                    .next()
                    .ok_or("missing comparison layer count")?
                    .parse()?;
                let path = args.next().ok_or("missing comparison checkpoint")?;
                comparison = Some((layers, PathBuf::from(path)));
            }
            _ => return Err(format!("unknown option {flag}").into()),
        }
    }
    if epochs == 0 || !initial_lr.is_finite() || initial_lr <= 0.0 || !(0.0 < decay && decay <= 1.0)
    {
        return Err("expected epochs and LR > 0, decay in (0, 1]".into());
    }
    if width <= 0 || width % ATTENTION_HEADS != 0 {
        return Err(format!("width must be a positive multiple of {ATTENTION_HEADS}").into());
    }
    if depth == 0
        || !(0.0..=1.0).contains(&exploration)
        || !(0.0..=initial_lr).contains(&lr_floor)
        || patience == Some(0)
    {
        return Err("invalid depth, exploration, LR floor or patience".into());
    }
    let device = if cfg!(feature = "cuda") {
        if !Cuda::is_available() {
            return Err("CUDA is unavailable".into());
        }
        Device::Cuda(0)
    } else {
        Device::Cpu
    };
    let comparison_net = if let Some((layers, path)) = &comparison {
        if *layers == 0 || test_games == 0 {
            return Err("comparison requires a positive depth and --test-games > 0".into());
        }
        Some(load_network_for_inference(path, *layers, device)?)
    } else {
        None
    };
    fs::create_dir_all(&root)?;
    let directory = root.join(format!("hardai-bc-{seed}"));
    fs::create_dir(&directory)?;
    let mut settings = format!(
        "device={device:?} seed={seed} layers={depth} width={width} normalization=RMSNorm Adam lr={initial_lr} gamma={decay} lr_floor={lr_floor} epochs={epochs} patience={patience:?} plateau_delta={PLATEAU_DELTA} confirm_epochs={CONFIRM_EPOCHS} training_layout=sequence token_projection=79x{width} supervised_batch_target={BATCH_SIZE} fresh_deals={fresh_deals} exploration={exploration} warm_start={warm_start:?} train_games_per_epoch={TRAIN_GAMES} validation_games={VALID_GAMES} test_games={test_games}"
    );
    if let (Some((layers, path)), Some(model)) = (&comparison, &comparison_net) {
        settings.push_str(&format!(
            " comparison_layers={layers} comparison_width={} comparison_checkpoint={}",
            model.width(),
            path.display()
        ));
    }
    fs::write(directory.join("run.txt"), format!("{settings}\n"))?;
    println!("run={} {settings}", directory.display());

    tch::manual_seed(seed as i64);
    let mut rng = StdRng::seed_from_u64(seed);
    let valid_seed = seed.wrapping_add(TRAIN_GAMES as u64);
    let fresh_seed = valid_seed.wrapping_add(VALID_GAMES as u64);
    let mut train = demonstrations(
        if fresh_deals { fresh_seed } else { seed },
        TRAIN_GAMES,
        exploration,
    )?;
    let valid = demonstrations(valid_seed, VALID_GAMES, exploration)?;
    println!(
        "training={TRAIN_GAMES} games/{} decisions; validation={VALID_GAMES} games/{} decisions",
        decisions(&train),
        decisions(&valid)
    );

    let mut store = nn::VarStore::new(device);
    let net = build_network_with_size(&store.root(), depth, width);
    if let Some(path) = warm_start {
        training::network::warm_start(&mut store, &path)?;
    }
    let mut optimizer = nn::Adam::default().build(&store, initial_lr)?;
    let checkpoint = directory.join("initial.safetensors");
    let pending = directory.join("pending.safetensors");
    let mut log = BufWriter::new(fs::File::create_new(directory.join("loss.csv"))?);
    writeln!(
        log,
        "epoch,learning_rate,train_decisions,train_loss,train_top1,validation_decisions,validation_loss,validation_top1,random_choices,random_changed_id"
    )?;
    let baseline = run_epoch(&net, device, &valid, None)?;
    let mut groups = BufWriter::new(fs::File::create_new(directory.join("action_accuracy.csv"))?);
    writeln!(groups, "split,epoch,teacher_action,correct,total")?;
    baseline.write_groups(&mut groups, "validation", 0)?;
    groups.flush()?;
    writeln!(
        log,
        "0,,0,,,{},{:.8},{:.8},0,0",
        decisions(&valid),
        baseline.loss(),
        baseline.top1()
    )?;
    log.flush()?;
    println!(
        "baseline valid_ce={:.5} top1={:.2}%",
        baseline.loss(),
        100.0 * baseline.top1()
    );
    let mut best_loss = baseline.loss();
    let mut best_epoch = 0;
    let mut reference_loss = best_loss;
    let mut last_progress = 0;
    let mut result = BufWriter::new(fs::File::create_new(directory.join("result.txt"))?);
    store.save(&checkpoint)?;
    for epoch in 1_usize.. {
        if fresh_deals && epoch > 1 {
            train.clear();
            let offset = ((epoch - 1) as u64).wrapping_mul(TRAIN_GAMES as u64);
            train = demonstrations(fresh_seed.wrapping_add(offset), TRAIN_GAMES, exploration)?;
        }
        let lr = (initial_lr * decay.powi(epoch as i32 - 1)).max(lr_floor);
        optimizer.set_lr(lr);
        train.shuffle(&mut rng);
        let training = run_epoch(&net, device, &train, Some(&mut optimizer))?;
        let validation = run_epoch(&net, device, &valid, None)?;
        if validation.loss() < best_loss {
            store.save(&pending)?;
            fs::rename(&pending, &checkpoint)?;
            best_loss = validation.loss();
            best_epoch = epoch;
        }
        writeln!(
            log,
            "{epoch},{lr:.12},{},{:.8},{:.8},{},{:.8},{:.8},{},{}",
            decisions(&train),
            training.loss(),
            training.top1(),
            decisions(&valid),
            validation.loss(),
            validation.top1(),
            training.random_choices,
            training.changed_ids
        )?;
        log.flush()?;
        println!(
            "epoch {epoch} lr={lr:.7} train_ce={:.5} valid_ce={:.5} valid_top1={:.2}%",
            training.loss(),
            validation.loss(),
            100.0 * validation.top1()
        );
        validation.write_groups(&mut groups, "validation", epoch)?;
        groups.flush()?;
        if best_loss <= reference_loss - PLATEAU_DELTA {
            reference_loss = best_loss;
            last_progress = epoch;
        }
        if epoch >= epochs
            && patience.is_none_or(|wait| {
                epoch - last_progress >= wait && epoch - best_epoch >= CONFIRM_EPOCHS
            })
        {
            println!(
                "stopped epoch={epoch} last_significant_improvement={last_progress} best_epoch={best_epoch}"
            );
            writeln!(
                result,
                "stopped epoch={epoch} last_significant_improvement={last_progress} best_epoch={best_epoch}"
            )?;
            break;
        }
    }
    let mut loaded = nn::VarStore::new(device);
    let restored = build_network_with_size(&loaded.root(), depth, width);
    loaded.load(&checkpoint)?;
    let verified = run_epoch(&restored, device, &valid, None)?;
    if (verified.loss() - best_loss).abs() > 1e-5 {
        return Err(format!(
            "checkpoint CE {} differs from best {best_loss}",
            verified.loss()
        )
        .into());
    }
    println!(
        "verified epoch={best_epoch} valid_ce={:.5} valid_top1={:.2}% file={}",
        verified.loss(),
        100.0 * verified.top1(),
        checkpoint.display()
    );
    writeln!(
        result,
        "validation CE={:.8} correct={}/{}",
        verified.loss(),
        verified.correct,
        verified.samples
    )?;
    if test_games > 0 {
        let test = demonstrations(
            seed.wrapping_sub(test_games as u64),
            test_games,
            exploration,
        )?;
        let scores = run_epoch(&restored, device, &test, None)?;
        writeln!(
            result,
            "test games={test_games} CE={:.8} correct={}/{}",
            scores.loss(),
            scores.correct,
            scores.samples
        )?;
        scores.write_groups(&mut groups, "test", best_epoch)?;
        if let Some(net) = &comparison_net {
            let reference = run_epoch(net, device, &test, None)?;
            writeln!(
                result,
                "comparison games={test_games} CE={:.8} correct={}/{}",
                reference.loss(),
                reference.correct,
                reference.samples
            )?;
            reference.write_groups(&mut groups, "comparison_test", 0)?;
        }
        groups.flush()?;
        println!(
            "held-out test games={test_games} correct={}/{} ce={:.5} top1={:.3}%",
            scores.correct,
            scores.samples,
            scores.loss(),
            100.0 * scores.top1()
        );
    }
    result.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padded_sequence_loss_and_gradients_match_individual_prefixes() {
        let mut rows = demonstrations(42, 1, 0.2).unwrap();
        for (row, length) in rows.iter_mut().zip([7, 4]) {
            row.steps.truncate(length);
            row.targets.retain(|&(t, _)| t < row.steps.len());
        }
        let store = nn::VarStore::new(Device::Cpu);
        let net = build_network_with_size(&store.root(), 1, DEFAULT_WIDTH);
        let labels: Vec<_> = rows
            .iter()
            .flat_map(|r| r.targets.iter().map(|t| t.1))
            .collect();
        let labels = Tensor::from_slice(&labels);
        let loss_fn = |states: &Tensor| {
            net.raw_policy_logits(states)
                .cross_entropy_for_logits(&labels)
        };
        let parallel_loss = loss_fn(&supervised_states(&net, &rows, Device::Cpu));
        let mut singles = Vec::new();
        for row in &rows {
            for &(t, _) in &row.targets {
                singles.push(net.encode_prefix(&row.steps[..=t], Device::Cpu));
            }
        }
        let prefix_loss = loss_fn(&Tensor::cat(&singles, 0));
        assert!(parallel_loss.allclose(&prefix_loss, 1e-5, 1e-6, false));
        let variables = store.variables();
        let weights = [
            &variables["encoder.input.weight"],
            &variables["encoder.block_0.qkv.weight"],
            &variables["policy.weight"],
        ];
        let parallel = Tensor::run_backward(&[parallel_loss], &weights, false, false);
        let reference = Tensor::run_backward(&[prefix_loss], &weights, false, false);
        for (a, b) in parallel.iter().zip(&reference) {
            assert!(a.allclose(b, 1e-4, 1e-5, false));
        }
    }

    #[test]
    fn exploration_keeps_teacher_labels_and_changes_rollouts() {
        use training::{
            policy::policy_action_id,
            teacher::{teacher_action, training_game},
        };
        let game = training_game(42);
        let first_label = policy_action_id(&game, &teacher_action(&game).unwrap()).unwrap() as i64;
        let random = demonstrations(42, 4, 1.0).unwrap();
        let teacher = demonstrations(42, 4, 0.0).unwrap();
        assert_eq!(random[game.current_avatar()].targets[0], (0, first_label));
        assert_eq!(teacher[game.current_avatar()].targets[0], (0, first_label));
        assert!(
            random
                .iter()
                .all(|row| row.random_choices == row.targets.len())
        );
        assert!(random.iter().any(|row| row.changed_ids > 0));
        assert!(
            teacher
                .iter()
                .all(|row| row.random_choices == 0 && row.changed_ids == 0)
        );
        for pair in random.chunks_exact(2) {
            let mut positions: Vec<_> = pair
                .iter()
                .flat_map(|r| r.targets.iter().map(|t| t.0))
                .collect();
            positions.sort_unstable();
            assert_eq!(positions, (0..pair[0].steps.len()).collect::<Vec<_>>());
        }
    }
}
