// Works out the lines, hashes and signatures in signing.json and pairing.json again after a request in them changed.
// A signature that still holds is left alone, since ECDSA makes a new one each time. Run: node docs/phone-api/sign.mjs
import { createHash, createPrivateKey, createPublicKey, sign, verify } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { format } from "./format.mjs";

const at = (name) => new URL(name, import.meta.url);
const read = (name) => JSON.parse(readFileSync(at(name), "utf8"));
const N = BigInt("0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551");
const RAW = { dsaEncoding: "ieee-p1363" };
const sha = (s) => createHash("sha256").update(s).digest();

const signing = read("signing.json");
const pairing = read("pairing.json");

const keys = Object.fromEntries(
  Object.entries(signing.keys).map(([name, k]) => {
    const pub = Buffer.from(k.public, "base64url");
    const jwk = { kty: "EC", crv: "P-256", x: pub.subarray(1, 33).toString("base64url"), y: pub.subarray(33).toString("base64url"), d: k.private };
    return [name, { private: createPrivateKey({ key: jwk, format: "jwk" }), public: createPublicKey({ key: jwk, format: "jwk" }) }];
  }),
);

/** ECDSA has two valid values of s; this picks the high or the low one. */
function withS(sig, high) {
  const s = BigInt("0x" + sig.subarray(32).toString("hex"));
  if (s > N / 2n === high) return sig;
  return Buffer.concat([sig.subarray(0, 32), Buffer.from((N - s).toString(16).padStart(64, "0"), "hex")]);
}

function signature(lines, key, had, high) {
  const old = had ? Buffer.from(had, "base64url") : null;
  const text = Buffer.from(lines);
  if (old?.length === 64 && verify("sha256", text, { key: keys[key].public, ...RAW }, old)) return withS(old, high).toString("base64url");
  return withS(sign("sha256", text, { key: keys[key].private, ...RAW }), high).toString("base64url");
}

/** `signed` holds what the phone signed where it differs from what arrives, to make a request that must be refused. */
function resign(c, mac) {
  const { headers: h, signed = {} } = c;
  const lines = (domain) =>
    [domain, signed.mac ?? mac, h["X-Phone-Id"] ?? "pair", c.method, signed.target ?? c.target, c.body_sha256, h["X-Phone-Time"], signed.nonce ?? h["X-Phone-Nonce"]].join("\n");
  c.body_sha256 = sha(signed.body ?? c.body ?? "").toString("hex");
  c.lines = lines("taskboard-phone-v1");
  h["X-Phone-Signature"] = signature(c.lines, signed.key ?? "request", h["X-Phone-Signature"], c.high_s ?? false);
  if ("X-Phone-Face-Signature" in h) {
    c.face_lines = lines("taskboard-phone-face-v1");
    h["X-Phone-Face-Signature"] = signature(c.face_lines, signed.face_key ?? "face", h["X-Phone-Face-Signature"], false);
  }
}

for (const c of signing.cases) resign(c, signing.mac);
resign(pairing.request, pairing.mac);
const { code, request_key, face_key } = JSON.parse(pairing.request.body);
pairing.check_lines = ["taskboard-pair-check-v1", code, request_key.public, face_key.public].join("\n");
pairing.check = String(sha(pairing.check_lines).readUInt32BE(0) % 1_000_000).padStart(6, "0");
for (const e of pairing.answers.flatMap((a) => a.events ?? [])) if (e.data.check) e.data.check = pairing.check;

writeFileSync(at("signing.json"), format(signing));
writeFileSync(at("pairing.json"), format(pairing));
