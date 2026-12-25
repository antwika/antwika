//! What the worker's script calls.

use crate::crew::Crew;
use antwika_domain::cores;
use antwika_runtime::distant::{Keeper, Told};
use std::cell::RefCell;
use std::time::Duration;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn milliseconds() -> f64;
}

fn now() -> Duration {
    Duration::try_from_secs_f64(milliseconds() / 1000.0).unwrap_or_default()
}

static CREW: Crew = Crew::new(now);

thread_local! {
    static KEEPER: RefCell<Option<Keeper>> = const { RefCell::new(None) };
}

/// Makes the calling worker the engine's: what it has to tell the page.
///
/// # Errors
///
/// An engine that does not load.
#[wasm_bindgen]
pub fn begin() -> Result<Vec<u8>, String> {
    console_error_panic_hook::set_once();
    cores::work_on(&CREW);
    let made = crate::keeper(now)?;
    KEEPER.with(|keeper| *keeper.borrow_mut() = Some(made));
    let build = option_env!("ANTWIKA_BUILD").unwrap_or_default().to_string();
    Ok(Told::Ready { build }.encode())
}

/// Does what the page asks: what there is to tell it of that, if anything.
#[wasm_bindgen]
pub fn hear(ask: &[u8]) -> Option<Vec<u8>> {
    KEEPER.with(|keeper| keeper.borrow_mut().as_mut()?.hear(ask))
}

/// Makes the calling worker one of the threads that help the engine's:
/// it does not return.
#[wasm_bindgen]
pub fn help() {
    console_error_panic_hook::set_once();
    CREW.help(|| true);
}

/// The module and the memory, for the workers that share them.
#[wasm_bindgen]
pub fn shared() -> Vec<JsValue> {
    vec![wasm_bindgen::module(), wasm_bindgen::memory()]
}
