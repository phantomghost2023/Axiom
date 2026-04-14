#include <stdio.h>
#include <windows.h>
#include <stdint.h>

// External functions emitted by Axiom
extern void Ping_start();
extern void Pong_start();

// External global channel buffer emitted by Axiom
extern double PingPong_val;
extern int32_t PingPong_state;

DWORD WINAPI run_ping(LPVOID lpParam) {
    Ping_start();
    return 0;
}

DWORD WINAPI run_pong(LPVOID lpParam) {
    Pong_start();
    return 0;
}

int main() {
    printf("[Axiom Host] Synthesizing Substrate...\n");
    printf("[Axiom Host] Channel 'PingPong' Memory Block Acquired.\n");

    HANDLE threads[2];
    
    printf("[Axiom Host] Spawning System 'Ping' Threads...\n");
    threads[0] = CreateThread(NULL, 0, run_ping, NULL, 0, NULL);
    
    printf("[Axiom Host] Spawning System 'Pong' Threads...\n");
    threads[1] = CreateThread(NULL, 0, run_pong, NULL, 0, NULL);

    printf("[Axiom Host] Lock-Free Physics Engine engaged for 100ms...\n");
    Sleep(100);

    // Terminate infinite loops roughly by grabbing instantaneous state
    double calculated_val = PingPong_val;
    printf("==========================================\n");
    printf("[Axiom Telemetry]\n");
    printf("Logical Handshakes (Count) : %.0f\n", calculated_val);
    printf("==========================================\n");
    printf("[Axiom Host] Substrate Terminated.\n");

    return 0;
}
