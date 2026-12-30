// simge.svg → Perde.icns. Yalnız simge değişince çalıştırılır:  PLAYWRIGHT=<playwright-core yolu> CHROME=<tarayıcı> node paket/simge.mjs
import { createRequire } from "node:module";
import fs from "node:fs";
const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT ?? "playwright-core");
const here = new URL("./", import.meta.url);
const svg = fs.readFileSync(new URL("simge.svg", here), "utf8");
const browser = await chromium.launch({ executablePath: process.env.CHROME });
const png = async (n) => {
  const page = await browser.newPage({ viewport: { width: n, height: n } });
  await page.setContent(`<style>html,body{margin:0;background:transparent}svg{display:block;width:${n}px;height:${n}px}</style>${svg}`);
  const data = await page.screenshot({ omitBackground: true });
  await page.close();
  return data;
};
const parts = [];
for (const [type, n] of [["ic11", 32], ["ic12", 64], ["ic07", 128], ["ic13", 256], ["ic08", 256], ["ic14", 512], ["ic09", 512], ["ic10", 1024]]) {
  const data = await png(n), head = Buffer.alloc(8);
  head.write(type, "latin1"); head.writeUInt32BE(data.length + 8, 4);
  parts.push(head, data);
  if (process.env.ONIZLEME) fs.writeFileSync(`${process.env.ONIZLEME}/simge-${n}.png`, data);
}
await browser.close();
const body = Buffer.concat(parts), head = Buffer.alloc(8);
head.write("icns", "latin1"); head.writeUInt32BE(body.length + 8, 4);
fs.writeFileSync(new URL("Perde.icns", here), Buffer.concat([head, body]));
