/* Sieve of Eratosthenes: counts the primes below 10 000 000 and prints the count. */
#include <stdio.h>

#define N 10000000

static unsigned char composite[N]; /* one byte per number, zeroed in BSS */

int main(void) {
    unsigned long count = 0;
    for (unsigned long i = 2; i < N; i++) {
        if (!composite[i]) {
            count++;
            for (unsigned long j = i * i; j < N; j += i)
                composite[j] = 1;
        }
    }
    printf("%lu\n", count);
    return 0;
}
