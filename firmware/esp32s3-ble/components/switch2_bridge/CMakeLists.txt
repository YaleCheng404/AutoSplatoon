idf_component_register(
  SRCS "switch2_bridge.cpp"
  INCLUDE_DIRS "include"
  REQUIRES switch2_pro nvs
)
target_compile_features(${COMPONENT_LIB} PRIVATE cxx_std_23)
