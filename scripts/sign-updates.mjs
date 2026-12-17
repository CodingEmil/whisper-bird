// Signiert genau die zwei Windows-Updates. Gegenstück: src-tauri/src/updates.rs.
// Die Signaturen bleiben als unsichtbare Kommentare in den GitHub-Release-Notizen.
import { createHash, createPrivateKey, createPublicKey, sign, verify } from "node:crypto";
import { readFileSync } from "node:fs";

const tag = process.argv[2];
if (!/^v\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(tag)) throw Error("Ungültiger Release-Tag");
const version = tag.slice(1);
const key = createPrivateKey(process.env.WHISPER_BIRD_UPDATE_KEY);
const pub = createPublicKey(key);
const pinned = readFileSync(new URL("../src-tauri/update-public-key.hex", import.meta.url), "utf8").trim();
if (pub.asymmetricKeyType !== "ed25519" || Buffer.from(pub.export({ format: "jwk" }).x, "base64url").toString("hex") !== pinned) {
  throw Error("Der Signaturschlüssel passt nicht zum öffentlichen Update-Schlüssel");
}
for (const name of [`Whisper.Bird_${version}_x64-setup.exe`, `Whisper-Bird_${version}_x64-portable.zip`]) {
  const data = readFileSync(`out/${name}`);
  if (!data.length) throw Error(`Leeres Update: ${name}`);
  const hash = createHash("sha256").update(data).digest("hex");
  const message = Buffer.from(`whisper-bird/windows-x64/v1\n${tag}\n${name}\n${data.length}\n${hash}`);
  const signature = sign(null, message, key);
  if (!verify(null, message, pub, signature)) throw Error("Signaturprüfung fehlgeschlagen");
  console.log(`<!-- whisper-bird-ed25519-v1:${signature.toString("hex")} -->`);
}
