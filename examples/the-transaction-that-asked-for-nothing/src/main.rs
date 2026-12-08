use std::borrow::Cow;

use litesvm::LiteSVM;
use solana_account::Account;
use solana_address::Address;
use solana_address_lookup_table_interface::state::{AddressLookupTable, LookupTableMeta};
use solana_compute_budget_interface::ComputeBudgetInstruction;
use solana_instruction::Instruction;
use solana_keypair::Keypair;
use solana_message::{
    v0, v1, v1::TransactionConfig, AddressLookupTableAccount, Message, VersionedMessage,
};
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

// PACKET_DATA_SIZE for legacy and v0, v1::MAX_TRANSACTION_SIZE for v1
const LEGACY_V0_MAX_BYTES: usize = 1232;
const V1_MAX_BYTES: usize = v1::MAX_TRANSACTION_SIZE;
const CU_PRICE_MICRO_LAMPORTS: u64 = 1_000_000;
const DATA_SIZE_LIMIT: u32 = 64 * 1024;

fn cu_limit(n: usize) -> u32 {
    1_000 + 200 * n as u32
}

fn transfers(payer: &Address, to: &[Address]) -> Vec<Instruction> {
    to.iter()
        .map(|r| solana_system_interface::instruction::transfer(payer, r, 1_000_000_000))
        .collect()
}

fn with_budget(n: usize, ixs: &[Instruction]) -> Vec<Instruction> {
    let mut all = vec![
        ComputeBudgetInstruction::set_compute_unit_limit(cu_limit(n)),
        ComputeBudgetInstruction::set_compute_unit_price(CU_PRICE_MICRO_LAMPORTS),
    ];
    all.extend_from_slice(ixs);
    all
}

fn sign(msg: VersionedMessage, payer: &Keypair) -> VersionedTransaction {
    VersionedTransaction::try_new(msg, &[payer]).unwrap()
}

fn wire(tx: &VersionedTransaction) -> Vec<u8> {
    wincode::serialize(tx).unwrap()
}

fn run(svm: &mut LiteSVM, tx: VersionedTransaction) -> (bool, String) {
    match svm.send_transaction(tx) {
        Ok(m) => (true, format!("ok cu={} fee={}", m.compute_units_consumed, m.fee)),
        Err(e) => (false, format!("{:?} fee={}", e.err, e.meta.fee)),
    }
}

// writes an active table straight into the SVM, mainnet needs create + extend first
fn lookup_table(svm: &mut LiteSVM, addresses: &[Address]) -> AddressLookupTableAccount {
    let key = Address::new_unique();
    let data = AddressLookupTable {
        meta: LookupTableMeta::default(),
        addresses: Cow::Borrowed(addresses),
    }
    .serialize_for_tests()
    .unwrap();
    let lamports = svm.minimum_balance_for_rent_exemption(data.len());
    let owner = solana_address_lookup_table_interface::program::id();
    let account = Account { lamports, data, owner, executable: false, rent_epoch: 0 };
    svm.set_account(key, account).unwrap();
    AddressLookupTableAccount { key, addresses: addresses.to_vec() }
}

fn compare(svm: &mut LiteSVM, payer: &Keypair) {
    println!("transfers | bytes legacy / v0+ALT / v1 | legacy | v0+ALT | v1");
    let mut best = [0usize; 3];
    for n in 1..=63usize {
        let to: Vec<Address> = (0..n).map(|_| Address::new_unique()).collect();
        let ixs = transfers(&payer.pubkey(), &to);
        let alt = lookup_table(svm, &to);
        svm.expire_blockhash();
        let bh = svm.latest_blockhash();
        let payer_key = payer.pubkey();

        let legacy =
            Message::new_with_blockhash(&with_budget(n, &ixs), Some(&payer_key), &bh);
        let v0 = v0::Message::try_compile(&payer_key, &with_budget(n, &ixs), &[alt], bh).unwrap();
        // the priority fee in lamports that the legacy price implies
        let config = TransactionConfig::empty()
            .with_compute_unit_limit(cu_limit(n))
            .with_priority_fee(CU_PRICE_MICRO_LAMPORTS * cu_limit(n) as u64 / 1_000_000)
            .with_loaded_accounts_data_size_limit(DATA_SIZE_LIMIT);
        let v1 = v1::Message::try_compile_with_config(&payer_key, &ixs, bh, config).unwrap();

        let txs = [
            (sign(VersionedMessage::Legacy(legacy), payer), LEGACY_V0_MAX_BYTES),
            (sign(VersionedMessage::V0(v0), payer), LEGACY_V0_MAX_BYTES),
            (sign(VersionedMessage::V1(v1), payer), V1_MAX_BYTES),
        ];
        let sizes: Vec<usize> = txs.iter().map(|(tx, _)| wire(tx).len()).collect();
        let mut cells = Vec::new();
        for (i, (tx, max)) in txs.into_iter().enumerate() {
            let size = wire(&tx).len();
            // LiteSVM does not check the size, a validator does
            let (ok, out) = run(svm, tx);
            if ok && size <= max {
                best[i] = n;
            }
            let mark = if size > max { " (too big)" } else { "" };
            cells.push(format!("{out}{mark}"));
        }
        if [1, 10, 20, 21, 40, 54, 55, 61, 62, 63].contains(&n) {
            println!(
                "{n:>9} | {:>4} / {:>4} / {:>4} | {}",
                sizes[0], sizes[1], sizes[2], cells.join(" | ")
            );
        }
    }
    println!(
        "most transfers that fit and run: legacy {}, v0+ALT {}, v1 {}",
        best[0], best[1], best[2]
    );
}

