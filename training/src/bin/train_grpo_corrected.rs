#[path = "train_ppo/trainer.rs"]
mod trainer;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    trainer::train(trainer::TrainingMode::CorrectedGrpo)
}
