+++
title = "I thought the max was 128"
date = 2026-10-07
description = "A Solana vault with 20 assets could be created but not withdrawn from. Three transaction limits, where 128 came from, and why a lookup table did not help."
[taxonomies]
tags = ["solana", "rust", "anchor", "defi"]
+++

I am building a vault on Solana that holds several assets at once. A curator sets target weights, depositors get shares, and a withdrawal pays out in kind: a slice of every asset the vault holds.

The vault account stores its allocations in a fixed array of 20, because a zero copy account needs its data length fixed when it is created. The first version of the create instruction checked new vaults against that array length, so a curator could create a vault with 20 allocations. At that point I had not checked whether such a vault could be withdrawn from. It could not. So I measured the limits on a Solana transaction, found the one that binds, and capped the vault at 10. A test built a vault at 10 and withdrew from all of it in one transaction. It passed.

Then I checked the number I had built everything on against the Solana docs. The account limit I used was 128. On mainnet it is 64. A vault at the cap of 10 would take deposits and could never pay them back.

This post is about how accounts and transactions work on Solana, why the account limit and not bytes or compute decides how big this vault can be, how I got that limit wrong, and what the new v1 transaction format changes.

## How Solana accounts work

Everything on Solana is an account, and each one has an address, a balance in lamports, an owner program, and a byte array of data. Programs hold no state of their own, so my vault program keeps its state in accounts it owns, and only the owner can change their data.