fn v1_config(svm: &mut LiteSVM, payer: &Keypair) {
    println!("\none transfer as v1");
    let budget = [
        ComputeBudgetInstruction::set_compute_unit_limit(200_000),
        ComputeBudgetInstruction::set_compute_unit_price(CU_PRICE_MICRO_LAMPORTS),
    ];
    let cu = TransactionConfig::empty().with_compute_unit_limit(1_000);
    let data = TransactionConfig::empty().with_loaded_accounts_data_size_limit(DATA_SIZE_LIMIT);
    let both = cu.with_loaded_accounts_data_size_limit(DATA_SIZE_LIMIT);
    let cases = [
        ("empty config", TransactionConfig::empty(), false),
        ("empty config, ComputeBudget ixs", TransactionConfig::empty(), true),
        ("cu limit only", cu, false),
        ("data size only", data, false),
        ("cu limit and data size", both, false),
        ("cu limit and data size, ComputeBudget ixs", both, true),
    ];
    for (name, config, add_budget) in cases {
        let mut ixs = if add_budget { budget.to_vec() } else { vec![] };
        ixs.extend(transfers(&payer.pubkey(), &[Address::new_unique()]));
        svm.expire_blockhash();
        let bh = svm.latest_blockhash();
        let msg = v1::Message::try_compile_with_config(&payer.pubkey(), &ixs, bh, config).unwrap();
        let (_, out) = run(svm, sign(VersionedMessage::V1(msg), payer));
        println!("{name:<42} {out}");
    }
}

fn layout(svm: &LiteSVM, payer: &Keypair) {
    println!("\nwire layout, one transfer");
    let bh = svm.latest_blockhash();
    let payer_key = payer.pubkey();
    let ixs = transfers(&payer_key, &[Address::new_unique()]);
    let config = TransactionConfig::empty()
        .with_compute_unit_limit(1_000)
        .with_loaded_accounts_data_size_limit(DATA_SIZE_LIMIT);
    let msgs = [
        ("legacy", VersionedMessage::Legacy(Message::new_with_blockhash(&ixs, Some(&payer_key), &bh))),
        ("v0", VersionedMessage::V0(v0::Message::try_compile(&payer_key, &ixs, &[], bh).unwrap())),
        ("v1", VersionedMessage::V1(v1::Message::try_compile_with_config(&payer_key, &ixs, bh, config).unwrap())),
    ];
    for (name, msg) in msgs {
        let tx = sign(msg, payer);
        let bytes = wire(&tx);
        let sig = tx.signatures[0];
        let at = bytes.windows(64).position(|w| w == sig.as_ref()).unwrap();
        let serde_bytes = bincode::serialize(&tx).unwrap();
        println!(
            "{name:<6} first byte {:#04x}, signature at byte {at} of {}, bincode gives {} bytes, same as wire: {}",
            bytes[0],
            bytes.len(),
            serde_bytes.len(),
            serde_bytes == bytes
        );
    }
}

fn main() {
    let mut svm = LiteSVM::new().with_mainnet_features();
    // a table only resolves addresses extended before the current slot
    svm.warp_to_slot(100);
    let payer = Keypair::new();
    svm.airdrop(&payer.pubkey(), 10_000_000_000_000).unwrap();

    compare(&mut svm, &payer);
    v1_config(&mut svm, &payer);
    layout(&svm, &payer);
}
