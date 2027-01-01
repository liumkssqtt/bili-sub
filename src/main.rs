use clap::Parser;
mod cli;
mod error;

fn main() {
    let _args = cli::Args::parse();
}
