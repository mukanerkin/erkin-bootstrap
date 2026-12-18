// Sieve of Eratosthenes: counts the primes below 10 000 000 and prints the count.
// Not measured on the reference machine (zig was not installed); written against Zig 0.13.
const std = @import("std");

const N: usize = 10_000_000;
var composite: [N]u8 = [_]u8{0} ** N; // one byte per number

pub fn main() !void {
    var count: u64 = 0;
    var i: usize = 2;
    while (i < N) : (i += 1) {
        if (composite[i] == 0) {
            count += 1;
            var j: usize = i * i;
            while (j < N) : (j += i) composite[j] = 1;
        }
    }
    try std.io.getStdOut().writer().print("{d}\n", .{count});
}
