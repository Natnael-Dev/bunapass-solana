// Test helpers for the BunaPass Anchor program.
// Client stack: @anchor-lang/core 1.2.2 (web3.js v1 based), @solana/attestation ^2 (SAS, kit v8 instructions), @solana/kit ^8.
// Local validator only. Keypairs are generated in memory; nothing is read from disk or printed.

import { createHash, randomBytes } from "node:crypto";
import { web3 } from "@anchor-lang/core";
import { expect } from "chai";
import { type AccountRole, type Address, createNoopSigner, isSignerRole, isWritableRole, type ReadonlyUint8Array } from "@solana/kit";
import {
  SchemaDataType,
  deriveAttestationPda,
  deriveCredentialPda,
  deriveSchemaPda,
  getCreateAttestationInstruction,
  getCreateCredentialInstruction,
  getCreateSchemaInstruction,
} from "@solana/attestation";

// ---------------------------------------------------------------- constants

export const SAS_CREDENTIAL_NAME = "BUNAPASS";
export const SAS_SCHEMA_NAME = "BUNAPASS_PLOT_COMPLIANCE";
export const SAS_SCHEMA_VERSION = 1;
/** Attestation payload: verdict U8, evaluated_at I64, geometry_hash / evidence_hash / review_hash VecU8(32). */
export const SAS_SCHEMA_LAYOUT = [
  SchemaDataType.U8,
  SchemaDataType.I64,
  SchemaDataType.VecU8,
  SchemaDataType.VecU8,
  SchemaDataType.VecU8,
];
export const SAS_FIELD_NAMES = ["verdict", "evaluated_at", "geometry_hash", "evidence_hash", "review_hash"];
/** Total BUNAPASS_PLOT_COMPLIANCE data length. */
export const SAS_DATA_LEN = 117;

/** Verdict codes, as stored in attestation data and the instruction argument. */
export const VERDICT = {
  low: 1,
  reviewedCompliant: 2,
  high: 3,
  reviewedNonCompliant: 4,
} as const;

// ---------------------------------------------------------------- funding and transactions

export function newKeypair(): web3.Keypair {
  return web3.Keypair.generate();
}

export async function confirmSignature(conn: web3.Connection, signature: string): Promise<void> {
  const latest = await conn.getLatestBlockhash("confirmed");
  await conn.confirmTransaction({ signature, ...latest }, "confirmed");
}

/** Airdrops SOL on the local validator and waits for confirmation. */
export async function fund(conn: web3.Connection, pubkey: web3.PublicKey, sol: number): Promise<void> {
  const sig = await conn.requestAirdrop(pubkey, Math.round(sol * web3.LAMPORTS_PER_SOL));
  await confirmSignature(conn, sig);
}

export function uniqueSigners(signers: web3.Keypair[]): web3.Keypair[] {
  const byKey = new Map<string, web3.Keypair>();
  for (const kp of signers) byKey.set(kp.publicKey.toBase58(), kp);
  return [...byKey.values()];
}

// ---------------------------------------------------------------- PDA derivation (BunaPass program)

export function registryPda(programId: web3.PublicKey): web3.PublicKey {
  return web3.PublicKey.findProgramAddressSync([Buffer.from("registry")], programId)[0];
}

export function actorPda(programId: web3.PublicKey, authority: web3.PublicKey): web3.PublicKey {
  return web3.PublicKey.findProgramAddressSync([Buffer.from("actor"), authority.toBuffer()], programId)[0];
}

export function plotPda(programId: web3.PublicKey, plotId: Buffer): web3.PublicKey {
  return web3.PublicKey.findProgramAddressSync([Buffer.from("plot"), plotId], programId)[0];
}

export function lotPda(programId: web3.PublicKey, lotId: Buffer): web3.PublicKey {
  return web3.PublicKey.findProgramAddressSync([Buffer.from("lot"), lotId], programId)[0];
}

// ---------------------------------------------------------------- PDA derivation (SAS, via @solana/attestation)

const toAddress = (pk: web3.PublicKey): Address => pk.toBase58() as Address;
/** Marks an account as a signer for the SAS client; web3.js adds the real signature in sendKitInstructions. */
const toSigner = (pk: web3.PublicKey) => createNoopSigner(toAddress(pk));
const fromAddress = (a: string): web3.PublicKey => new web3.PublicKey(a);

