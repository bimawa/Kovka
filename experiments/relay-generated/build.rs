#![forbid(unsafe_code)]

mod forge;

use std::path::Path;
use std::{env, fs, io};

fn main() -> io::Result<()> {
    let [ignore, restart] = kovka_relay_model::admitted();
    let source = forge::emit(&[("ignore", ignore), ("restart", restart)]);
    let out_dir = env::var_os("OUT_DIR").expect("Cargo must set OUT_DIR");
    fs::write(Path::new(&out_dir).join("relay.rs"), source)
}
