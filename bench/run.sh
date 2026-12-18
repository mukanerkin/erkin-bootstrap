#!/usr/bin/env bash
# Erkin benchmark: builds the same two programs in Erkin, C, C++, assembly, Rust, Zig and Go,
# checks that every binary prints the same result, then measures run time, file size and peak memory.
#
# Usage: bash bench/run.sh            (from anywhere; RUNS=5 by default)
#        RUNS=9 bash bench/run.sh
#        MODE=O0 bash bench/run.sh    (every compiler without optimisation: gcc/g++ -O0, rustc
#                                      opt-level=0, zig Debug, go -N -l; uncle has no optimiser yet,
#                                      so its rows are the same in both modes)
#
# Needs only bash and the toolchains themselves. A missing toolchain is reported as
# "not installed" and its rows are skipped; nothing is installed.
set -euo pipefail

BENCH="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(cd "$BENCH/.." && pwd)"
OUT="$BENCH/out"
RUNS="${RUNS:-5}"
MODE="${MODE:-O2}"
case "$MODE" in
    O2) C_REF="C (gcc -O2)" ;;
    O0) C_REF="C (gcc -O0)" ;;
    *) echo "MODE must be O2 or O0, not '$MODE'" >&2; exit 2 ;;
esac
PROGRAMS=(sieve fib)
declare -A EXPECTED=([sieve]=664579 [fib]=9227465)

have() { command -v "$1" >/dev/null 2>&1; }

rm -rf "$OUT"
mkdir -p "$OUT"

# ---------------------------------------------------------------- uncle
echo "building uncle (cargo build --release) ..." >&2
(cd "$REPO" && cargo build --release -q)
UNCLE="$REPO/target/release/uncle"
export UNCLE_CONTRACTS_DIR="$REPO/contracts"

# ---------------------------------------------------------------- build
# Each entry: "<program>|<label>|<binary path>" or "<program>|<label>|-" when not built.
ROWS=()
add() { ROWS+=("$1|$2|$3"); }

build_all() {
    local p="$1" d="$BENCH/$1" o="$OUT/$1"
    mkdir -p "$o"

    "$UNCLE" compile "$d/erkin/$p" to:"$o" as:erkin >/dev/null
    add "$p" "Erkin (uncle)" "$o/erkin"

    if have gcc; then
        gcc -O2 -o "$o/c" "$d/c/$p.c" && strip "$o/c"
        gcc -O2 -static -o "$o/c-static" "$d/c/$p.c" && strip "$o/c-static"
        add "$p" "C (gcc -O2)" "$o/c"
        add "$p" "C (gcc -O2 -static)" "$o/c-static"
    else
        add "$p" "C (gcc)" -
    fi

    if have g++; then
        g++ -O2 -o "$o/cpp" "$d/cpp/$p.cpp" && strip "$o/cpp"
        g++ -O2 -static -o "$o/cpp-static" "$d/cpp/$p.cpp" && strip "$o/cpp-static"
        add "$p" "C++ (g++ -O2)" "$o/cpp"
        add "$p" "C++ (g++ -O2 -static)" "$o/cpp-static"
    else
        add "$p" "C++ (g++)" -
    fi

    if have nasm && have ld; then
        nasm -f elf64 -o "$o/asm.o" "$d/asm/$p.asm"
        ld -o "$o/asm" "$o/asm.o" && strip "$o/asm" && rm "$o/asm.o"
        add "$p" "Assembly (nasm + ld)" "$o/asm"
    else
        add "$p" "Assembly (nasm + ld)" -
    fi

    if have rustc; then
        rustc --edition 2021 -C opt-level=3 -o "$o/rust" "$d/rust/$p.rs" && strip "$o/rust"
        add "$p" "Rust (rustc -C opt-level=3)" "$o/rust"
    else
        add "$p" "Rust (rustc)" -
    fi

    if have zig; then
        zig build-exe -O ReleaseFast -femit-bin="$o/zig-fast" "$d/zig/$p.zig" && strip "$o/zig-fast"
        zig build-exe -O ReleaseSmall -femit-bin="$o/zig-small" "$d/zig/$p.zig" && strip "$o/zig-small"
        add "$p" "Zig (ReleaseFast)" "$o/zig-fast"
        add "$p" "Zig (ReleaseSmall)" "$o/zig-small"
    else
        add "$p" "Zig (ReleaseFast)" -
        add "$p" "Zig (ReleaseSmall)" -
    fi

    if have go; then
        (cd "$d/go" && GOTOOLCHAIN=local GO111MODULE=off go build -ldflags="-s -w" -o "$o/go" "$p.go")
        add "$p" "Go (go build, stripped)" "$o/go"
    else
        add "$p" "Go (go build)" -
    fi
}

