//! What the web worker calls. Thin on purpose: JSON in and out, and no game rules.

#[cfg(feature = "bench")]
mod bench;
#[cfg(feature = "bench")]
pub use bench::Bench;

use gridopsim_core::{Command, Data, Game};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn error(message: &str);
}

/// A panic ends the module, and says nothing by itself.
#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|panic| error(&panic.to_string())));
}

#[wasm_bindgen(js_name = Game)]
pub struct JsGame(Game);

#[wasm_bindgen(js_class = Game)]
impl JsGame {
    /// A new game on the island this seed makes.
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32) -> Self {
        Self(Game::new(Data::standard(), seed.into()))
    }

    /// The corners of the coast, `[x, y]` in km, which stay as they are.
    pub fn coast(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.world().island.coast)?)
    }

    pub fn snapshot(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.0.snapshot())?)
    }

    pub fn tick(&mut self) {
        self.0.tick();
    }

    /// Does a command, or says why not.
    pub fn apply(&mut self, command: &str) -> Result<Option<String>, JsError> {
        let command: Command = serde_json::from_str(command)?;
        Ok(self.0.apply(command).err().map(|r| r.to_string()))
    }

    /// What a command would do.
    pub fn quote(&self, command: &str) -> Result<String, JsError> {
        let command: Command = serde_json::from_str(command)?;
        Ok(serde_json::to_string(&self.0.quote(&command))?)
    }

    /// What there is to say of a line not finished yet, over places as `[[x, y], …]`.
    #[wasm_bindgen(js_name = quoteRoute)]
    pub fn quote_route(&self, from: u32, over: &str) -> Result<String, JsError> {
        let over: Vec<[f64; 2]> = serde_json::from_str(over)?;
        Ok(serde_json::to_string(&self.0.quote_route(from, &over))?)
    }

    /// Seconds of play at normal speed that a tick takes.
    #[wasm_bindgen(js_name = secondsPerTick)]
    pub fn seconds_per_tick(&self) -> f64 {
        let time = &self.0.data().time;
        f64::from(time.tick_minutes) / time.minutes_per_second
    }
}
