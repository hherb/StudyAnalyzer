//! The same run on this Mac: `host <model.gguf> <vectors.bin> <context> <passes>`.

use std::ffi::{c_int, CString};

/// A Mac run does not ask for the thermal state.
extern "C" fn no_thermal_state() -> c_int {
    -1
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = |i: usize| CString::new(args[i].as_str()).expect("a path without NUL");
    let number = |i: usize| args[i].parse().expect("a number");
    let (model, vectors) = (path(0), path(1));
    // SAFETY: both strings live to the end of `main`.
    let code = unsafe {
        embedder_phone::spike_run(
            model.as_ptr(),
            vectors.as_ptr(),
            number(2),
            number(3),
            no_thermal_state,
        )
    };
    std::process::exit(code);
}
