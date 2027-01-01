//! Disposable: the chain of docs/explanation/brief-impact-research.md, from a snapshot to
//! products and capabilities. `run.sh` holds the commands. Nothing here is production code.
mod catalog;
mod chain;
mod inventory;
mod measure;

use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["inventory", data] => inventory::run(&catalog::load(data)),
        ["families", data, roles] => {
            catalog::families(&catalog::load(data), &catalog::roles(roles))
        }
        ["chain", data, roles, readings, out] => chain::run(
            &catalog::load(data),
            &catalog::roles(roles),
            readings,
            Path::new(out),
        ),
        ["measure", data, roles, readings, what] => {
            measure::run(&catalog::load(data), &catalog::roles(roles), readings, what)
        }
        _ => panic!(
            "inventory DATA | families DATA ROLES | chain DATA ROLES READINGS OUT | measure DATA ROLES READINGS WHAT"
        ),
    }
}
