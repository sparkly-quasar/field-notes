// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// `npm test`: which address a pairing link and its QR code point at (pairlink.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import { ownPairLink, personPairLink } from "./pairlink.ts";

const URL = "https://field-notes.tail1.ts.net/m";
const live = { url: URL, serving: true, expectedUrl: URL, port: 8787 };
const named = { url: null, serving: false, expectedUrl: URL, port: 8787 };
const offline = { url: null, serving: false, expectedUrl: null, port: 8787 };

test("someone else's link exists only while this computer answers on the tailnet", () => {
  assert.equal(personPairLink("abc", live), `${URL}#t=abc`);
  assert.equal(personPairLink("abc", named), null, "signed in, but not answering yet");
  assert.equal(personPairLink("abc", offline), null, "never a 127.0.0.1 link");
  assert.equal(personPairLink("abc", { ...offline, url: undefined, serving: undefined }), null, "status not loaded");
});

test("the owner's own link falls back to this computer", () => {
  assert.equal(ownPairLink("abc", live), `${URL}#t=abc`);
  assert.equal(ownPairLink("abc", named), `${URL}#t=abc`);
  assert.equal(ownPairLink("abc", offline), "http://127.0.0.1:8787/m#t=abc");
  assert.equal(ownPairLink("abc", { ...offline, port: null }), null);
});

test("the published address wins over the guessed one", () => {
  const other = "https://host.ts.net:8443/m";
  assert.equal(ownPairLink("abc", { ...live, url: other }), `${other}#t=abc`);
  assert.equal(personPairLink("abc", { ...live, url: other }), `${other}#t=abc`);
});
