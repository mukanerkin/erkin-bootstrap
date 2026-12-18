// Sieve of Eratosthenes: counts the primes below 10 000 000 and prints the count.
const N: usize = 10_000_000;

fn main() {
    let mut composite = vec![0u8; N]; // one byte per number
    let mut count: u64 = 0;
    for i in 2..N {
        if composite[i] == 0 {
            count += 1;
            let mut j = i * i;
            while j < N {
                composite[j] = 1;
                j += i;
            }
        }
    }
    println!("{}", count);
}