export async function sasCredentialPda(admin: web3.PublicKey): Promise<web3.PublicKey> {
  const [address] = await deriveCredentialPda({ authority: toAddress(admin), name: SAS_CREDENTIAL_NAME });
  return fromAddress(address);
}

export async function sasSchemaPda(credential: web3.PublicKey): Promise<web3.PublicKey> {
  const [address] = await deriveSchemaPda({
    credential: toAddress(credential),
    name: SAS_SCHEMA_NAME,
    version: SAS_SCHEMA_VERSION,
  });
  return fromAddress(address);
}

/** The attestation nonce is the Plot PDA. */
export async function sasAttestationPda(
  credential: web3.PublicKey,
  schema: web3.PublicKey,
  nonce: web3.PublicKey,
): Promise<web3.PublicKey> {
  const [address] = await deriveAttestationPda({
    credential: toAddress(credential),
    schema: toAddress(schema),
    nonce: toAddress(nonce),
  });
  return fromAddress(address);
}

// ---------------------------------------------------------------- kit instruction -> web3.js

/** Subset of a @solana/kit Instruction that we need. */
export interface KitInstruction {
  programAddress: Address;
  accounts?: readonly { address: Address; role: AccountRole }[];
  data?: ReadonlyUint8Array;
}

export function toWeb3Instruction(ix: KitInstruction): web3.TransactionInstruction {
  const keys = (ix.accounts ?? []).map((meta) => ({
    pubkey: fromAddress(meta.address),
    isSigner: isSignerRole(meta.role),
    isWritable: isWritableRole(meta.role),
  }));
  return new web3.TransactionInstruction({
    programId: fromAddress(ix.programAddress),
    keys,
    data: Buffer.from(ix.data ?? new Uint8Array()),
  });
}

/** Sends kit-built instructions (SAS) with web3.js. The fee payer and every required signer must be in `signers`. */
export async function sendKitInstructions(
  conn: web3.Connection,
  instructions: KitInstruction[],
  feePayer: web3.Keypair,
  signers: web3.Keypair[],
): Promise<string> {
  const tx = new web3.Transaction().add(...instructions.map(toWeb3Instruction));
  const latest = await conn.getLatestBlockhash("confirmed");
  tx.recentBlockhash = latest.blockhash;
  tx.feePayer = feePayer.publicKey;
  tx.sign(...uniqueSigners([feePayer, ...signers]));
  const signature = await conn.sendRawTransaction(tx.serialize());
  await conn.confirmTransaction({ signature, ...latest }, "confirmed");
  return signature;
}

// ---------------------------------------------------------------- geometry hash

export interface GeoPolygon {
  type: "Polygon" | "MultiPolygon";
  coordinates: unknown;
}

/** sha256(utf8(JSON.stringify({type, coordinates}))) with every number replaced by Number(n.toFixed(6)). */
export function geometryHash(geometry: GeoPolygon): Buffer {
  const round = (value: unknown): unknown => {
    if (Array.isArray(value)) return value.map(round);
    if (typeof value === "number") return Number(value.toFixed(6));
    return value;
  };
  const canonical = JSON.stringify({ type: geometry.type, coordinates: round(geometry.coordinates) });
  return createHash("sha256").update(canonical, "utf8").digest();
}

/** Small distinct test polygon near Yirgalem (Sidama) for each index n. */
export function samplePolygon(n: number): GeoPolygon {
  const x = 38.7 + n * 0.0001;
  return {
    type: "Polygon",
    coordinates: [
      [
        [x, 6.9],
        [x + 0.01, 6.9],
        [x + 0.01, 6.91],
        [x, 6.9],
      ],
    ],
  };
}

export function randomId16(): Buffer {
  return randomBytes(16);
}

export function randomHash32(): Buffer {
  return randomBytes(32);
}

// ---------------------------------------------------------------- attestation data (117 bytes)

export interface BunaAttestationFields {
  verdict: number;
  evaluatedAt: number | bigint;
  geometryHash: Buffer;
  evidenceHash: Buffer;
  reviewHash: Buffer;
}

/**
 * Serialises the BUNAPASS_PLOT_COMPLIANCE v1 payload:
 * [0] verdict u8 | [1..9] evaluated_at i64 LE | [9..13] len u32 LE = 32, [13..45] geometry |
 * [45..49] len = 32, [49..81] evidence | [81..85] len = 32, [85..117] review.
 * This is BunaPass's own serialiser, not SAS's serializeAttestationData.
 */
