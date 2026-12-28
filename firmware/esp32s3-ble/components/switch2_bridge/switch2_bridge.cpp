#include "switch2_bridge.h"

#include <memory>
#include <system_error>

#include "logger.hpp"
#include "nvs.hpp"
#include "switch2_pro.hpp"

namespace {
std::unique_ptr<espp::Switch2Pro> g_controller;
}

extern "C" bool s2_pro_init(const char *device_name) {
  if (g_controller && g_controller->is_initialized()) {
    return true;
  }

  espp::Nvs nvs;
  std::error_code ec;
  nvs.init(ec);
  if (ec) {
    return false;
  }

  espp::Switch2Pro::Config cfg{};
  cfg.device_name = device_name ? device_name : "Pro Controller";
  cfg.wake_console_on_boot_enabled = false;
  cfg.imu_motion_enabled = false;
  cfg.continuous_streaming_enabled = true;
  cfg.log_level = espp::Logger::Verbosity::NONE;

  g_controller = std::make_unique<espp::Switch2Pro>(cfg);
  if (!g_controller->init()) {
    g_controller.reset();
    return false;
  }

  espp::switch2::Pro2InputReport neutral{};
  neutral.set_battery_percent(100, true, true);
  g_controller->set_input_report(neutral);
  return true;
}

extern "C" void s2_pro_set_input(const s2_input_t *input) {
  if (!g_controller || !input) {
    return;
  }

  const uint16_t lo = input->buttons_lo;
  const uint8_t hi = input->buttons_hi;

  espp::switch2::Pro2InputReport report{};
  report.set_battery_percent(100, true, true);
  report.set_a((lo & (1u << 0)) != 0);
  report.set_b((lo & (1u << 1)) != 0);
  report.set_x((lo & (1u << 2)) != 0);
  report.set_y((lo & (1u << 3)) != 0);
  report.set_l((lo & (1u << 4)) != 0);
  report.set_r((lo & (1u << 5)) != 0);
  report.set_zl((lo & (1u << 6)) != 0);
  report.set_zr((lo & (1u << 7)) != 0);
  report.set_minus((lo & (1u << 8)) != 0);
  report.set_plus((lo & (1u << 9)) != 0);
  report.set_lstick((lo & (1u << 10)) != 0);
  report.set_rstick((lo & (1u << 11)) != 0);
  report.set_home((lo & (1u << 12)) != 0);
  report.set_capture((lo & (1u << 13)) != 0);

  report.set_up((hi & (1u << 0)) != 0);
  report.set_down((hi & (1u << 1)) != 0);
  report.set_left((hi & (1u << 2)) != 0);
  report.set_right((hi & (1u << 3)) != 0);

  report.set_left_stick(input->lx, input->ly);
  report.set_right_stick(input->rx, input->ry);
  g_controller->set_input_report(report);
}

extern "C" bool s2_pro_is_connected(void) {
  return g_controller && g_controller->is_connected();
}

extern "C" bool s2_pro_is_paired(void) {
  return g_controller && g_controller->is_paired();
}

extern "C" bool s2_pro_is_streaming(void) {
  return g_controller && g_controller->is_input_streaming();
}

extern "C" bool s2_pro_clear_bond(void) {
  if (!g_controller) {
    return false;
  }
  if (g_controller->is_connected()) {
    g_controller->disconnect();
  }
  return g_controller->clear_bond();
}

extern "C" bool s2_pro_wake_console(void) {
  if (!g_controller) {
    return false;
  }
  return g_controller->wake_console();
}
