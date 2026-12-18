// Sieve of Eratosthenes: counts the primes below 10 000 000 and prints the count.
package main

import "fmt"

const N = 10000000

var composite [N]byte // one byte per number, zeroed

func main() {
	var count uint64
	for i := 2; i < N; i++ {
		if composite[i] == 0 {
			count++
			for j := i * i; j < N; j += i {
				composite[j] = 1
			}
		}
	}
	fmt.Println(count)
}
