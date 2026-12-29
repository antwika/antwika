//! What bodies say to one another (D-92): the topics of an Utterance.

/// Where a thing is: at the Utterance's place.
pub const TELL: u32 = 1;
/// Help, for the speaker lies spent or starving at the place.
pub const HELP: u32 = 2;
/// Talk for its own sake, which warms speaker and listener to each
/// other.
pub const CHAT: u32 = 3;
/// What the speaker feels about another body, `about`: its feeling.
pub const GOSSIP: u32 = 4;
/// A thing the speaker would sell, `about`, for so many coins, its
/// feeling (D-139).
pub const OFFER: u32 = 5;
/// A kind the speaker would buy, `about` the kind's entity, for so many
/// coins, its feeling (D-139).
pub const WANT: u32 = 6;
/// A call to another, `about`, to come and talk (D-513).
pub const CALL: u32 = 7;
/// That another, `about`, lies dead at the place (D-532).
pub const DEATH: u32 = 8;
/// A farewell to one of the dead, `about`, at its funeral (D-533).
pub const FAREWELL: u32 = 9;
