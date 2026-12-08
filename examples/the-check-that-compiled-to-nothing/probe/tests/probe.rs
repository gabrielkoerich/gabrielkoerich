use mollusk_svm::Mollusk;
use solana_instruction::Instruction;

fn call(m: &Mollusk, data: Vec<u8>) -> String {
    let r = m.process_instruction(&Instruction { program_id: [2u8; 32].into(), accounts: vec![], data }, &[]);
    format!("{:?} cu={}", r.program_result, r.compute_units_consumed)
}

#[test]
fn probe() {
    let elf = std::env::var("ELF").unwrap();
    let m = Mollusk::new(&[2u8; 32].into(), &elf);
    let (a, b) = (0x1234_5678_9abc_def0_1122_3344_5566_7788u128, 0x0fed_cba9_8765_4321_8877_6655_4433_2211u128);
    let mut mul = vec![2u8];
    mul.extend(a.to_le_bytes()); mul.extend(b.to_le_bytes()); mul.extend(a.wrapping_mul(b).to_le_bytes());
    let mut div = vec![3u8];
    div.extend(1.0f64.to_le_bytes()); div.extend(3.0f64.to_le_bytes()); div.extend((1.0f64 / 3.0).to_le_bytes());
    let mut qdiv = vec![4u8];
    qdiv.extend(a.to_le_bytes()); qdiv.extend(7u128.to_le_bytes()); qdiv.extend((a / 7).to_le_bytes());
    for (name, data) in [
        ("table[1] in bounds ", vec![0, 1]),
        ("table[3] in bounds ", vec![0, 3]),
        ("table[4] out of bounds", vec![0, 4]),
        ("table[200] out of bounds", vec![0, 200]),
        ("100+100 u8", vec![1, 100, 100]),
        ("200+100 u8 overflow", vec![1, 200, 100]),
        ("u128 mul", mul),
        ("f64 1/3", div),
        ("u128 div", qdiv),
    ] {
        println!("{name:26} {}", call(&m, data));
    }
}
