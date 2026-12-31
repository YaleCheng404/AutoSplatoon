#include "bt_defaults.h"

esp_bt_controller_config_t autosplatoon_bt_controller_config_default(void) {
    esp_bt_controller_config_t cfg = BT_CONTROLLER_INIT_CONFIG_DEFAULT();
    return cfg;
}
