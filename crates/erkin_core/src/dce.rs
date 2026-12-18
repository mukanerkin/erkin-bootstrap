//! Dead-code elimination (Step 4.5, design §1.1): keeps only what is reachable from the entry.
//!
//! Reachable: `main`; the callee of every `Call` and the target of every `AddrFunc` in a reachable function; and the
//! statics and strings those functions mention. Everything else is dropped before code generation, on both targets.
//! Kept items keep their relative order, so a module with nothing dead is returned unchanged. Nothing else is
//! optimised: a reachable function is copied whole.

use crate::ir::{FuncId, Function, Inst, Module};

/// Returns the module without the functions, statics and strings that the entry cannot reach.
/// `uses_args` stays set only if a reachable function reads `argc`/`argv`.
pub fn prune(module: &Module) -> Module {
    let mut live_fn = vec![false; module.functions.len()];
    let mut live_static = vec![false; module.statics.len()];
    let mut live_str = vec![false; module.strings.len()];
    let mut uses_args = false;
    let mut work: Vec<FuncId> = vec![module.main];
    live_fn[module.main] = true;
    while let Some(f) = work.pop() {
        for inst in &module.functions[f].body {
            match inst {
                Inst::Call { func, .. } | Inst::AddrFunc(func) => {
                    if !live_fn[*func] {
                        live_fn[*func] = true;
                        work.push(*func);
                    }
                }
                Inst::AddrStatic(s) => live_static[*s] = true,
                Inst::PushStr(s) => live_str[*s] = true,
                Inst::Argc | Inst::Argv => uses_args = true,
                _ => {}
            }
        }
    }
    let renumber = |live: &[bool]| -> Vec<usize> {
        let mut next = 0;
        live.iter()
            .map(|&l| {
                let id = next;
                next += l as usize;
                id
            })
            .collect()
    };
    let (fmap, smap, tmap) = (renumber(&live_fn), renumber(&live_static), renumber(&live_str));
    let functions: Vec<Function> = module
        .functions
        .iter()
        .zip(&live_fn)
        .filter(|(_, l)| **l)
        .map(|(f, _)| Function {
            body: f
                .body
                .iter()
                .map(|i| match i {
                    Inst::Call { func, args } => Inst::Call { func: fmap[*func], args: *args },
                    Inst::AddrFunc(func) => Inst::AddrFunc(fmap[*func]),
                    Inst::AddrStatic(s) => Inst::AddrStatic(smap[*s]),
                    Inst::PushStr(s) => Inst::PushStr(tmap[*s]),
                    other => other.clone(),
                })
                .collect(),
            ..f.clone()
        })
        .collect();
    Module {
        functions,
        strings: module.strings.iter().zip(&live_str).filter(|(_, l)| **l).map(|(s, _)| s.clone()).collect(),
        statics: module.statics.iter().zip(&live_static).filter(|(_, l)| **l).map(|(s, _)| s.clone()).collect(),
        main: fmap[module.main],
        uses_args: module.uses_args && uses_args,
    }
}
