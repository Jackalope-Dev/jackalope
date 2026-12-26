import type { RemoteAction } from '@jackalope/contracts/remote';
import { invoke } from '@tauri-apps/api/core';

/** A host this phone is paired with. Its token and keys stay in the native layer. */
export interface Host {
  id: string;
  /** Its HTTPS address; empty when it is reached through the relay alone. */
  origin: string;
  label: string;
  /** Reached through the end-to-end encrypted relay, with or without a direct address. */
  relay?: boolean;
  /** Six digits the computer shows too, present right after pairing through the relay. */
  verification?: string;
}

export const listHosts = () => invoke<Host[]>('companion_hosts');

/**
 * Pairs with a computer from what its QR code or pairing link carries (a relay offer or
 * its own address), or from its address and the code shown beside it. Pairing the same
 * computer again replaces it.
 */
export const pair = (link: string, name: string, code?: string) =>
  invoke<Host>('companion_pair', { link, name, code: code || null });

/**
 * Opens the camera to scan the QR code Remote access shows and returns its pairing link,
 * or null when the person cancels. Asks for camera access the first time.
 */
export async function scanPairingCode(): Promise<string | null> {
  const scanner = await import('@tauri-apps/plugin-barcode-scanner');
  let permission = await scanner.checkPermissions();
  if (permission !== 'granted') permission = await scanner.requestPermissions();
  if (permission !== 'granted')
    throw new Error('Allow camera access in Settings to scan, or enter the link instead.');
  const result = await scanner.scan({ formats: [scanner.Format.QRCode] });
  return result?.content?.trim() || null;
}

/** Sends one companion action to a paired host with this phone's token for it. */
export const request = <T>(host: string, action: RemoteAction) =>
  invoke<T>('companion_request', { host, action });

/**
 * Tells the native layer whether the app is on screen: relay sessions are kept only while
 * it is, and each computer's next request after a return opens a new one.
 */
export const setForeground = (visible: boolean) =>
  invoke<void>('companion_foreground', { visible });

/** Forgets a host on this phone. The host keeps the device until it is removed there. */
export const forget = (host: string) => invoke<void>('companion_forget', { host });
