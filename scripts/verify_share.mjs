import fs from "fs";
import { webcrypto } from "crypto";

const html = fs.readFileSync(process.env.SHARE_HTML, "utf8");
const match = html.match(/<script>([\s\S]*?)<\/script>/);
if (!match) throw new Error("share HTML has no script");

const elems = {
  key: { value: process.env.SHARE_KEY || "" },
  pw: { value: process.env.SHARE_PASSWORD || "" },
  msg: { textContent: "", style: {} },
  go: { onclick: null },
};

let captured = null;
const fakeDocument = {
  getElementById: (id) => elems[id],
  createElement: () => ({
    href: "",
    download: "",
    click() {
      captured = { href: this.href, download: this.download };
    },
    remove() {},
  }),
  body: { appendChild() {} },
};
const fakeUrl = {
  _blob: null,
  createObjectURL(blob) {
    this._blob = blob;
    return "blob:test";
  },
  revokeObjectURL() {},
};
const atobImpl = (s) => Buffer.from(s, "base64").toString("binary");
new Function(
  "document",
  "URL",
  "crypto",
  "atob",
  "TextEncoder",
  "Blob",
  "setTimeout",
  match[1]
)(fakeDocument, fakeUrl, webcrypto, atobImpl, TextEncoder, Blob, setTimeout);

if (typeof elems.go.onclick !== "function") throw new Error("decrypt handler was not registered");
await elems.go.onclick();
if (elems.msg.textContent !== "Decrypted successfully.") {
  throw new Error(`share decryption failed: ${elems.msg.textContent}`);
}
if (elems.msg.style.color !== "#8df596") throw new Error("success color not applied");
if (!captured || captured.download !== "secret.bin") {
  throw new Error(`unexpected download: ${JSON.stringify(captured)}`);
}
const actual = Buffer.from(await fakeUrl._blob.arrayBuffer());
const expected = Buffer.from(process.env.SHARE_EXPECTED || "", "base64");
if (!actual.equals(expected)) throw new Error("decrypted bytes do not match plaintext");
console.log("SHARE_HTML_OK");
