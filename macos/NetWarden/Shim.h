// The Rust app's entry point and the network-extension controls Swift hands it.
// Keep in sync with `MacShim` in crates/netplatform/src/macos/mod.rs.
#include <stddef.h>

typedef struct {
    // Install the extension and turn the proxy and filter on (asynchronous).
    void (*activate)(void);
    // which: 0 proxy, 1 filter. Writes a status message into msg; returns 0 off, 1 waiting,
    // 2 running, 3 failed. which 2: the extension's health report (Health.report), 2 when fresh.
    int (*state)(int which, char *msg, size_t len);
    // Drop the rules (on quit); the proxy and filter keep running.
    void (*stop)(void);
    // The rules for the extension (see policy_text on the Rust side).
    void (*set_policy)(const char *text);
    // Removes the proxy and filter configs and deactivates the system extension; blocks (call off
    // the main thread). Writes a message into msg; returns 0 on success.
    int (*uninstall)(char *msg, size_t len);
    // Writes the app's icon as size x size straight RGBA; returns 1 on success.
    int (*icon)(const char *path, unsigned size, unsigned char *rgba);
} NWShim;

int netwarden_main(NWShim shim);
// CLI mode (`NetWarden <command>`): runs netcli with argv (argv[0] = program); returns the exit code.
int netwarden_cli(NWShim shim, int argc, char *const *argv);
