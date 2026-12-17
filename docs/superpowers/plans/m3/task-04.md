### Task 4: Lowering a contract to IR and loading contracts

**Design:** §3, §4, §5, §6 (step 1), §9

**Files:**
- `crates/erkin_core/src/lower.rs`: `lower_contract`
- New: `crates/erkin_meta/src/load.rs`

**Consumes:**
- `parse_contract`, `ContractFile` (Task 1)
- `ContractRef` (Task 2)
- `Inst::Meta`, `MetaFn`, `LoadedContract`, `ContractSet` (Task 3)

**Produces:**

```rust
// erkin_core::lower
pub struct ContractIr { pub module: Module, pub parse_hook: Option<FuncId>, pub lower_hook: Option<FuncId> }
pub fn lower_contract(file: &ContractFile, base: Option<&ContractIr>) -> Result<ContractIr, Diagnostic>

// erkin_meta::load
pub struct SearchPaths { pub project_src: PathBuf, pub user: Option<PathBuf>, pub install: Option<PathBuf> }
impl SearchPaths { pub fn from_env(project_src: &Path, exe_dir: Option<&Path>) -> SearchPaths }
pub trait HostFactory { fn host_for(&mut self, deps: &ContractSet) -> Box<dyn FormHost + '_>; }
pub struct NoFormsFactory;   // always NoForms
pub fn load_contracts(refs: &[ContractRef], paths: &SearchPaths, project_root: &Path, f: &mut dyn HostFactory)
    -> Result<ContractSet, (PathBuf, Diagnostic)>
```

**Rules — `lower_contract`:**
- Hooks and helpers are lowered with the M2 rules: a single namespace, labels, no `static`.
- `meta.x(args)` → the arguments, then `Meta { func, args }`.
  - An unknown `x` gives E0007. If the argument count does not match `MetaFn::arity` → E0009.
- `base.parse(a)` / `base.lower(a)` → a call to the corresponding function of the `base` module.
  - To avoid name clashes, the `base`'s functions are added to the module under the names `base$parse`, `base$lower` and `base$<helper>`.
  - If there is no `base`, or no such hook → E0047.
- Inheritance: if a hook is not written, the `base`'s is used. If there is no `lower` anywhere in the chain → E0045: "the contract has no `lower` hook".
- `Module.main` is meaningless in a contract module; it is left as 0.

**Rules — `load_contracts`:**
- **Lookup:** the order in design §5.
  - `SearchPaths::from_env` reads `ERKIN_HOME` (otherwise `HOME`/`USERPROFILE` + `.erkin`) and `UNCLE_CONTRACTS_DIR` (otherwise `exe_dir/contracts`).
  - If a name is not found → E0046, with the searched paths listed. If a path is not found, also E0046.
- **Chain:**
  - For `extends <its own name>`, the lookup starts **one level below** the level where the file was found.
  - Any other name is looked up in the normal order. If a path is given, exactly that file is used.
  - `chain` is kept in the order `[itself, the one below, …]`.
- **`uses`:**
  - Dependencies are loaded first, then the contract itself is read with `parse_contract(src, f.host_for(&set_so_far))`.
  - A cycle gives E0049. Using its own name gives E0048.
  - Dependencies go into the `ContractSet`. `exposed[i]` is `true` only for contracts listed in the config; the application sees only their keywords (`Expander::new(set, true)`). While reading a contract, `host_for` sees all dependencies (`only_exposed = false`).
- **Keyword table:**
  - Owning a core keyword gives E0043. Core keywords: `fn let return if else label goto static raw clobbers` and the built-in names.
  - If two contracts own the same word → E0044, with both contracts' names.
- **Diagnostic path:** when returning an error, the path in `(PathBuf, Diagnostic)` is the contract file the diagnostic belongs to.

- [ ] **Step 1: Write the failing tests.** The tests set up real contract files in temporary directories. `SearchPaths` is given by hand; environment variables are not touched.

```rust
#[test] fn meta_call_ir()                    // lower { return meta.int(5) } → [PushInt(5), Meta{Int,1}, Return]
#[test] fn unknown_meta()                    // meta.nope() → E0007
#[test] fn meta_arity()                      // meta.int(1, 2) → E0009
#[test] fn lookup_order_project_first()      // same name on three levels → chain[0] is the project file, chain.len()==1 (no extends)
#[test] fn lookup_user_then_install()        // not in the project → the user's
#[test] fn not_found_lists_paths()           // E0046, three paths in the message
#[test] fn extends_one_level_down()          // project `extends while` + user `extends while` + installation → chain.len()==3
#[test] fn extends_target_missing()          // E0047
#[test] fn hook_inheritance()                // the project writes only lower → parse_hook from the one below (Some)
#[test] fn base_lower_call()                 // `base.lower(f)` → a `base$lower` function in the module and a Call to it
#[test] fn no_lower_at_all()                 // E0045
#[test] fn uses_cycle()                      // a uses b, b uses a → E0049
#[test] fn self_use()                        // E0048
#[test] fn core_keyword_cannot_be_owned()    // keywords [if] → E0043
#[test] fn word_in_two_contracts()           // E0044, two names in the message
#[test] fn contract_by_path()                // ContractRef::Path → no lookup
```

- [ ] **Step 2:** Run the tests and see them fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` → PASS, zero warnings.
- [ ] **Step 5: Commit** ("M3 Task 4: contract loading, the extends chain and the contract's IR").