# The same programs, every compiler without optimisation (MODE=O0).
build_all_O0() {
    local p="$1" d="$BENCH/$1" o="$OUT/$1"
    mkdir -p "$o"

    "$UNCLE" compile "$d/erkin/$p" to:"$o" as:erkin >/dev/null
    add "$p" "Erkin (uncle)" "$o/erkin"

    if have gcc; then
        gcc -O0 -o "$o/c" "$d/c/$p.c" && strip "$o/c"
        add "$p" "C (gcc -O0)" "$o/c"
    else
        add "$p" "C (gcc)" -
    fi
    if have g++; then
        g++ -O0 -o "$o/cpp" "$d/cpp/$p.cpp" && strip "$o/cpp"
        add "$p" "C++ (g++ -O0)" "$o/cpp"
    else
        add "$p" "C++ (g++)" -
    fi
    if have nasm && have ld; then
        nasm -f elf64 -o "$o/asm.o" "$d/asm/$p.asm"
        ld -o "$o/asm" "$o/asm.o" && strip "$o/asm" && rm "$o/asm.o"
        add "$p" "Assembly (nasm + ld)" "$o/asm"
    else
        add "$p" "Assembly (nasm + ld)" -
    fi
    if have rustc; then
        rustc --edition 2021 -C opt-level=0 -o "$o/rust" "$d/rust/$p.rs" && strip "$o/rust"
        add "$p" "Rust (rustc -C opt-level=0)" "$o/rust"
    else
        add "$p" "Rust (rustc)" -
    fi
    if have zig; then
        zig build-exe -O Debug -femit-bin="$o/zig" "$d/zig/$p.zig" && strip "$o/zig"
        add "$p" "Zig (Debug)" "$o/zig"
    else
        add "$p" "Zig (Debug)" -
    fi
    if have go; then
        (cd "$d/go" && GOTOOLCHAIN=local GO111MODULE=off go build -gcflags="all=-N -l" -ldflags="-s -w" -o "$o/go" "$p.go")
        add "$p" "Go (go build -gcflags=all=-N -l)" "$o/go"
    else
        add "$p" "Go (go build)" -
    fi
}

for p in "${PROGRAMS[@]}"; do
    echo "building $p ($MODE) ..." >&2
    if [[ "$MODE" == O0 ]]; then build_all_O0 "$p"; else build_all "$p"; fi
done

# ---------------------------------------------------------------- verify
echo "verifying outputs ..." >&2
fail=0
for row in "${ROWS[@]}"; do
    IFS='|' read -r p label bin <<<"$row"
    [[ "$bin" == - ]] && continue
    got="$("$bin")"
    if [[ "$got" != "${EXPECTED[$p]}" ]]; then
        echo "MISMATCH: $p / $label printed '$got', expected '${EXPECTED[$p]}'" >&2
        fail=1
    fi
done
if (( fail )); then
    echo "outputs differ; not measuring" >&2
    exit 1
fi
echo "all outputs identical (sieve=${EXPECTED[sieve]}, fib=${EXPECTED[fib]})" >&2

