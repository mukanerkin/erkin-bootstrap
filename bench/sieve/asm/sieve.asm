; Sieve of Eratosthenes: counts the primes below 10 000 000 and prints the count.
; x86-64 Linux, NASM syntax, raw syscalls (no libc) - the same model as Erkin's output.
; Build: nasm -f elf64 sieve.asm -o sieve.o && ld -o sieve sieve.o

%define N 10000000

section .bss
composite: resb N               ; one byte per number, zeroed by the kernel
outbuf:    resb 24

section .text
global _start
_start:
    xor     ebx, ebx            ; rbx = count
    mov     ecx, 2              ; rcx = i
.outer:
    cmp     byte [composite + rcx], 0
    jne     .next
    inc     rbx
    mov     rax, rcx
    imul    rax, rcx            ; rax = j = i * i
    cmp     rax, N
    jae     .next
.inner:
    mov     byte [composite + rax], 1
    add     rax, rcx
    cmp     rax, N
    jb      .inner
.next:
    inc     rcx
    cmp     rcx, N
    jb      .outer

    ; print rbx in decimal followed by '\n'
    lea     rsi, [outbuf + 23]
    mov     byte [rsi], 10
    mov     rax, rbx
    mov     r8d, 10
.digit:
    xor     edx, edx
    div     r8
    add     dl, '0'
    dec     rsi
    mov     [rsi], dl
    test    rax, rax
    jnz     .digit
    lea     rdx, [outbuf + 24]
    sub     rdx, rsi            ; length
    mov     eax, 1              ; write(1, rsi, rdx)
    mov     edi, 1
    syscall
    mov     eax, 60             ; exit(0)
    xor     edi, edi
    syscall
