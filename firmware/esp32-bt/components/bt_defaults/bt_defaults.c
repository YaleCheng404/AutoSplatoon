#include "bt_defaults.h"

#include <string.h>
#include "esp_sdp_api.h"

esp_bt_controller_config_t autosplatoon_bt_controller_config_default(void) {
    esp_bt_controller_config_t cfg = BT_CONTROLLER_INIT_CONFIG_DEFAULT();
    return cfg;
}

static void autosplatoon_sdp_cb(esp_sdp_cb_event_t event, esp_sdp_cb_param_t *param) {
    if (event == ESP_SDP_INIT_EVT && param != NULL && param->init.status == ESP_SDP_SUCCESS) {
        esp_bluetooth_sdp_dip_record_t dip_record = {
            .hdr = {
                .type = ESP_SDP_TYPE_DIP_SERVER,
            },
            .vendor = 0x057E,
            .vendor_id_source = 0x0002,
            .product = 0x2009,
            .version = 0x0100,
            .primary_record = true,
        };
        (void)esp_sdp_create_record((esp_bluetooth_sdp_record_t *)&dip_record);
    }
}

esp_err_t autosplatoon_sdp_init(void) {
    esp_err_t err = esp_sdp_register_callback(autosplatoon_sdp_cb);
    if (err != ESP_OK) {
        return err;
    }
    return esp_sdp_init();
}

extern uint8_t __real_BTM_SetDeviceClass(uint8_t dev_class[3]);

uint8_t __wrap_BTM_SetDeviceClass(uint8_t dev_class[3]) {
    uint8_t cod[3];
    memcpy(cod, dev_class, sizeof(cod));
    // Keep bit 0x2000 set so Switch 1/2 recognize CoD 0x002508 even in General Discoverable mode.
    cod[1] |= 0x20;
    return __real_BTM_SetDeviceClass(cod);
}

uint8_t __wrap_BTM_SetPowerMode(uint8_t pm_id, uint8_t *remote_bda, void *p_mode) {
    (void)pm_id;
    (void)remote_bda;
    (void)p_mode;
    // Suppress Bluedroid bta_dm_pm sniff/unsniff requests that collide with Switch LMP control.
    return 0;
}
