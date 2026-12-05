use noema_core::{founding_seed, Genome};

fn main() {
    let mut seeds: Vec<u64> = vec![
        0x0000_0000_0000_0000,
        0x0000_0000_0000_0001,
        0x7E9C_4A1F_82B6_D305,
        0xFFFF_FFFF_FFFF_FFFF,
        0x8000_0000_0000_0000,
        0xDEAD_BEEF_CAFE_BABE,
        0x1234_5678_9ABC_DEF0,
        0xA1B2_C3D4_E5F6_0718,
        0x5555_AAAA_3333_CCCC,
        0x0F1E_2D3C_4B5A_6978,
    ];
    for id in [1_u16, 2, 4, 5, 6, 7, 15, 128, 847, 1111] {
        seeds.push(founding_seed(id));
    }

    let genomes: Vec<Genome> = seeds.into_iter().map(Genome::from_seed).collect();
    println!("{}", serde_json::to_string_pretty(&genomes).unwrap());
}
