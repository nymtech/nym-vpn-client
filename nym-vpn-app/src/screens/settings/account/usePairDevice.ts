import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { DevicePairingEvent } from '../../../constants';
import { PairingCode, PairingEvent } from '../../../types';

export type PairingState =
  | { step: 'starting' }
  | { step: 'show-code'; url: string; ttlSeconds: number }
  | { step: 'confirm'; pin: string }
  | { step: 'sharing'; pin: string }
  | { step: 'done' }
  | { step: 'expired' | 'cancelled' | 'failed' };

// one call at a time, so that cancelling a closed dialog can't end the
// session that a reopened one has just started
let queue: Promise<unknown> = Promise.resolve();
function enqueue<T>(call: () => Promise<T>): Promise<T> {
  const result = queue.then(call);
  queue = result.catch(() => undefined);
  return result;
}

// ⚠ console output ends up in the app logs, never print the URL or the PIN
export function usePairDevice() {
  const [open, setOpen] = useState(false);
  const [state, setState] = useState<PairingState>({ step: 'starting' });
  // the pairing on screen, null once it's over; anything that belongs to
  // another one is ignored
  const currentRef = useRef<{ sessionId?: number } | null>(null);

  const finish = useCallback((outcome: PairingState) => {
    currentRef.current = null;
    setState(outcome);
  }, []);

  const start = async () => {
    const pairing: { sessionId?: number } = {};
    currentRef.current = pairing;
    setState({ step: 'starting' });
    setOpen(true);
    try {
      const { url, sessionId, ttlSeconds } = await enqueue(() =>
        invoke<PairingCode>('start_pairing'),
      );
      if (currentRef.current !== pairing) return;
      pairing.sessionId = sessionId;
      setState({ step: 'show-code', url, ttlSeconds });
    } catch (error) {
      console.error('failed to start pairing', error);
      if (currentRef.current === pairing) finish({ step: 'failed' });
    }
  };

  const confirm = async (pin: string) => {
    const pairing = currentRef.current;
    if (!pairing) return;
    setState({ step: 'sharing', pin });
    try {
      await enqueue(() =>
        invoke<void>('confirm_pairing_pin', { sessionId: pairing.sessionId }),
      );
      if (currentRef.current === pairing) finish({ step: 'done' });
    } catch (error) {
      console.error('failed to confirm the pairing', error);
      if (currentRef.current === pairing) finish({ step: 'failed' });
    }
  };

  const cancel = useCallback(() => {
    if (!currentRef.current) return;
    currentRef.current = null;
    enqueue(() => invoke<void>('cancel_pairing')).catch((error: unknown) => {
      console.warn('failed to cancel pairing', error);
    });
  }, []);

  const close = () => {
    cancel();
    setOpen(false);
  };

  // the session stays valid, only the daemon ends it
  const expire = useCallback(() => setState({ step: 'expired' }), []);

  useEffect(() => {
    const unlisten = listen<PairingEvent>(DevicePairingEvent, ({ payload }) => {
      if (currentRef.current?.sessionId !== payload.sessionId) return;
      const { result } = payload;
      if (typeof result === 'object') {
        setState({ step: 'confirm', pin: result['pin-code'] });
      } else if (result === 'timed-out') {
        finish({ step: 'expired' });
      } else if (result === 'cancelled') {
        finish({ step: 'cancelled' });
      } else if (result === 'error') {
        finish({ step: 'failed' });
      }
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [finish]);

  // leaving the screen ends the pairing
  useEffect(() => cancel, [cancel]);

  return { open, state, start, confirm, close, expire };
}
