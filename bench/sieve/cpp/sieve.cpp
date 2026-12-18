// Sieve of Eratosthenes: counts the primes below 10 000 000 and prints the count.
#include <cstdint>
#include <iostream>
#include <vector>

int main() {
    constexpr std::uint64_t N = 10000000;
    std::vector<unsigned char> composite(N, 0); // one byte per number
    std::uint64_t count = 0;
    for (std::uint64_t i = 2; i < N; i++) {
        if (!composite[i]) {
            count++;
            for (std::uint64_t j = i * i; j < N; j += i)
                composite[j] = 1;
        }
    }
    std::cout << count << '\n';
    return 0;
}
