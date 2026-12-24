// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
/**
 * Which address a pairing link (and its QR code) points at.
 *
 * Someone else's phone can only ever arrive over the tailnet, so their link
 * exists only while this computer is answering there. The owner's own link falls
 * back to loopback, which is still useful on this computer itself.
 */
export interface PairAddress {
  /** The address Tailscale is answering on, once it is. */
  url: string | null | undefined;
  serving: boolean | undefined;
  /** This computer's tailnet address before it's published, if it has a name yet. */
  expectedUrl: string | null;
  port: number | null | undefined;
}

/** A link for one of the owner's own devices. */
export function ownPairLink(token: string, a: PairAddress): string | null {
  // Prefer the URL the backend actually published on: a link built from a guessed
  // port sends the device to whatever else is serving there.
  const base = a.url ?? a.expectedUrl;
  if (base) return `${base}#t=${token}`;
  if (a.port) return `http://127.0.0.1:${a.port}/m#t=${token}`;
  return null;
}

/** A link for someone else's device, or null until it would work on their phone. */
export function personPairLink(token: string, a: PairAddress): string | null {
  return a.serving && a.url ? `${a.url}#t=${token}` : null;
}
