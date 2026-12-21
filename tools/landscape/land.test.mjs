import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { initSync, Sim, steps_per_day } from "../../target/landscape/sim_wasm.js";
import { recover } from "./recovery.mjs";

initSync({ module: readFileSync(new URL("../../target/landscape/sim_wasm_bg.wasm", import.meta.url)) });

for (const occupied of [false, true]) {
  for (const reload of [false, true]) {
    test(`seed 2 reaches Level 5 with ${occupied ? "an advance" : "an exchange"}, reload=${reload}`, t => {
      t.diagnostic(recover(Sim, steps_per_day(), occupied, reload));
    });
  }
}
