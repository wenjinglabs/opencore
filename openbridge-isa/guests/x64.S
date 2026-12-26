// SPDX-License-Identifier: Apache-2.0
.text
.globl _start
_start:
    movq (%rsp), %rdi
    leaq 8(%rsp), %rsi
    call run
    movl %eax, %edi
    movl $60, %eax
    syscall

.globl sys_read
sys_read:
    xorl %eax, %eax
    syscall
    ret

.globl sys_write
sys_write:
    movl $1, %eax
    syscall
    ret
