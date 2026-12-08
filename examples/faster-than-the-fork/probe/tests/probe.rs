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
    let a = 0x1234_5678_9abc_def0_1122_3344_5566_7788u128;
    for (name, n, d) in [
        ("both under 2^64", 1_000_000_007u128, 13u128),
        ("divisor under 2^32", a, 7u128),
        ("divisor 10^18", a, 1_000_000_000_000_000_000u128),
        ("divisor 2^64+1", a, (1u128 << 64) + 1),
        ("divisor near dividend", a, a / 3),
        ("u128::MAX / 3", u128::MAX, 3u128),
        ("u128::MAX / 10^18", u128::MAX, 1_000_000_000_000_000_000u128),
        ("quotient about 2^8", a, a >> 8),
        ("quotient about 2^20", a, a >> 20),
        ("quotient about 2^60", a, a >> 60),
    ] {
        let mut data = vec![4u8];
        data.extend(n.to_le_bytes()); data.extend(d.to_le_bytes()); data.extend((n / d).to_le_bytes());
        println!("{name:24} {}", call(&m, data));
    }
}
