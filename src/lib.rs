mod cli;
mod client;
mod default_keys;
mod getopt;

pub fn initialize() {
    tiri_core::actions::install(&tiri_cmds::ENGINE);
}

pub fn main() {
    initialize();
    cli::run();
}