export function serializeBunaAttestationData(fields: BunaAttestationFields): Buffer {
  for (const [name, h] of [
    ["geometryHash", fields.geometryHash],
    ["evidenceHash", fields.evidenceHash],
    ["reviewHash", fields.reviewHash],
  ] as const) {
    if (h.length !== 32) throw new Error(`${name} must be 32 bytes, got ${h.length}`);
  }
  const buf = Buffer.alloc(SAS_DATA_LEN);
  buf.writeUInt8(fields.verdict, 0);
  buf.writeBigInt64LE(BigInt(fields.evaluatedAt), 1);
  buf.writeUInt32LE(32, 9);
  fields.geometryHash.copy(buf, 13);
  buf.writeUInt32LE(32, 45);
  fields.evidenceHash.copy(buf, 49);
  buf.writeUInt32LE(32, 81);
  fields.reviewHash.copy(buf, 85);
  return buf;
}

// ---------------------------------------------------------------- SAS objects on the local validator

export interface SasSetup {
  credential: web3.PublicKey;
  schema: web3.PublicKey;
}

/** Creates credential BUNAPASS (authority admin, signer verifier) and schema BUNAPASS_PLOT_COMPLIANCE v1. */
export async function createSasCredentialAndSchema(
  conn: web3.Connection,
  admin: web3.Keypair,
  verifier: web3.Keypair,
  feePayer: web3.Keypair,
): Promise<SasSetup> {
  const credential = await sasCredentialPda(admin.publicKey);
  const schema = await sasSchemaPda(credential);

  const createCredential = getCreateCredentialInstruction({
    payer: toSigner(feePayer.publicKey),
    credential: toAddress(credential),
    authority: toSigner(admin.publicKey),
    name: SAS_CREDENTIAL_NAME,
    signers: [toAddress(verifier.publicKey)],
  });
  await sendKitInstructions(conn, [createCredential], feePayer, [admin]);

  const createSchema = getCreateSchemaInstruction({
    payer: toSigner(feePayer.publicKey),
    authority: toSigner(admin.publicKey),
    credential: toAddress(credential),
    schema: toAddress(schema),
    name: SAS_SCHEMA_NAME,
    description: "BunaPass EUDR plot compliance verdict",
    layout: SAS_SCHEMA_LAYOUT,
    fieldNames: SAS_FIELD_NAMES,
  });
  await sendKitInstructions(conn, [createSchema], feePayer, [admin]);

  return { credential, schema };
}

/**
 * Creates a SAS attestation with nonce = nonce (the Plot PDA) and the given expiry (0 = never).
 * Signed by the verifier (the credential's authorised signer) and paid by feePayer.
 */
export async function createSasAttestation(
  conn: web3.Connection,
  sas: SasSetup,
  verifier: web3.Keypair,
  feePayer: web3.Keypair,
  nonce: web3.PublicKey,
  args: { verdict: number; geometryHash: Buffer; expiry?: bigint; evaluatedAt?: number },
): Promise<web3.PublicKey> {
  const attestation = await sasAttestationPda(sas.credential, sas.schema, nonce);
  const data = serializeBunaAttestationData({
    verdict: args.verdict,
    evaluatedAt: args.evaluatedAt ?? Math.floor(Date.now() / 1000),
    geometryHash: args.geometryHash,
    evidenceHash: randomHash32(),
    reviewHash: Buffer.alloc(32),
  });
  const ix = getCreateAttestationInstruction({
    payer: toSigner(feePayer.publicKey),
    authority: toSigner(verifier.publicKey),
    credential: toAddress(sas.credential),
    schema: toAddress(sas.schema),
    attestation: toAddress(attestation),
    nonce: toAddress(nonce),
    data,
    expiry: args.expiry ?? 0n,
  });
  await sendKitInstructions(conn, [ix], feePayer, [verifier]);
  return attestation;
}

// ---------------------------------------------------------------- chain clock

export async function chainTime(conn: web3.Connection): Promise<number> {
  const slot = await conn.getSlot("confirmed");
  const time = await conn.getBlockTime(slot);
  if (time === null) throw new Error(`no block time for slot ${slot}`);
  return time;
}

/** Polls the validator clock every 1 s until it reaches `target`, failing after `maxMs`. */
export async function waitForChainTime(conn: web3.Connection, target: number, maxMs = 20_000): Promise<number> {
  const deadline = Date.now() + maxMs;
  for (;;) {
    const now = await chainTime(conn);
    if (now >= target) return now;
    if (Date.now() >= deadline) throw new Error(`validator clock ${now} did not reach ${target} within ${maxMs} ms`);
    await new Promise((resolve) => setTimeout(resolve, 1000));
  }
}

