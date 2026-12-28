#pragma once

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
  uint16_t buttons_lo;
  uint8_t buttons_hi;
  float lx;
  float ly;
  float rx;
  float ry;
} s2_input_t;

bool s2_pro_init(const char *device_name);
void s2_pro_set_input(const s2_input_t *input);
bool s2_pro_is_connected(void);
bool s2_pro_is_paired(void);
bool s2_pro_is_streaming(void);
bool s2_pro_clear_bond(void);
bool s2_pro_wake_console(void);

#ifdef __cplusplus
}
#endif
