fn main() {
    embuild::espidf::sysenv::output();
    println!("cargo:rustc-link-arg=-Wl,--wrap=BTM_SetDeviceClass");
    println!("cargo:rustc-link-arg=-Wl,--wrap=BTM_SetPowerMode");
    println!("cargo:rustc-link-arg=-Wl,-u,__wrap_BTM_SetDeviceClass");
    println!("cargo:rustc-link-arg=-Wl,-u,__wrap_BTM_SetPowerMode");
}
