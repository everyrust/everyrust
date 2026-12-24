#ifndef EVERYRUST_H
#define EVERYRUST_H

#include <stddef.h>
#include <stdint.h>

// These functions are defined by the Rust macro `everyrust_ui::export_app!`.

// Bytes owned by Rust. Give them back with `everyrust_free`.
typedef struct EveryrustBytes {
    uint8_t *data;
    size_t len;
} EveryrustBytes;

// The name of the Rust library.
EveryrustBytes everyrust_name(void);
EveryrustBytes everyrust_start(void);
EveryrustBytes everyrust_dispatch(const uint8_t *data, size_t len);
EveryrustBytes everyrust_resolve(const uint8_t *data, size_t len);
void everyrust_free(EveryrustBytes bytes);

#endif
