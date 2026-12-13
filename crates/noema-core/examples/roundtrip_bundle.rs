//! Stdin/stdout specimen bridge used to verify browser/native transfer.
use noema_core::SpecimenBundle;
use std::io::{self, Read};

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--microfauna") {
        for (i, form) in noema_core::microfauna::Form::PRISM.iter().enumerate() {
            let genome = form.generate(0xFEDD_1A20_DA33_1166_u64 + i as u64);
            let profile = noema_core::OrganismProfile::new_for_genome(&genome, 1000);
            println!(
                "{}",
                serde_json::to_string(&SpecimenBundle::new(genome, profile)).unwrap()
            );
        }
        return;
    }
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
