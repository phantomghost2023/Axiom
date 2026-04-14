#include <stdio.h>

// Declare the Axiom system entry point
extern void ArrayBackendTest_start();

// C implementation of std_io_print
void std_io_print(double* msg) {
    printf("[Axiom Array Trace]: %f\n", *msg);
}

// C implementation of std_math_sqrt
#include <math.h>
double std_math_sqrt(double x) {
    return sqrt(x);
}

int main() {
    printf("=== Axiom Beta-4: Array Backend Test ===\n");
    ArrayBackendTest_start();
    return 0;
}
