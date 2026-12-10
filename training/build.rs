fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if cfg!(feature = "cuda") && std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-msvc")
    {
        // Match LibTorch's CMake target so MSVC loads the CUDA backend at startup.
        println!("cargo::rustc-link-arg=/INCLUDE:?warp_size@cuda@at@@YAHXZ");
        println!("cargo::rustc-link-arg=/DEFAULTLIB:torch_cuda.lib");
    }
}
