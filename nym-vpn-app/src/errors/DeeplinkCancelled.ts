/**
 * Thrown when a pending `useDeepLink` `startListening` call is cancelled: its
 * component unmounted, or a newer call on the same hook replaced it. Callers
 * should ignore it (no toast, no navigation).
 */
export class DeeplinkCancelled extends Error {
  constructor(message = 'Deeplink listening cancelled') {
    super(message);
    this.name = 'DeeplinkCancelled';
    Object.setPrototypeOf(this, new.target.prototype);
  }
}
