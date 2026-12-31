#pragma once
#include <stdint.h>
#include "esp_bt.h"
#include "esp_err.h"

#ifdef __cplusplus
extern "C" {
#endif

esp_bt_controller_config_t autosplatoon_bt_controller_config_default(void);
esp_err_t autosplatoon_sdp_init(void);

#ifdef __cplusplus
}
#endif
