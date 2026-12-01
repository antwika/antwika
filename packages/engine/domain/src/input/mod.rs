//! Input (D-13): integer events stamped with the tick they apply to.
mod input_event;
mod input_log;

pub use input_event::InputEvent;
pub use input_log::{decode_log, encode_log};
