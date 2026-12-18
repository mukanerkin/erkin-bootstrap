# Step 3 — Identity: function pointers and design by contract — design

Date: 2026-12-18 · Status: **drafted by the main session while the user was away** (user instruction,
2026-12-18: "do not wait for me, continue in order; if something should have been different I will say so
later"). Every decision below is marked as the main session's call and is open to the user's review.

Parent documents: [uncle-design/08-roadmap.md](uncle-design/08-roadmap.md) (§8.1, step 3),
[b2-memory-and-data-structures.md](b2-memory-and-data-structures.md) (§2.6: the allocator interface waits for
step 3), [inventory-book-projects.md](inventory-book-projects.md), the language today [docs/spec.md](../../spec.md).

## 1. Why

Two things are missing that the books ask for and that Erkin's own idea depends on:

- **Indirect calls.** Today a call names its target at compile time. Plugin pipelines (Rust `mini-proje-plugin`),
  filter/map/reduce, callbacks, state tables and — promised by step 2 — a memory model that containers receive as
  an interface all need "call the function whose address is in this value".
- **Design by contract.** Erkin's name is "grows through contracts"; the Ada book's projects (`durummakinesi`,
  `siralama`, `ikiliarama`, the capstone `raykilit`) are built on `Pre`/`Post`/invariants. Erkin should express
  them, checked at run time, without a prover.

## 2. Decisions (main session's calls, open to review)

1. **The core gets the smallest possible indirect call; everything else is a contract.**
   - `&f` where `f` is a function name (own file, or a `pub fn` made visible by `use`) is the function's address.
     Today `&name` only accepts locals and parameters; a function name there is E-unknown-name.
   - A new built-in `call(p, a0, …, an)` calls the function at address `p` with the arguments. `call` joins the
     built-in names (cannot be redefined, E0008). No collision exists in today's corpus.
   - The core stays untyped: it does not know the target's arity. **Native:** a wrong address or a wrong argument
     count is undefined (usually SIGSEGV, exit 139). **`target = vm`:** both are diagnosed by name —
     **E0076** (`call` to an address that is not the start of a function) and **E0077** (`call` with n arguments
     to a function that takes m). This is the B0 rule: the VM is the safety net.
   - Native code: `call r64` (`FF /2`), the argument passing identical to a direct call. W^X is unaffected (code
     addresses are only read).
   - Alternatives rejected: (a) C-style "a function name is a value and `p(x)` calls through a local" — makes the
     core read the same text two ways and hides an indirect call behind direct-call syntax; (b) closures in the core
     — a closure is a function pointer plus a context pointer, which a library writes on top of (1) without a core
     change.
2. **The `types` contract gives function pointers a type.**
   - Type expression `fn(T1, …, Tn) -> R` (and `fn(T1, …)` with no result). `&f` has the type of `f`'s signature.
   - `call(p, …)` is checked against `p`'s type: argument count and argument types as for a direct call.
   - Sugar: when `p` is a local or parameter of function type, `p(x)` is rewritten to `call(p, x)` by the `types`
     `program` hook. Without `types`, `p(x)` stays what it is today (an unknown function). A field or element of
     function type is called with `call(s.f, x)` / `call(t[i], x)` (type-checked): `s.f(x)` would need a call on an
     arbitrary expression in the core, which is new syntax and is not added (as-built, Task 2).
3. **Design by contract is an official package, `dbc`, in `erkin-contracts`; no core change.** Statement words at
   the very start of a function body (the core already lets contracts define statement words, as `while`/`match`):

   ```
   fn transition(s: *Signal, next: u64) {
       pre valid_transition(s.state, next)
       post s.state == next
       ...
   }

   fn find(a: *u64, n: u64, x: u64) -> u64 {
       pre is_sorted(a, n)
       post result == n || load64(a + result * 8) == x
       ...
   }
   ```

   - `pre e` — checked on entry, in the order written.
   - `post e` — checked before every `return` and at the end of a function that falls off its end; inside `post`,
     the name `result` is the value being returned (a function with no result cannot use `result`).
   - `assert e` — anywhere; checked where it stands (Ada `pragma Assert`).
   - `invariant e` — inside a loop body; checked at that point on every iteration (Ada `Loop_Invariant`).
   - `pre`/`post` after another statement is **E0078**; `result` in a function with no result, or a local named
     `result` in a function that uses `post … result`, is **E0079**.
   - **A violation** writes `contract violation: <pre|post|assert|invariant> failed in <function> at
     <file>:<line>: <source text of the expression>` to stderr and exits **134** — the same on both targets, the
     same exit code as a memory-model misuse (step 2).
   - Checks are always on in step 3. Turning them off (a profile option) and static proof are later work; the text
     of the condition is kept so a prover can read it.
   - Ada's `Type_Invariant` is written as a `post` on the functions that change the type (as `raykilit` does);
     a dedicated form waits for `class`/`interface`.
   - The `aerospace` profile adds `dbc` to its contracts (it is the profile for safety-critical code).
4. **The allocator interface (closing step 2's known limit).** `lib/mem` gets a model record of function pointers
   (`alloc`, `grow`, `free`); `region` and `alloc` each provide one, and the containers allocate through the
   active record. A user's own memory model becomes usable by the ready-made containers by providing a record.
   Byte identity of programs that do not use containers is preserved.

## 3. Acceptance (from the books)

| Project | Book | Proves |
|---|---|---|
| `durummakinesi` (state machine; the invalid transition stops with a precondition failure) | Ada | `pre`/`post`, violation exit |
| `siralama` (sorting + binary search with Pre/Post) | Ada | `pre`/`post` with `result` |
| `ikiliarama` (binary search with a loop invariant) | Ada | `invariant` |
| **`raykilit`** (railway interlocking; capstone) | Ada | the whole of `dbc` |
| `mini-proje-plugin` (text transformer pipeline) | Rust | indirect calls through a list of function pointers |

Stdout is byte for byte the frozen reference output on both targets. Where Ada's own failure (exit 1 + its runtime's
stderr) differs from Erkin's (exit 134 + the message above), the port's `expected-exit` is 134 and `SOURCE.md` says
why. Every existing program and book port stays byte-identical (nothing changes unless `call`, `&f` or `dbc` is used).

## 4. Left to the builder

The VM's representation of function addresses (it must reject any address that is not a function start); how
`dbc` reuses `meta.before_returns` (today it binds the value to a fresh name, `post` needs that name visible as
`result`, so `dbc` may do its own rewrite); the exact model-record layout in `lib/mem`.

## 5. As built (Task 3, main session approved)

- Two generic read-only meta functions were added for `dbc`'s message: `meta.line(h)` (1-based line, 0 for
  contract-built nodes) and `meta.source_text(h, &buf, max)` (original source text; on a parse cursor, the opening
  word, so a `parse` hook can tell `pre` from `post`). Appended to the end of the meta table: existing binaries
  are unchanged.
- E0078/E0079 come from `dbc` through `meta.error`, so the engine reports them as E0045 with `E0078`/`E0079` at
  the start of the message. A contract-chosen code for `meta.error` is a possible later improvement.
- `invariant` is checked wherever it stands: after `while` is lowered the hook cannot see the loop, so "inside a
  loop body" is a convention, not enforced.
- The memory-model record lives in `lib/memmodel.erkin` (not `lib/mem.erkin`): uncle does not drop unused
  functions, so putting it in `mem` changed the binary of programs that only use `mem`.
- In a single-file program without a file table the violation message prints the file as `input`.
