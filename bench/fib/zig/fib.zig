// Naive recursive Fibonacci: computes fib(35) and prints it.
// Written against Zig 0.16 (std.Io: stdout is written through the process's Io instance).
const std = @import("std");

fn fib(n: u64) u64 {
    if (n < 2) return n;
    return fib(n - 1) + fib(n - 2);
}

pub fn main(init: std.process.Init) !void {
    const result = fib(35);
    var buf: [64]u8 = undefined;
    var out = std.Io.File.stdout().writerStreaming(init.io, &buf);
    try out.interface.print("{d}\n", .{result});
    try out.interface.flush();
}
