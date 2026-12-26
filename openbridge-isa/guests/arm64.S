// SPDX-License-Identifier: Apache-2.0
.text
.globl _start
_start:
    ldr x0, [sp]
    add x1, sp, #8
    bl run
    mov x8, #93
    svc #0

.globl sys_read
sys_read:
    mov x8, #63
    svc #0
    ret

.globl sys_write
sys_write:
    mov x8, #64
    svc #0
    ret