# ---------------------------------------------------------------- measure
# Wall time of one run in microseconds, using bash's own clock (no extra process).
time_once() {
    local t0 t1
    t0=$EPOCHREALTIME
    "$1" >/dev/null
    t1=$EPOCHREALTIME
    t0=${t0//[.,]/}; t1=${t1//[.,]/}
    echo $(( 10#$t1 - 10#$t0 ))
}

# Prints "best_ms median_ms" for a binary: one warm-up run, then RUNS timed runs.
measure() {
    local bin="$1" i times=()
    "$bin" >/dev/null
    for (( i = 0; i < RUNS; i++ )); do
        times+=("$(time_once "$bin")")
    done
    printf '%s\n' "${times[@]}" | sort -n | awk '
        { t[NR] = $1 }
        END {
            if (NR % 2) med = t[(NR + 1) / 2]; else med = (t[NR / 2] + t[NR / 2 + 1]) / 2
            printf "%.1f %.1f\n", t[1] / 1000, med / 1000
        }'
}

# Peak resident memory (max RSS, KiB) of one run, measured by GNU time; the smallest of 3 runs.
peak_kib() {
    local bin="$1" i best="" m
    for (( i = 0; i < 3; i++ )); do
        m=$( { /usr/bin/time -f %M "$bin" >/dev/null; } 2>&1 | tail -1 )
        if [[ -z "$best" || "$m" -lt "$best" ]]; then best="$m"; fi
    done
    echo "$best"
}

if [[ ! -x /usr/bin/time ]]; then
    echo "GNU time (/usr/bin/time) is needed for the memory column" >&2
    exit 1
fi

echo "measuring ($RUNS runs each, best and median wall time; peak memory) ..." >&2
cpu="$(awk -F': ' '/model name/ { print $2; exit }' /proc/cpuinfo)"
echo
echo "CPU: $cpu"
echo "Mode: $MODE"
echo "Runs: $RUNS per binary (after one warm-up run); time = wall clock, size = bytes of the final stripped file,"
echo "peak memory = maximum resident set size reported by GNU time (KiB, smallest of 3 runs)"
for p in "${PROGRAMS[@]}"; do
    echo
    case "$p" in
        sieve) echo "### sieve: primes below 10 000 000 (memory and loops)" ;;
        fib)   echo "### fib: naive recursive fib(35) (call overhead)" ;;
    esac
    echo
    echo "| Language (build) | Size (bytes) | Peak memory (KiB) | Best (ms) | Median (ms) | Median vs C -$MODE |"
    echo "|---|---:|---:|---:|---:|---:|"
    c_med=""
    lines=()
    for row in "${ROWS[@]}"; do
        IFS='|' read -r rp label bin <<<"$row"
        [[ "$rp" == "$p" ]] || continue
        if [[ "$bin" == - ]]; then
            lines+=("| $label | not installed | - | - | - | - |")
            continue
        fi
        size=$(stat -c %s "$bin")
        mem=$(peak_kib "$bin")
        read -r best med < <(measure "$bin")
        [[ "$label" == "$C_REF" ]] && c_med="$med"
        lines+=("$label|$size|$mem|$best|$med")
    done
    for l in "${lines[@]}"; do
        if [[ "$l" == "|"* ]]; then
            echo "$l"
            continue
        fi
        IFS='|' read -r label size mem best med <<<"$l"
        if [[ -n "$c_med" ]]; then
            ratio=$(awk -v m="$med" -v c="$c_med" 'BEGIN { printf "%.2fx", m / c }')
        else
            ratio="-"
        fi
        echo "| $label | $size | $mem | $best | $med | $ratio |"
    done
done
echo
echo "Toolchains:"
echo "- uncle: $(cd "$REPO" && git rev-parse --short HEAD 2>/dev/null || echo unknown) (this checkout)"
have gcc   && echo "- $(gcc --version | head -1)"
have g++   && echo "- $(g++ --version | head -1)"
have nasm  && echo "- $(nasm --version | head -1); $(LC_ALL=C ld --version | head -1)"
have rustc && echo "- $(rustc --version)"
if have zig; then echo "- zig $(zig version)"; else echo "- zig: not installed"; fi
if have go; then echo "- $(go version)"; else echo "- go: not installed"; fi
