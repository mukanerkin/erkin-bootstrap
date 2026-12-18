/* Naive recursive Fibonacci: computes fib(35) and prints it. */
#include <stdio.h>

static unsigned long fib(unsigned long n) {
    if (n < 2)
        return n;
    return fib(n - 1) + fib(n - 2);
}

int main(void) {
    printf("%lu\n", fib(35));
    return 0;
}
