// Sieve of Eratosthenes: counts the primes below 10 000 000 and prints the count.
// Written against Zig 0.16 (std.Io: stdout is written through the process's Io instance).
const std = @import("std");

const N: usize = 10_000_000;
var composite: [N]u8 = [_]u8{0} ** N; // one byte per number

pub fn main(init: std.process.Init) !void {
    var count: u64 = 0;
    var i: usize = 2;
    while (i < N) : (i += 1) {
        if (composite[i] == 0) {
            count += 1;
            var j: usize = i * i;
            while (j < N) : (j += i) composite[j] = 1;
        }
    }
    var buf: [64]u8 = undefined;
    var out = std.Io.File.stdout().writerStreaming(init.io, &buf);
    try out.interface.print("{d}\n", .{count});
    try out.interface.flush();
}