**Size is fixed when you create the account.** You pay a rent deposit for the bytes. An account can grow later with `realloc`, [by at most 10 KiB per instruction](https://docs.rs/solana-account-info/latest/solana_account_info/constant.MAX_PERMITTED_DATA_INCREASE.html), and the payer tops up the deposit. In practice you decide the layout before the first user deposits, because every later change is a migration of live accounts that hold money.

**Program derived addresses have no private key.** When you derive a PDA from seeds and the program id, only that program can sign for it. This is how a program owns token accounts and holds funds.

**A transaction declares every account it touches, up front.** In it you list each account with a flag for writable and for signer, and the runtime locks them before execution. Transactions that write to different accounts can run in parallel, and the ones that write to the same account run one after the other. This is how Solana runs in parallel without programs knowing anything about threads.

That last rule is where the limits come from.

## Three limits on one transaction

**Bytes.** A legacy or v0 transaction is [at most 1,232 bytes](https://solana.com/docs/core/transactions), the IPv6 minimum MTU of 1,280 minus 48 bytes of headers, and every account address you list takes 32 of them.

**Compute.** [Each instruction gets 200,000 compute units by default](https://solana.com/docs/core/fees), and you can request up to 1,400,000 for a transaction.

**Accounts.** A transaction can reference at most 64 unique account addresses. That count includes every program you call, and an account used by several instructions counts once.

An Address Lookup Table helps with bytes. [A table stores up to 256 addresses](https://solana.com/docs/advanced/lookup-tables) on chain, and your v0 transaction refers to each one by a one byte index instead of 32 bytes. It does not help with the account limit. In the words of the docs, the runtime loads at most 64 accounts per transaction regardless of how many addresses the tables it references hold.

## Why a withdrawal needs so many accounts

Two rules make a withdrawal large.

**It pays out of every allocation.** For each one the instruction needs the vault's position in that reserve, the reserve, its price oracle, the reserve's token authority, the treasury token account, the mint, and the depositor's destination token account, so I count 7 accounts per allocation.

**It needs a valuation from the same slot.** The share price is the vault's total value divided by its shares. Earlier, I let some instructions accept a cached value up to 30 seconds old, and two checked nothing at all. Since refreshing is permissionless, a 30 second window let a caller choose which 30 seconds of prices to act on. Now a refresh instruction writes a slot number only after it values every leg, and every instruction that uses the value requires that slot to be the current one. So I put the refresh in the same transaction as the withdrawal, with its own accounts.

Together I count 11 fixed accounts plus 7 per allocation. Those are slots in the instructions, not unique addresses, since legs can share accounts, for example two reserves of the same mint share that mint. But a cap has to hold for the worst case, a vault where no two legs share anything, so I budget every slot as its own address.

## Measuring bytes and compute

I measured the refresh plus withdrawal pair in a local test environment.

**Bytes ran out at 2 allocations** in a legacy transaction. When I added a lookup table, 20 allocations compiled to 972 bytes, and 10 compiled to 581.

**Compute measured 105k units at one allocation and 144k at two.** That is about 39k per leg on a floor of 66k. Past about three allocations the pair goes over the 200k default and you have to request more. Twenty allocations would land near 850k, under the 1.4M ceiling.

So bytes looked tight and a lookup table removed them, and compute had room to spare. The account limit was the one that decided the size of my vault.

## Where 128 came from

I designed the cap against 128 accounts. That number was everywhere I looked. The Solana SDK has a constant for it:

```rust
pub const MAX_TX_ACCOUNT_LOCKS: usize = 128;
```

Source: [`solana-transaction` v2.2.3, `sanitized.rs`](https://github.com/anza-xyz/solana-sdk/blob/transaction%40v2.2.3/transaction/src/sanitized.rs#L21)

At 128, the ceiling is 16 allocations. I put the cap at 10, to leave room in case a later change added an account per leg, and wrote a compile time check against the constant:

```rust
const _: () = assert!(
    FIXED_ACCOUNTS + ACCOUNTS_PER_LEG * MAX_ACTIVE_LEGS <= MAX_TX_ACCOUNT_LOCKS,
    "a vault at the cap must stay withdrawable in one transaction"
);
```

The end to end test at 10 allocations withdrew from every leg in one transaction, and it passed. That test does not settle the limit. Its legs share accounts, all ten use the same oracle, so its unique count is below the worst case, and I did not measure it.

The name gave me a second reason to think there was room. `MAX_TX_ACCOUNT_LOCKS` sounds like a count of locks, and I read locks as the writable accounts: the vault, its positions, the token accounts. The oracles, mints and programs are read-only, so I assumed they did not count. They do. The runtime takes a read lock on every read-only account, which lets other transactions read it in parallel, and the limit is checked against the length of the whole account list, writable or not:

```rust
pub fn validate_account_locks(
    account_keys: AccountKeys,
    tx_account_lock_limit: usize,
) -> TransactionResult<()> {
    if account_keys.len() > tx_account_lock_limit {
        Err(TransactionError::TooManyAccountLocks)
    } else if has_duplicates(account_keys) {
        Err(TransactionError::AccountLoadedTwice)
    } else {
        Ok(())
    }
}
```

Source: [Agave, `accounts-db/src/account_locks.rs`](https://github.com/anza-xyz/agave/blob/8063bd2f7ea538f9d532ca958c882f8caa7fa28d/accounts-db/src/account_locks.rs#L143-L154)

`account_keys.len()` adds up the static keys and every address loaded from a lookup table, writable and read-only. Marking an account read-only lets more transactions run beside yours, but it does not make room under the limit.

The validator does not use the constant directly. In Agave the limit depends on a feature gate:

```rust
pub fn get_transaction_account_lock_limit(&self) -> usize {
    if let Some(transaction_account_lock_limit) = self.transaction_account_lock_limit {
        transaction_account_lock_limit
    } else if self.feature_set.snapshot().increase_tx_account_lock_limit {
        MAX_TX_ACCOUNT_LOCKS
    } else {
        64
    }
}
```

Source: [Agave, `runtime/src/bank.rs`](https://github.com/anza-xyz/agave/blob/8063bd2f7ea538f9d532ca958c882f8caa7fa28d/runtime/src/bank.rs#L3849-L3857)

The gate is [`increase_tx_account_lock_limit`](https://github.com/solana-labs/solana/issues/27241), "increase tx account lock limit to 128". Its tracking issue lists activations on devnet and testnet, but neither cluster has the feature account today. On mainnet it was never activated:

```
$ solana feature status 9LZdXeKGeBV6hRLdxS1rHbHoEUsKqesCC2ZAPTPKJAbK -um
9LZdXeKGeBV6hRLdxS1rHbHoEUsKqesCC2ZAPTPKJAbK | inactive | NA | increase tx account lock limit to 128 #27241
```

[The Solana docs say it directly](https://solana.com/docs/core/transactions): max accounts per transaction is 64, and 128 only when that gate is activated, which it currently is not.

At 64, the worst case ceiling is 11 + 7n ≤ 64, so 7 allocations. My cap of 10 needs up to 81. The compile time check passed because I wrote it against the wrong constant. It is only as good as the number on the right side, and that number was wrong for every cluster I would deploy to.

## The lookup table did not change it

You can easily read a lookup table as a way around the account limit, but it only changes how you write the accounts down. My v0 transaction with a lookup table fit ten legs in 581 bytes, and the runtime still refuses to load more than 64 unique accounts.

## What v1 transactions change

On September 15, 2026, at the start of mainnet epoch 1035, the v1 transaction format went live ([SIMD-0385](https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0385-transaction-v1.md)). The feature account for `enable_tx_v1` shows activation at slot 447,120,000. [Solana's own comparison](https://solana.com/upgrades/larger-transaction-sizes):

| | legacy | v0 | v1 |
|---|---|---|---|
| size | 1,232 bytes | 1,232 bytes | 4,096 bytes |
| accounts | about 32, bound by size | 64, through lookup tables | 64, inline |
| lookup tables | not supported | supported | not supported |

For this vault, v1 removes the byte problem. Sixty four addresses at 32 bytes each are 2,048 bytes, which fits in 4,096 with room for instructions and signatures. A withdrawal no longer needs a lookup table, and neither does the client code that builds, extends and fetches one before every transaction.

It does not move the account limit. The accounts row of the table says 64 for v1, the same as v0, so my ceiling is still 7 allocations.

The change that would move it is [SIMD-0596](https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0596-increase-txv1-account-lock-limit-to-96.md), which raises the account limit for v1 transactions to 96 and keeps legacy and v0 at 64. At 96 my ceiling is 12 allocations, and a cap of 10 fits with room for one more account per leg. Its status today is Draft, and it has no feature gate yet. Until it ships, I keep the cap at 7.

## Zero copy layouts, because the layout is forever

`MAX_LEGS = 20` is an array length. It sets the vault account's data length, and changing it means migrating every vault, so I keep it at 20. How many allocations a vault may use is a separate constant, `MAX_ACTIVE_LEGS`. The bug at the start of this post was that I used the first as if it were the second.

Anchor gives you two ways to read an account. `Account<T>` deserializes the bytes with Borsh into a Rust struct, a copy, on every instruction. For large accounts that costs compute and memory, and a program has [a 4,096 byte stack frame and a 32 KiB heap](https://solana.com/docs/core/programs) by default. The vault account in my program is 3,488 bytes and holds two arrays of 20 allocations, the current weights and the pending ones.

With `#[account(zero_copy)]` and `AccountLoader<T>` you [skip the copy](https://www.anchor-lang.com/docs/features/zero-copy). You lay the struct out as `#[repr(C)]`, it must be `Pod`, and loading it is a cast of the account's bytes to a reference, so nothing is deserialized. The price is that the in-memory layout is the on-chain layout, byte for byte:

```rust
#[zero_copy]
pub struct Allocation {
    pub reserve: Pubkey,         // 32
    pub value: u64,              // 8
    pub weight_bps: u16,         // 2
    pub _pad: [u8; 22],          // explicit, 64 bytes in total
}
```

`Pod` forbids implicit padding, so every gap is a named `_pad` field. Fields go from largest alignment to smallest so the gaps stay small. I always end each struct with a reserved tail, `_reserved: [u64; N]`, so I can carve new fields out of it later and never have to resize the account.

Each struct then gets two size assertions, and both are needed:

```rust
// a sum of the fields, which proves there is no implicit padding
const_assert_eq!(size_of::<Schedule>(), 8 * 8 + 3 * 32 + /* ... */ 32 * 8);

// a literal, which proves the account size did not change
const_assert_eq!(size_of::<Schedule>(), 424);
```

The literal in the second assertion looks redundant, and it caught a real bug. A change took 32 bytes of the reserved tail to add 24 bytes of new fields. The field sum was updated on both sides and still matched, and the account had silently become 8 bytes smaller. On a live account that would misread every field after the change, and only the literal noticed.

The reserved tail is made of `u64`, so it can only give up whole 8 byte slots. A 15 byte field costs you 16 bytes of reserve, and the arithmetic has to say so.

One more trick saves bytes entirely. Some reserves have an optional strategy with its own settings, and instead of adding optional fields to every reserve I put the strategy in a separate PDA derived from the reserve's address. You can tell the strategy is enabled by whether that account exists, which costs zero bytes on the reserve.

## What it costs

**Seven allocations.** A curator who wants a 10 asset vault cannot have one until a paginated withdrawal works or the account limit goes up.

**A test that never builds the worst case.** At 10 allocations my test shares one oracle across every leg, so its transaction has fewer unique accounts than a vault whose legs share nothing. A limit test has to build the largest transaction a user can create, on a runtime with the target cluster's feature set.

**Lookup tables for v0.** Until clients move to v1, every operation that reads the vault's value needs a lookup table, and the table has to hold more than the vault's own addresses. A table built only from them left a deposit 84 bytes over the limit, because protocol accounts, mints and the depositor's token accounts are in the same instructions.

**Callers must raise the compute limit.** The default 200k is not enough past three allocations, so a transaction you build by hand will fail.

**Unused layout.** Thirteen allocation slots, twice, sit in every vault account and do nothing until the limit or the withdrawal design changes.

## What I check now

Constants in an SDK describe what the code supports. Feature gates decide what a cluster enforces. Before a limit becomes a number users depend on, I check three things: the docs for the current value, `solana feature status -um` for any gate that changes it, and the SIMD for anything that will. Then I run the worst case transaction against a runtime with mainnet's feature set.

## What I am studying next: paginated withdrawals

Seven assets is too few for a vault whose whole point is holding several of them. Waiting for SIMD-0596 to raise v1 transactions to 96 accounts would get to 12, and it is still a draft. So I am studying a withdrawal that is no longer one transaction.

I passed on this when I thought the limit was 128 and a cap of 10 was safe. It adds permanent state, and you can raise a cap later while you can never remove that state. Other multi-asset vault designs land in the same range for the same reason: one standard caps at 8 assets, and one basket protocol ran 15 per basket in one transaction before moving to multi-step auctions to go higher. At 7 the trade looks different.

The idea is to burn the shares and freeze what the depositor is owed in each asset in the first transaction, at that moment's valuation, so nobody can burn, wait for one asset to move, and claim the rest at a better price. The vault sets those amounts aside as reserved, and later transactions pay them out a few legs at a time, each small enough to fit under 64 accounts.

It is not solved yet, because the first transaction still has to value every leg in the same slot. The refresh takes three accounts per leg (the vault's position, the reserve and its oracle) plus a handful of fixed ones, so by my arithmetic it can value about 19 legs in one transaction on its own when no two legs share an account. The burn adds its own accounts on top. Paginating the payout moves the ceiling from 7 into the teens. Reaching 20 would mean splitting the valuation too, and that collides with the rule that the valuation must come from the current slot.

The cost is known: every reserve total splits into reserved and available, and valuation, share supply checks, rebalance, swap based rebalance and moving liquidity between reserves all have to respect that split.

The layout is ready for whatever comes out of it. The vault account keeps 20 allocation slots, so raising the active cap is one constant and no migration.

---

**Corrections, 2026-10-12.**

- I wrote that the 128 account lock limit was active on devnet and testnet. Its tracking issue lists those activations, but neither cluster has the feature account today, so 64 is the limit there too.
