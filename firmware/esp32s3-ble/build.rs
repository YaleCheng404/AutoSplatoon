fn main() {
    embuild::espidf::sysenv::output();
    // rustc passes -nodefaultlibs to ldproxy, suppressing GCC's trailing -lc/-lm/-lgcc.
    // Re-scan libstdc++/libc/libm/libgcc and ESP-IDF newlib/pthread after ESP-IDF archives.
    println!("cargo:rustc-link-arg=-Wl,--start-group");
    println!("cargo:rustc-link-arg=-lstdc++");
    println!("cargo:rustc-link-arg=-lc");
    println!("cargo:rustc-link-arg=-lm");
    println!("cargo:rustc-link-arg=-lgcc");
    println!("cargo:rustc-link-arg=esp-idf/newlib/libnewlib.a");
    println!("cargo:rustc-link-arg=esp-idf/pthread/libpthread.a");
    println!("cargo:rustc-link-arg=-Wl,--end-group");
}
