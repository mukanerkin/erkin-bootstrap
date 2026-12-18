// Naive recursive Fibonacci: computes fib(35) and prints it.
// Not measured on the reference machine (zig was not installed); written against Zig 0.13.
const std = @import("std");

fn fib(n: u64) u64 {
    if (n < 2) return n;
    return fib(n - 1) + fib(n - 2);
}

pub fn main() !void {
    try std.io.getStdOut().writer().print("{d}\n", .{fib(35)});
}
