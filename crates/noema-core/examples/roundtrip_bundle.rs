//! Stdin/stdout specimen bridge used to verify browser/native transfer.
use noema_core::SpecimenBundle;
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .expect("read specimen JSON");
    let bundle = SpecimenBundle::from_json_str(&input).expect("parse specimen JSON");
    println!(
        "{}",
        bundle.to_json_pretty().expect("serialize specimen JSON")
    );
}
