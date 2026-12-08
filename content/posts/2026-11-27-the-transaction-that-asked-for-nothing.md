+++
title = "The transaction that asked for nothing"
description = "I built the same Solana transfers as legacy, v0 and v1 transactions and ran them locally. The first v1 failed because it asked for no compute or data limits."
date = 2026-11-27
[taxonomies]
tags = ["solana", "rust", "transactions"]
+++

In [I thought the max was 128](@/posts/2026-10-07-i-thought-the-max-was-128.md) I wrote a few lines about the v1 transaction format. It is 4,096 bytes where the old limit is 1,232, it has no address lookup tables, and the account limit stays at 64. All of that came from reading, I had never built one.

This time I built one. Three, actually: the same instructions as a legacy transaction, as v0 and as v1, each one serialized and run in a local SVM with the mainnet feature set. My first v1 did not get as far as its first instruction.

## What v1 is

[SIMD-0385](https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0385-transaction-v1.md) defines the format. Its summary says it is "designed to get rid of the need for compute budget instructions, address lookup tables, and more". The layout, from the SIMD:

```
VersionByte (u8)
LegacyHeader (u8, u8, u8)
TransactionConfigMask (u32)
LifetimeSpecifier [u8; 32]
NumInstructions (u8)
NumAddresses (u8)
Addresses [[u8; 32]]
ConfigValues [[u8; 4]]
InstructionHeaders [(u8, u8, u16)]
InstructionPayloads [InstructionPayload]
Signatures [[u8; 64]]
```

The first byte is 129. In v0 it is the message that starts with a version byte, 128, which is the high bit plus version 0, and a compact count and the signatures come before it. The layout above puts the version in the first byte of the whole transaction and the signatures at the end: the message comes first, then exactly `num_required_signatures` signatures, with no count in front of them.

Lookup tables are gone. The Addresses field in the layout above is a list of full keys, so every address sits inline in the transaction and takes its full 32 bytes.

And the compute budget is now part of the header. `TransactionConfigMask` tells you which values follow it: a priority fee (two bits, a `u64`), a compute unit limit, a loaded accounts data size limit and a heap size. The SIMD is explicit about the old way: "For TxV1 transactions, any ComputeBudgetProgram instructions are ignored for configuration, even if they are invalid."

The limits table in the SIMD:

| value | v1 | prior max |
|---|---|---|
| transaction size | 4,096 | 1,232 |
| signatures | 12 | 12 |
| accounts | 64 | 64 |
| instructions | 64 | 64 |

The size limit comes from a companion proposal, [SIMD-0296](https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0296-larger-transactions.md). Agave applies it by version when it verifies a transaction:

```rust
let max_transaction_size = match tx.version() {
    TransactionVersion::V1 => solana_message::v1::MAX_TRANSACTION_SIZE,
    _ => PACKET_DATA_SIZE,
};
```

