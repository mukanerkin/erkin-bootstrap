# Step 2 — Memory and data structures, profiles — design

Date: 2026-12-13 · Status: **approved by the user** (2026-12-13)

Parent documents: [uncle-design/](uncle-design/README.md) (§4.5 profile and config, §8.1 capability ladder),
[b15-syntax-conveniences.md](b15-syntax-conveniences.md), the language as it is today [docs/spec.md](../../spec.md).

## 1. Why

Erkin programs cannot work with data whose size is unknown at run time: there is no growable text, list or
dictionary. The books' 12 "heap" projects wait for this; the first step of the main customer, **MukanMarket** (users
and sessions: HTTP headers as a dictionary, the body as text, a list of users), cannot be written without them.

**History:** the old Erkin (`/projects/erkin`, `kam`) never used dynamic memory; everything was fixed BSS arrays (a
256 KB source limit), and the "devil's advocate" document counted this as a fundamental flaw. The user's preference
in that project (`Talepler.md` §10; verbatim quote, in Turkish): *"Kullanıcı input'u gibi boyutu belirsiz veriler
için heap kullanabiliriz ama ne var ne yok her şeyin stack üzerinde olmasını istiyorum."* — "We can use the heap for
data of unknown size such as user input, but I want everything else, whatever there is, to be on the stack." On
profiles (§8.2; verbatim quote): *"Falcon 9 ya da Bitcoin farklı çalışır; profiller zaten tam olarak bunun için
var."* — "Falcon 9 or Bitcoin work differently; that is exactly what profiles are for."

## 2. Decisions (with the user, 2026-12-13)

1. **The allocator does not go into the core.** Not every project wants to allocate memory (the clean-core
   principle). Memory models come in `erkin-contracts` as contracts and libraries; using `mmap`, without libc.
2. **The memory model is chosen by profile; anyone can write their own model.** A profile is, as in design §4.5, a
   bundle of contracts + prohibitions. In this step the profile mechanism is actually built (today there is only
   `profile = none`).
3. **Default model: a block-bound region, like the stack.** `region { … }` opens a region on entry and frees all of
   it on exit: its lifetime is bound to the block like the stack, its size is free (the dynamic form of the user's
   "everything on the stack" preference). In MukanMarket every HTTP request is a region.
4. **Second model: manual allocation** (the `alloc` contract: `mem_alloc` / `mem_free`), for long-lived data deleted
   one by one. A garbage collector and other models later, as packages.
5. **Containers are independent of the allocator:** dynamic text, list, dictionary. Because its keys may come from an
   attacker, the dictionary uses **SipHash** with a random key (hash flooding).
6. **Known limit:** passing the allocator as an interface needs function pointers (step 3). Until then the set of
   memory models is closed: containers choose internally between the active region and the manual allocator. A user
   can write their own model as a contract today; having the ready-made containers use it comes in step 3.

## 3. The approved syntax

```erkin
// src/config.erkin
layer = sys
profile = web                      // the profile chooses contracts and the memory model
contracts = [enum, match]          // added to the profile's (profile < config < command)
```

```erkin
// profiles/web.erkin
profile web {
    contracts [region, types, while, for]
}

// profiles/aerospace.erkin
profile aerospace {
    contracts [types, while, for]
    forbid [heap]
}
```

```erkin
use text, list, map

fn request(raw_bytes: *u8, n: u64) -> u64 {
    region {
        let headers = map_new()
        let body = buf_new()
        buf_append(body, raw_bytes, n)
        map_set(headers, "Host", buf_text(body))
    }
    return 0
}
```

## 4. Profiles (uncle + core)

- **Profile file:** `profile <name> { contracts [...]  forbid [...] }`; any other key is E0075. One profile per file;
  file name = profile name.
- **Search order** (the same as for contracts): `<project>/src/profiles/<name>.erkin` →
  `$ERKIN_HOME/profiles/<name>.erkin` (otherwise `~/.erkin/profiles`) → `<uncle directory>/profiles/<name>.erkin`
  (or `UNCLE_PROFILES_DIR`). If not found, E0075, with the paths searched in the message. `profile = none` brings
  nothing (today's behaviour, binaries identical).
- **Merging:** config's `contracts` list is added to the profile's (the profile first, order preserved; a contract
  written twice counts once). `with profile:x` overrides config. (No `exclude` in this step.)
- **Capabilities:** `provides [heap]` in the contract header (a list of words). If a contract that provides a
  capability in the profile's `forbid` list enters the project (directly, from the profile, or through a
  `uses`/`extends` chain), **E0074**: the profile, contract and capability names in the message. The check rests on
  the declaration; the code is not inspected (design §4.5).
