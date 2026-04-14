#include <stdio.h>
#include <pthread.h>
#include <stdint.h>
#include <unistd.h> // For usleep

// External functions emitted by Axiom
extern void Ping_start();
extern void Pong_start();

// External global channel buffer emitted by Axiom
extern double PingPong_val;
extern int32_t PingPong_state;

void *run_ping(void *arg) {
    Ping_start();
    return NULL;
}

void *run_pong(void *arg) {
    Pong_start();
    return NULL;
}

int main() {
    printf("[Axiom Host] Synthesizing Substrate...\n");
    printf("[Axiom Host] Channel 'PingPong' Memory Block Acquired.\n");

    pthread_t threads[2];
    
    printf("[Axiom Host] Spawning System 'Ping' Threads...\n");
    if (pthread_create(&threads[0], NULL, run_ping, NULL) != 0) {
        fprintf(stderr, "Error creating Ping thread\n");
        return 1;
    }
    
    printf("[Axiom Host] Spawning System 'Pong' Threads...\n");
    if (pthread_create(&threads[1], NULL, run_pong, NULL) != 0) {
        fprintf(stderr, "Error creating Pong thread\n");
        return 1;
    }

    printf("[Axiom Host] Lock-Free Physics Engine engaged for 100ms...\n");
    usleep(100 * 1000); // Sleep for 100 milliseconds (usleep takes microseconds)

    // For this example, we don't necessarily want to join the threads
    // as they are expected to run indefinitely in the original design.
    // However, for proper cleanup in a real scenario, pthread_join would be used.
    // pthread_join(threads[0], NULL);
    // pthread_join(threads[1], NULL);

    // Terminate infinite loops roughly by grabbing instantaneous state
    double calculated_val = PingPong_val;
    printf("==========================================\n");
    printf("[Axiom Telemetry]\n");
    printf("Logical Handshakes (Count) : %.0f\n", calculated_val);
    printf("==========================================\n");
    printf("[Axiom Host] Substrate Terminated.\n");

    return 0;
}
