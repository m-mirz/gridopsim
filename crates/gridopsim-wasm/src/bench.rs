//! How long the game's power flow takes: a square of substations, each joined to its neighbours, with
//! every load different at each solve, as weather and time of day will make them.

use gridoxide_core::model::{Generator, Line, Load, Model, Node};
use gridoxide_core::powerflow::PowerFlowOptions;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Bench {
    model: Model,
    loads: Vec<String>,
    solved: u32,
}

#[wasm_bindgen]
impl Bench {
    /// A grid of `side` by `side` buses, 110 kV and 10 km apart, with a plant at each fifth.
    #[wasm_bindgen(constructor)]
    pub fn new(side: usize) -> Self {
        let mut model = Model::new(100.0);
        let node = |x: usize, y: usize| format!("{x},{y}");
        let mut loads = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let id = node(x, y);
                model.nodes.insert(id.clone(), Node::new(110.0));
                if (x + y * side).is_multiple_of(5) {
                    let mut generator = Generator::new(id.clone(), 10.0, 0.0);
                    generator.voltage = Some(115.5);
                    model.generators.insert(id, generator);
                } else {
                    model
                        .loads
                        .insert(id.clone(), Load::new(id.clone(), 2.5, 0.5));
                    loads.push(id);
                }
            }
        }
        model.nodes.get_mut("0,0").expect("the first").reference = Some(0.0);
        for y in 0..side {
            for x in 0..side {
                for (to_x, to_y) in [(x + 1, y), (x, y + 1)] {
                    if to_x < side && to_y < side {
                        let (from, to) = (node(x, y), node(to_x, to_y));
                        let line = Line::new(from.clone(), to.clone(), 1.095, 3.9);
                        model.lines.insert(format!("{from}-{to}"), line);
                    }
                }
            }
        }
        Self {
            model,
            loads,
            solved: 0,
        }
    }

    /// Solves this many times. Whether all had a solution.
    pub fn solve(&mut self, times: u32) -> bool {
        (0..times).all(|_| {
            self.solved += 1;
            for (i, id) in self.loads.iter().enumerate() {
                let phase = f64::from(self.solved) * 0.1 + i as f64;
                let load = self.model.loads.get_mut(id).expect("a load");
                load.p = (2.5 + phase.sin()).into();
            }
            let flow = self.model.power_flow(PowerFlowOptions::default());
            flow.is_ok_and(|flow| flow.converged)
        })
    }
}
