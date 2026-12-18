; Naive recursive Fibonacci: computes fib(35) and prints it.
; x86-64 Linux, NASM syntax, raw syscalls (no libc) - the same model as Erkin's output.
; Build: nasm -f elf64 fib.asm -o fib.o && ld -o fib fib.o

section .bss
outbuf: resb 24

section .text
global _start

; fib(rdi) -> rax, naive recursion; preserves rbx
fib:
    cmp     rdi, 2
    jae     .rec
    mov     rax, rdi
    ret
.rec:
    push    rbx
    push    rdi
    dec     rdi
    call    fib                 ; fib(n - 1)
    mov     rbx, rax
    pop     rdi
    sub     rdi, 2
    call    fib                 ; fib(n - 2)
    add     rax, rbx
    pop     rbx
    ret

_start:
    mov     edi, 35
    call    fib

    ; print rax in decimal followed by '\n'
    lea     rsi, [outbuf + 23]
    mov     byte [rsi], 10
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
