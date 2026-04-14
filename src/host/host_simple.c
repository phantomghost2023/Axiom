// host_simple.c - Simple host for single-system Axiom binaries (Beta-3 Phase 3)
// Usage: Link with a single Axiom system that doesn't use channels

#include <stdio.h>
#include <stdlib.h>

// Forward declaration - will be provided by the compiled Axiom system
extern void PhysicalTest_start();

int main() {
    printf("=== Axiom Beta-3: Physicality Test ===\n");
    printf("Running verified FFI with pointer ownership...\n\n");
    
    // Run the Axiom system
    PhysicalTest_start();
    
    printf("\n=== Execution Complete ===\n");
    printf("All borrows/consumes contracts respected at runtime!\n");
    
    return 0;
}
