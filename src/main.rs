use clap::Parser;
mod cli;
mod config;
mod error;

fn main() {
    let _args = cli::Args::parse();
}
