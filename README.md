# BunaPass

BunaPass is a Solana program that gives Ethiopian coffee a verifiable compliance record, from the farm plot to the exported green bean. (*Buna* is Amharic for coffee.)

> [!IMPORTANT]
> This is an early prototype. The on-chain program and its tests exist, but there is no web app, the program is not deployed, and it has not had an independent security audit. Do not use it for real compliance decisions.

## The problem

The [EU Deforestation Regulation](https://eur-lex.europa.eu/eli/reg/2023/1115/oj) (EUDR) requires coffee placed on the EU market to be traceable to the plots where it was grown, and those plots to be free of recent deforestation. On the way, coffee is mixed, split and processed many times. A certificate that travels separately from the coffee makes it easy to blend in beans from an unchecked plot, or to sell more "compliant" coffee than the land could have produced.

BunaPass puts those rules in the custody record itself. Every lot points to its parent lots, and the program rejects any step that breaks the mass balance, the harvest cap or the custody rules.

## How it works

```mermaid
flowchart LR
    SAS["SAS attestation"] -- verdict --> Plot[Farm plot]
    Plot -- harvest --> Cherry[Cherry lot]
    Cherry -- process --> Parchment[Parchment lot]
    Parchment -- process --> Green[Green lot]
    Green -- "ship, only if compliant" --> Importer[Importer]
```

1. An admin creates the registry (verifier, harvest cap, processing ratios, season) and registers the actors: cooperatives, washing stations, exporters and importers.
2. A cooperative registers a plot with its area and the hash of its boundary.
3. The verifier issues a [Solana Attestation Service](https://github.com/solana-foundation/solana-attestation-service) (SAS) attestation for the plot, then records the verdict with `attest_plot`.
4. The cooperative harvests lots from the plot. Lots can then be transferred, split, merged and processed.
5. An exporter ships a green, compliant lot to an importer and stores the hash of the EUDR due diligence statement with it.

## What the program enforces

| Rule | Detail |
|---|---|
| Attestation binding | The attestation must be owned by the SAS program, sit at the address derived from the plot, credential and schema, be unexpired, and match the plot's boundary hash and the submitted verdict. A plot can be attested once. |
| Harvest cap | Grams harvested from a plot in one season cannot exceed `area × yield cap`. |
| Mass balance | Splits and merges conserve grams exactly. Processing output cannot exceed the configured cherry-to-parchment and parchment-to-green ratios. |
| Compliance taint | A merged lot is compliant only if every parent is. Split and processed lots inherit their parent's status. |
| Custody | Only the current holder can act on a lot, and suspended actors can neither act nor receive. Lots move from a cooperative to a washing station or exporter, and from a washing station to an exporter. |
| Shipping | Only an exporter can ship, only to an importer, and only a green, compliant lot. |
| No reuse | A lot that was split, merged, processed or shipped cannot be used again. |

## Instructions

| Instruction | Signed by | Purpose |
|---|---|---|
| `initialize_registry` | Admin | Create the single registry account |
| `update_registry` | Admin | Change the verifier, SAS addresses, cap, ratios or season |
| `register_actor` | Admin | Register a supply chain participant and its role |
| `set_actor_active` | Admin | Suspend or reinstate an actor |
| `register_plot` | Cooperative | Register a plot of up to 100 ha |
| `attest_plot` | Verifier | Record the verdict from a SAS attestation |
| `harvest` | Owning cooperative | Create a cherry lot from an attested plot |
| `transfer_lot` | Holder | Hand a lot to the next actor |
| `split_lot` | Holder | Divide a lot into two |
| `merge_lots` | Holder | Combine 2 to 8 lots of the same stage |
| `process_lot` | Holder | Cherry to parchment (washing station), or parchment to green (washing station or exporter) |
| `ship_lot` | Exporter | Send a lot to an importer with the statement hash |

Instructions that create accounts take a separate `payer`, so a sponsor can cover rent for users who hold no SOL.

## Status

| Part | State |
|---|---|
| Anchor program | Written, with an integration test suite |
| Devnet or mainnet deployment | Not deployed. The declared program id is `5Uoudbe1NDChJvCrZQhwinUuSn2iPYebKwX9o1Fph85q`. |
| Satellite evidence pipeline (planned source: [FAO Whisp](https://whisp.openforis.org/)) | Not built |
| Web app and QR passport page | Not built |

BunaPass was started for the Dev3pack Global Hackathon in November 2026.

## Getting started

You need Linux, macOS or WSL with:

- [Anchor](https://www.anchor-lang.com/docs/installation) 1.2.2
- The [Solana CLI](https://solana.com/docs/intro/installation), which includes `solana-test-validator`
- Rust, installed with rustup (`rust-toolchain.toml` selects the version)
- Node.js 24 or later

From the repository root (on Windows, run everything inside WSL, including `npm ci`):

```bash
npm ci

# Local throwaway wallet. keys/ is ignored by git.
solana-keygen new --no-bip39-passphrase -o keys/admin.json

anchor build --ignore-keys
anchor test --skip-build --validator legacy
```

A fresh clone does not contain the private key for the declared program id, so Anchor generates a new one and reports a mismatch. `--ignore-keys` skips that check. Do not run `anchor keys sync` unless you want your own program id: it rewrites the id in the source.

The test command starts a local validator with the real SAS program loaded from [`tests/fixtures/sas.so`](tests/fixtures/README.md) and runs the integration suite against it. Nothing touches a public network.

Other checks:

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
npm run typecheck   # after anchor build, which generates the IDL
```

CI runs formatting, clippy and the type check. It does not run the integration suite.

## Project structure

```text
programs/bunapass/src/
  lib.rs            Program entry points
  instructions/     Registry, actor, plot and lot handlers
  sas.rs            Attestation validation
  state.rs          Accounts and enums
  constants.rs      Seeds, limits and SAS layout
  errors.rs         Error codes
  events.rs         Events
tests/
  bunapass.test.ts  Integration suite
  helpers.ts        PDA, SAS and transaction helpers
  fixtures/         SAS program binary and its provenance
```

## Known limits

- **The verifier is trusted.** The program proves which verdict was attested, not that the verdict is right.
- **Plot area is self-declared.** The cooperative supplies it and the attestation does not cover it. Nothing on-chain stops the same boundary being registered under two plot ids. The verifier has to check both, because the harvest cap depends on them.
- **Verdicts are final.** A plot cannot be re-attested, and revoking or expiring its SAS attestation later has no effect on it.
- **First caller owns the registry.** `initialize_registry` is not tied to the deployer, so it must be called immediately after deployment. The admin key cannot be rotated.
- **Accounts are never closed**, so rent is not recovered.
- **Hashes are not anonymous.** Names and farmer codes are stored as hashes. Guessable values can be recovered by brute force, so clients should add a secret salt.

## License

[MIT](LICENSE). The bundled SAS binary is also MIT licensed, copyright Solana Foundation; see [`tests/fixtures/README.md`](tests/fixtures/README.md).
