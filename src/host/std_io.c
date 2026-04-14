// std_io.c - Axiom Standard Library C Implementation (Beta-3 Phase 3)
//
// This file provides the physical implementation of Axiom's FFI contracts.
// The borrows/consumes semantics are enforced by Axiom's LinearSemanticPass,
// but this C code must respect the contracts at runtime.
//
// Contract Compliance:
// - borrows(msg): We READ from msg but NEVER call free(msg)
// - consumes(buf): We take ownership and MUST call free(buf)
// - borrows(src, dst): We READ from src and WRITE to dst, no frees

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// ============================================================================
// std.io - I/O Operations
// ============================================================================

/**
 * std_io_print - Print a float value to stdout
 * 
 * Contract: borrows(msg)
 * - Axiom retains ownership of msg
 * - We can READ *msg but must NOT free it
 * - Axiom will handle cleanup via Ghost-Free
 */
void std_io_print(float* msg) {
    if (msg == NULL) {
        printf("[Axiom Hardware Trace]: NULL (contract violation!)\n");
        return;
    }
    
    // BORROW: Read the value, but don't take ownership
    printf("[Axiom Hardware Trace]: %f\n", *msg);
    
    // NOTE: We do NOT call free(msg) here!
    // Axiom's LinearSemanticPass guarantees msg is still ALIVE after this call.
}

/**
 * std_io_readline - Read a float value into buffer
 * 
 * Contract: borrows(buf)
 * - Axiom owns buf, we just write to it
 * - Returns the number of bytes read
 */
float std_io_readline(float* buf) {
    if (buf == NULL) {
        return -1.0f;
    }
    
    // BORROW: Write to the buffer, but don't take ownership
    // For demonstration, we'll write a fixed value
    *buf = 42.0f;
    
    // Return bytes "read" (simulated)
    return sizeof(float);
}

// ============================================================================
// std.mem - Memory Operations
// ============================================================================

/**
 * std_mem_copy - Copy data from src to dst
 * 
 * Contract: borrows(src), borrows(dst)
 * - Axiom owns both pointers
 * - We READ from src and WRITE to dst
 * - Neither pointer is freed
 */
void std_mem_copy(float* src, float* dst) {
    if (src == NULL || dst == NULL) {
        return;
    }
    
    // BORROW both: read src, write dst
    *dst = *src;
    
    // NOTE: We do NOT free either pointer!
    // Both remain owned by Axiom after this call.
}

/**
 * std_mem_alloc - Allocate a new buffer
 * 
 * Contract: Returns ownership to Axiom
 * - We allocate with malloc
 * - Axiom becomes the owner (will track in alive_facts)
 * - Axiom will eventually free it (explicit or Ghost-Free)
 */
float* std_mem_alloc(float size) {
    // Allocate enough space for at least one float
    size_t count = (size_t)size;
    if (count == 0) count = 1;
    
    float* buf = (float*)malloc(count * sizeof(float));
    
    if (buf != NULL) {
        // Initialize to zero
        memset(buf, 0, count * sizeof(float));
    }
    
    // Transfer ownership to Axiom
    // Axiom's LinearSemanticPass will add this to alive_facts
    return buf;
}

/**
 * std_mem_free - Free a buffer
 * 
 * Contract: consumes(buf)
 * - Axiom transfers ownership to us
 * - We MUST free the buffer
 * - Axiom marks buf as MOVED (no further use allowed)
 */
void std_mem_free(float* buf) {
    if (buf == NULL) {
        return;
    }
    
    // CONSUME: We now own this pointer, free it
    printf("[Axiom Hardware Trace]: Freeing buffer at %p\n", (void*)buf);
    free(buf);
    
    // NOTE: After this call, Axiom's LinearSemanticPass marks buf as MOVED.
    // Any attempt to use buf in Axiom code will trigger a compile-time error!
}

// ============================================================================
// std.math - Mathematical Operations
// ============================================================================

/**
 * std_math_sqrt - Compute square root
 * 
 * Contract: Pure function (no pointers)
 * - Just math, no ownership semantics
 */
float std_math_sqrt(float x) {
    if (x < 0.0f) {
        return 0.0f;  // Simplified error handling
    }
    
    // Simple sqrt implementation (or use math.h)
    float result = x;
    for (int i = 0; i < 10; i++) {
        result = 0.5f * (result + x / result);
    }
    return result;
}