Source: [Agave, `runtime/src/bank.rs`](https://github.com/anza-xyz/agave/blob/641770c9ced722194f0cb8f9e723eaa76559c1a5/runtime/src/bank.rs#L5749-L5752)

## Is it live

The gate in Agave's feature set is `enable_tx_v1`, described as "SIMD-0385: Transaction V1". I read its account on mainnet:

```
$ solana account txv1aq4pp281K9um3tnPgkfX8UqtFT6wcVW3hNezGLL -um
Owner: Feature111111111111111111111111111111111111
Length: 9 (0x9) bytes
0000:   01 80 82 a6  1a 00 00 00  00
```

A feature account holds an `Option<u64>`, so the `01` means `Some` and the eight bytes after it are a slot number in little endian: 447,120,000, which is the first slot of epoch 1035. I asked for its time with `solana block-time 447120000 -um` and got 2026-09-15T01:04:23Z. So yes, it is live, and has been since September.

You would not know that from the SIMD files. SIMD-0385 only moved to `status: Activated` on 28 October, six weeks later. SIMD-0296 still says `status: Review`, and the `feature:` field in both is still the placeholder text, which is why I read the feature account and not the proposals repo.

What about 96 accounts? [SIMD-0596](https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0596-increase-txv1-account-lock-limit-to-96.md) would raise the v1 limit to 96, and it is still `status: Draft`. When I looked at Agave's master branch on October 7 there was no gate for it, and the old 128 gate, `increase_tx_account_lock_limit`, was still there, although SIMD-0596 says it must be removed before its own feature is introduced. That happened on November 2, when Agave merged [the SIMD-0596 work](https://github.com/anza-xyz/agave/pull/16545): the 128 gate is gone and there is a new one, `increase_tx_v1_account_lock_limit`, at `8ZVMrzG6pPBREHMbHNyrErKJsXA7b1vg9e1iycSooCeY`. v4.5.0-beta.0 is the first release that has it. On December 8 that account did not exist on mainnet. Solana's [page for the change](https://solana.com/upgrades/v1-account-limit) expects activation "not before December 14, 2026".

## The experiment

The test transaction is a payer sending SOL to `n` new accounts, with one System Program transfer per account, so I can grow it one account at a time. The legacy and v0 versions also carry `SetComputeUnitLimit` and `SetComputeUnitPrice`, the two instructions a production client sends today, and the v0 one reads its recipients from a lookup table. The v1 version has neither instruction. I put its limit and its priority fee, converted to lamports, into the config, together with a loaded accounts data size limit of 64 KiB.

```rust
let config = TransactionConfig::empty()
    .with_compute_unit_limit(cu_limit(n))
    .with_priority_fee(CU_PRICE_MICRO_LAMPORTS * cu_limit(n) as u64 / 1_000_000)
    .with_loaded_accounts_data_size_limit(DATA_SIZE_LIMIT);
let v1 = v1::Message::try_compile_with_config(&payer_key, &ixs, bh, config).unwrap();
```

Source: [`src/main.rs`](https://github.com/gabrielkoerich/gabrielkoerich/blob/main/examples/the-transaction-that-asked-for-nothing/src/main.rs)

It runs on [LiteSVM](https://github.com/LiteSVM/litesvm) 0.17.0, which builds on Agave 4.3 crates and ships a mainnet feature list with `enable_tx_v1` at slot 447,120,000. I took shortcuts. LiteSVM does not check transaction size, so my code compares each serialized size with 1,232 or 4,096 and prints "too big". And I wrote the lookup table straight into the SVM's accounts, without the create and extend instructions a real client needs. I also looked at Mollusk 0.16, but it takes a list of instructions and never a signed transaction, so there is no format to compare.

I ran it three times on an Apple M4 Max with rustc 1.99.0. Compute units and fees are deterministic, and the three outputs were identical.

## Bytes, compute and fees

```
transfers | bytes legacy / v0+ALT / v1 | legacy | v0+ALT | v1
        1 |  267 /  272 /  236 | ok cu=450 fee=6200 | ok cu=450 fee=6200 | ok cu=150 fee=6200
       20 | 1198 /  614 / 1186 | ok cu=3300 fee=10000 | ok cu=3300 fee=10000 | ok cu=3000 fee=10000
       21 | 1247 /  632 / 1236 | ok cu=3450 fee=10200 (too big) | ok cu=3450 fee=10200 | ok cu=3150 fee=10200
       54 | 2864 / 1226 / 2886 | ok cu=8400 fee=16800 (too big) | ok cu=8400 fee=16800 | ok cu=8100 fee=16800
       55 | 2913 / 1244 / 2936 | ok cu=8550 fee=17000 (too big) | ok cu=8550 fee=17000 (too big) | ok cu=8250 fee=17000
       61 | 3207 / 1352 / 3236 | ok cu=9450 fee=18200 (too big) | ok cu=9450 fee=18200 (too big) | ok cu=9150 fee=18200
       62 | 3256 / 1370 / 3286 | TooManyAccountLocks fee=0 (too big) | TooManyAccountLocks fee=0 (too big) | ok cu=9300 fee=18400
       63 | 3305 / 1388 / 3336 | TooManyAccountLocks fee=0 (too big) | TooManyAccountLocks fee=0 (too big) | SanitizeFailure fee=0
most transfers that fit and run: legacy 20, v0+ALT 54, v1 62
```

Each extra transfer costs 49 bytes in legacy, 18 in v0 and 50 in v1. Yes, v1 is the most expensive per transfer. In legacy the 49 bytes are 32 for the address and 17 for the instruction. v0 swaps the address for a one byte index into the table, which is how it gets to 18. v1 has no table, so the 32 bytes are back, and it adds one more byte per instruction because its instruction header is a fixed `(u8, u8, u16)` where legacy uses compact lengths. So v0 with a table is still the densest format, and v1 only fits more transfers because it is allowed 4,096 bytes.

The account limit shows up in the last rows. A legacy or v0 transaction with 61 transfers has the payer, 61 recipients, the System Program and the Compute Budget program, which is 64 accounts. v1 does not need the Compute Budget program as an account, so it gets to 62 transfers. One account past the limit, legacy and v0 fail with `TooManyAccountLocks` and v1 fails with `SanitizeFailure`, since the SIMD makes `NumAddresses > 64` a format violation.

On compute, v1 is 300 units cheaper in every row, which is exactly the two compute budget instructions at 150 each.

The fees are the same in all three, once you convert the price. In legacy and v0 you give a price in micro lamports per compute unit and the runtime multiplies it by the limit, while in v1 you give the total in lamports. Take the first row: a limit of 1,200 units at 1,000,000 micro lamports each is 1,200 lamports, and with the 5,000 lamport signature fee that makes the 6,200 in the table.

## The transaction that asked for nothing

Then I sent one transfer as v1 with different configs:

```
empty config                               MaxLoadedAccountsDataSizeExceeded fee=5000
empty config, ComputeBudget ixs            MaxLoadedAccountsDataSizeExceeded fee=5000
cu limit only                              MaxLoadedAccountsDataSizeExceeded fee=5000
data size only                             InstructionError(0, ComputationalBudgetExceeded) fee=5000
cu limit and data size                     ok cu=150 fee=5000
cu limit and data size, ComputeBudget ixs  ok cu=450 fee=5000
```

An empty config fails, and LiteSVM reports a fee of 5,000 lamports for it, the signature fee. A validator charges it too: the [SIMD-0191](https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0191-enable-transaction-loading-failure-fees.md) gate that adds fees for transactions that fail to load is active on mainnet. In legacy and v0 a missing limit falls back to a default: 200,000 compute units per instruction and 64 MiB of loaded account data, while in v1 a missing limit is zero. This is the Agave code that reads the config:

```rust
fn from_v1_config(config: &TransactionConfig) -> Self {
    Self::V1(TransactionConfiguration {
        priority_fee_lamports: config.priority_fee.unwrap_or(0),
        compute_unit_limit: config.compute_unit_limit.unwrap_or(0),
        loaded_accounts_data_size_limit: config.loaded_accounts_data_size_limit.unwrap_or(0),
        updated_heap_bytes: config.heap_size.unwrap_or(HEAP_LENGTH as u32),
    })
}
```

Source: [Agave, `runtime-transaction/src/transaction_meta.rs`](https://github.com/anza-xyz/agave/blob/641770c9ced722194f0cb8f9e723eaa76559c1a5/runtime-transaction/src/transaction_meta.rs#L122-L129)

Accounts load before anything executes, so a zero data size fails first, whatever the compute limit, which is the third row. With a data size but no compute limit, the fourth row, the transaction loads and then fails on its first instruction.

The compute budget instructions do nothing for configuration. In the second row they asked for 200,000 units at 1,000,000 micro lamports each, which in a legacy transaction is a 200,000 lamport priority fee. The v1 transaction paid 5,000. In the last row they still ran, and cost 300 compute units for nothing.

## Signatures at the end

I also dumped the bytes of one signed transfer in each format:

```
legacy first byte 0x01, signature at byte 1 of 215, bincode gives 215 bytes, same as wire: true
v0     first byte 0x01, signature at byte 1 of 217, bincode gives 217 bytes, same as wire: true
v1     first byte 0x81, signature at byte 164 of 228, bincode gives 242 bytes, same as wire: false
```

Anything that reads the signature from a fixed offset breaks here. In legacy and v0 you can count on byte 0 being the signature count and bytes 1 to 64 being the first signature. But in my v1 transfer byte 0 is the version, 0x81, and the signature does not start until byte 164, after the whole message.

Look at the last column too. bincode gives 242 bytes for a v1 transaction that is 228 bytes on the wire, and those 242 bytes are not a valid transaction. The reason is that `VersionedTransaction` derives serde's `Serialize` with the signatures first, which happens to match the wire for legacy and v0, the two lines above that say true. The real wire format is in the `wincode` implementation, which writes the v1 message first and the signatures last. Agave's RPC client has already moved: `serialize_and_encode` called bincode's `serialize` in 3.1.10 and calls `wincode::serialize` in 4.3.0. If your code calls `bincode::serialize` on a transaction itself, it needs the same change before it sends a v1.

## What mainnet looks like

On October 7 I read ten mainnet blocks, every 40th slot from 454,115,750, with read only `getBlock` calls. The script is in the [example folder](https://github.com/gabrielkoerich/gabrielkoerich/tree/main/examples/the-transaction-that-asked-for-nothing).

```
getBlock with maxSupportedTransactionVersion 0: {'code': -32015, 'message': 'Transaction version (1) is not supported by the requesting client. ...'}
versions (votes apart): {'vote': 6656, '1': 1115, 'legacy': 1038, '0': 1571}
v1 that still list the ComputeBudget program: 61
over 1232 bytes: {'legacy': 0, '1': 564, '0': 0} largest: {'legacy': 1229, '1': 3185, '0': 1229}
```

Of the 3,724 non vote transactions in those blocks, 1,115 were v1, about 30%, three weeks after activation. The last line says 564 of those were over 1,232 bytes, so half of them could not have been sent as legacy at all, and the biggest one was 3,185 bytes. And 61 still had the Compute Budget program in their account list, where it does nothing in v1 except cost compute. That is 61 transactions paying 300 compute units each for a habit.

The first line is the reason readers have to change too. A client that asks for `getBlock` with `maxSupportedTransactionVersion: 0` gets an error for the whole block, even when only one transaction in it is v1.

## What a client has to change

Solana's [upgrade page for larger transactions](https://solana.com/upgrades/larger-transaction-sizes) has the full checklist and a table of the first library versions that handle v1. These are the changes my example hit.

### Build the message with the config

In Rust you call `v1::Message::try_compile_with_config(&payer, &ixs, blockhash, config)` where you called `v0::Message::try_compile(&payer, &ixs, &tables, blockhash)`. The tables argument is gone, so you can drop the lookup tables and the code that creates, extends and waits for them.

### Move the compute budget into the config

Remove `SetComputeUnitLimit` and `SetComputeUnitPrice`: in the config output above they changed nothing and cost 300 compute units. Set `with_compute_unit_limit` and `with_loaded_accounts_data_size_limit` every time, because a missing one is zero and you get one of the first four rows of that output. The upgrade page suggests one simulation with both limits at their maximum, then reading the units consumed and loaded data size from the result.

### Convert the priority fee

`with_priority_fee` takes total lamports. The price you set today is per compute unit in micro lamports, so multiply it by the limit and divide by 1,000,000, as my example does to get the same fees in all three formats.

### Serialize with wincode

Or let the RPC client do it for you. bincode gave 242 bytes for my 228 byte v1 transfer, and they are not a valid transaction.

### Read with `maxSupportedTransactionVersion: 1`

Every `getTransaction` and `getBlock` call you make, or one v1 transaction fails the whole response with the error in the first line of the mainnet output.

### Read limits from the config

If you have code that scans instructions for the Compute Budget program to find a fee or a limit, a fee sponsor that caps what it pays, an indexer, a program that inspects the instructions sysvar, it now sees nothing for v1 and must read the transaction config instead.

## What v1 gives up

**No lookup tables.** Every account costs you 32 bytes again. In the row for 54 transfers, v0 with a table fit them in 1,226 bytes and v1 needed 2,886. That is fine under 4,096, but it means 96 accounts, if SIMD-0596 ships, take 3,072 bytes of addresses before any instruction data.

**Two limits to estimate.** Legacy and v0 had a working default for both. In v1, if you forget either one, you ship transactions that fail and still pay the signature fee, the 5,000 lamports in the first four rows of the config output.

**The account limit did not move.** v1 freed one slot by dropping the Compute Budget program, and that is all. The 64 accounts from [I thought the max was 128](@/posts/2026-10-07-i-thought-the-max-was-128.md) are still 64, and the change to 96 is a draft SIMD whose gate is only in a 4.5 release candidate.

**Two formats for a while.** Wallets have to advertise v1 support before your dapp can ask them to sign one, so if you send v1 you also keep the v0 path as a fallback.

**My numbers come from a local SVM.** LiteSVM runs Agave's SVM crates with mainnet features, and I did not send a transaction to any cluster. Sizes are exact. Compute and fees are what that runtime charged, and on mainnet the scheduler and the fee market add their own behaviour.

The vault client from the previous post now builds v1 transactions.

The code is in [examples/the-transaction-that-asked-for-nothing](https://github.com/gabrielkoerich/gabrielkoerich/tree/main/examples/the-transaction-that-asked-for-nothing), next to the [SIMD-0385](https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0385-transaction-v1.md) text and Solana's [upgrade notes](https://solana.com/upgrades/larger-transaction-sizes). What I cannot run yet is the 96 account version: its gate is in Agave 4.5, and LiteSVM still builds on Agave 4.3 crates, so there is nothing for it to turn on.