- `uncle check` prints a profile line: `profile web → <file>`.
- **Introduction (user decision, 2026-12-13):** every official profile must have a `profiles/<name>.md` next to it:
  what it is for, which contracts it brings, what it forbids, an example `config.erkin`. The official profiles live
  in `erkin-contracts/profiles/` for now (versioned with the contracts). Later a separate **profile pool** repository
  keeps the index of profiles and uncle gains a search/install command; that is a separate design round.

## 5. `region` and `alloc` (erkin-contracts)

- **`libs [mem]` in the contract header** (a core/uncle addition): the library modules the contract's expanded code
  relies on. uncle adds these modules to the project (with the directory `use` search) and makes them visible **only
  in the expanded code**; the user's own files cannot see them without `use`ing them.
- **`region { block }`** (`contracts/region.erkin`, `provides [heap]`, `libs [mem]`): `mem_region_open()` on entry,
  `mem_region_close(r)` on every exit from the block. For `return`s in the block the core provides a meta function:
  `meta.before_returns(block, stmt)` (turns every `return e` in the block into `let t = e; <stmt>; return t`; does not
  enter inner `fn`s). A `break`/`continue` that leaves the region towards outside the loop, and a `goto` out of it,
  are E0045 (a contract diagnostic: "close the region first"). Nested regions are allowed; allocation is from the
  innermost one.
- **`alloc`** (`contracts/alloc.erkin`, `provides [heap]`, `libs [mem]`): makes the names `mem_alloc(n)` /
  `mem_free(p)` available to expanded code and to the user (the contract does it with a `program` hook or by making
  the `libs` module visible to the user — left to the implementer).
- **`lib/mem.erkin`:** a region stack (each region made of chunks obtained with `mmap`, growing), a manual allocator
  (size-class free lists, large ones directly with `mmap`/`munmap`). `mem_alloc` takes from the active region if
  there is one, otherwise from the manual allocator; in a project that has only the `region` contract, allocating
  outside a region writes the error by name to stderr and stops the program with **exit 134** (the same on both
  targets). Alignment 8, returned memory zeroed.

## 6. Containers (`erkin-contracts/lib`)

- `lib/buf.erkin` — a dynamic text/byte buffer: `buf_new`, `buf_append`, `buf_push`, `buf_len`, `buf_text`
  (NUL-terminated), `buf_clear`; grows by doubling.
- `lib/list.erkin` — 8-byte elements: `list_new`, `list_push`, `list_get`, `list_set`, `list_len`, `list_pop`. An
  out-of-bounds index stops the program by name (not silently).
- `lib/map.erkin` — a dictionary with text or number keys: `map_new`, `map_set`, `map_get`, `map_has`, `map_del`,
  `map_len`, iteration in insertion order. SipHash-1-3, the key from `getrandom` at program start; open addressing.
- Containers talk to memory only through `mem_alloc` and, when growing, `mem_grow` (in a region a new place + copy; in
  the manual model it gives the old one back); they do not call `mem_free`.
- If containers are used without a memory contract (or a profile that brings one), the diagnostic gives a hint:
  *"choose a memory model: `profile = web` or `contracts = [region]`"*.
- The containers' signatures are fixed in the plan; there are no generics (step 5); typed wrappers are written by hand.

## 7. Completion criterion

- Heap projects from the books (C `vektor` (vector), the Python/Zig word counter, Rust `log-analiz` (log analysis))
  are written with `profile = web`; byte-identical to the reference on both targets.
- A project that uses `region` with `profile = aerospace` is rejected with E0074.
- Allocating outside a region and an out-of-bounds list index stop by name; in the VM memory errors are caught with
  E0067.
- Every old program that uses `profile = none` produces a byte-identical binary.

## 8. Approaches

| | Model | Decision |
|---|---|---|
| A | Manual (like C) | Second package (`alloc`) |
| B | Region (like Zig) | **Default**, block-bound like the stack (`region`) |
| C | Garbage collector | Later as a package, if wanted |
| D | Ownership (like Rust) | No: a big type-system job; the point is to avoid Rust's rigidity |

The choice is made by profile (the user's proposal); the models are packages, the core is not touched.

## 9. Left to the implementer

- The internal layout of `lib/mem.erkin` (chunk sizes, free-list classes).
- How `alloc` makes the names available to the user (§5).
- The dictionary's internal layout (load factor, growth), where the SipHash key is placed.
- Exact per-object checking in the VM (a "checking allocator" that puts every allocation in its own region) is **not
  in this step**; it remains a note.
