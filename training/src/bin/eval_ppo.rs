use std::{
    env, fs,
    io::{BufWriter, Write},
    path::PathBuf,
};
use tch::{Cuda, Device, nn};
use training::network::build_network_with_size;

#[allow(dead_code)]
#[path = "train_ppo/rollout.rs"]
mod rollout;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let reference_path = args.next().ok_or("missing reference checkpoint")?;
    let output = args.next().ok_or("missing output CSV")?;
    let seed: u64 = args
        .next()
        .ok_or("missing deal seed")?
        .to_string_lossy()
        .parse()?;
    let deals: usize = args
        .next()
        .ok_or("missing deal count")?
        .to_string_lossy()
        .parse()?;
    let checkpoints: Vec<PathBuf> = args.map(PathBuf::from).collect();
    if deals == 0 || checkpoints.is_empty() {
        return Err("expected positive deal count and at least one candidate checkpoint".into());
    }
    let device = if cfg!(feature = "cuda") {
        if !Cuda::is_available() {
            return Err("CUDA unavailable".into());
        }
        Device::Cuda(0)
    } else {
        Device::Cpu
    };
    let mut base = nn::VarStore::new(device);
    let reference = build_network_with_size(&base.root(), 4, 192);
    base.load(reference_path)?;
    let mut store = nn::VarStore::new(device);
    let learner = build_network_with_size(&store.root(), 4, 192);
    let mut csv = BufWriter::new(fs::File::create_new(output)?);
    writeln!(
        csv,
        "checkpoint,deal_seed,win_seat0,win_seat1,score_diff_seat0,score_diff_seat1"
    )?;
    for path in checkpoints {
        store.load(&path)?;
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("invalid checkpoint name")?;
        let mut wins = 0;
        for offset in (0..deals).step_by(128) {
            let first = seed.wrapping_add(offset as u64);
            let count = 128.min(deals - offset);
            let games = rollout::rollout(&learner, Some(&reference), first, count, device)?;
            for (i, pair) in games.chunks_exact(2).enumerate() {
                let w0 = usize::from(pair[0].winner == Some(0));
                let w1 = usize::from(pair[1].winner == Some(1));
                let d0 = pair[0].score(0) - pair[0].score(1);
                let d1 = pair[1].score(1) - pair[1].score(0);
                wins += w0 + w1;
                writeln!(
                    csv,
                    "{name},{},{w0},{w1},{d0},{d1}",
                    first.wrapping_add(i as u64)
                )?;
            }
        }
        csv.flush()?;
        println!("{name} {wins}/{} wins", 2 * deals);
    }
    Ok(())
}