// ---------------------------------------------------------------- Anchor error and event helpers

interface IdlErrorEntry {
  code: number;
  name: string;
}

/** Name and number of an Anchor error, from an AnchorError (`error.error.errorCode`) or a bare ProgramError (`code`). */
export function errorInfo(err: any): { name?: string; code?: number } {
  if (err?.error?.errorCode) {
    return { name: err.error.errorCode.code, code: err.error.errorCode.number };
  }
  if (typeof err?.code === "number") return { code: err.code };
  return {};
}

/**
 * Asserts that `promise` rejects with the BunaError `name`. The expected number comes from the IDL
 * (`idl.errors`), so the test checks both the name and the on-chain code.
 */
export async function expectBunaError(idlErrors: IdlErrorEntry[], promise: Promise<unknown>, name: string): Promise<void> {
  const entry = idlErrors.find((e) => e.name === name);
  if (!entry) throw new Error(`BunaError ${name} not found in IDL`);
  let caught: unknown;
  let succeeded = false;
  try {
    await promise;
    succeeded = true;
  } catch (e) {
    caught = e;
  }
  expect(succeeded, `expected ${name} but the call succeeded`).to.equal(false);
  const info = errorInfo(caught);
  expect(info.name, `error name (expected ${name}): ${String(caught).slice(0, 300)}`).to.equal(name);
  expect(info.code, `error code for ${name}`).to.equal(entry.code);
}

/** Decodes the Anchor events emitted by a confirmed transaction. */
export async function eventsOf(
  conn: web3.Connection,
  program: any,
  signature: string,
): Promise<Array<{ name: string; data: any }>> {
  const tx = await conn.getTransaction(signature, { commitment: "confirmed", maxSupportedTransactionVersion: 0 });
  const logs = tx?.meta?.logMessages ?? [];
  const events: Array<{ name: string; data: any }> = [];
  for (const line of logs) {
    if (!line.startsWith("Program data: ")) continue;
    const decoded = program.coder.events.decode(line.slice("Program data: ".length));
    if (decoded) events.push(decoded);
  }
  return events;
}

/** Enum values as Anchor TS represents them, e.g. { cooperative: {} }. */
export function variantName(value: Record<string, unknown>): string {
  return Object.keys(value)[0];
}

// ---------------------------------------------------------------- attest_plot call

export interface AttestCall {
  program: any;
  conn: web3.Connection;
  sas: SasSetup;
  verifier: web3.Keypair;
  feePayer: web3.Keypair;
  registry: web3.PublicKey;
}

/** Verdict code -> Anchor enum argument, e.g. 1 -> { low: {} }. */
export function verdictArg(code: number): Record<string, object> {
  switch (code) {
    case VERDICT.low:
      return { low: {} };
    case VERDICT.reviewedCompliant:
      return { reviewedCompliant: {} };
    case VERDICT.high:
      return { high: {} };
    case VERDICT.reviewedNonCompliant:
      return { reviewedNonCompliant: {} };
    default:
      throw new Error(`unsupported verdict code ${code}`);
  }
}

/**
 * Unless `attestation` is given, it first creates the SAS attestation
 * (nonce = plot PDA, expiry 0 or `expiry`) from `geometryHash`, then calls attest_plot.
 * `signer` overrides the verifier for negative tests.
 */
export async function attestPlot(
  c: AttestCall,
  plot: web3.PublicKey,
  verdict: number,
  opts: { geometryHash?: Buffer; attestation?: web3.PublicKey; expiry?: bigint; signer?: web3.Keypair } = {},
): Promise<{ attestation: web3.PublicKey; signature: string }> {
  let attestation = opts.attestation;
  if (!attestation) {
    if (!opts.geometryHash) throw new Error("attestPlot needs geometryHash or an existing attestation");
    attestation = await createSasAttestation(c.conn, c.sas, c.verifier, c.feePayer, plot, {
      verdict,
      geometryHash: opts.geometryHash,
      expiry: opts.expiry,
    });
  }
  const signer = opts.signer ?? c.verifier;
  const signature = await c.program.methods
    .attestPlot(verdictArg(verdict))
    .accounts({ verifier: signer.publicKey, registry: c.registry, plot, attestation })
    .signers([signer])
    .rpc();
  return { attestation, signature };
}
