use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Card3KError {
    #[error("standard cards require a normal suit")]
    MissingSuit,
    #[error("standard cards cannot use joker ranks")]
    JokerRank,
    #[error("special cards require no suit")]
    SpecialCardSuit,
}
