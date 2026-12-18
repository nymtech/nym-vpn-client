import { useCallback, useEffect, useRef } from 'react';
import { onOpenUrl } from '@tauri-apps/plugin-deep-link';
import { DeeplinkCancelled, DeeplinkTimeout } from '../errors';

/**
 * Waits for the next deep link. One call is pending at a time per hook
 * instance: a new call, or unmounting, cancels the pending one, which rejects
 * with `DeeplinkCancelled`, as does a call made after unmount. A call that
 * settles leaves no listener or timer.
 */
const useDeepLink = () => {
  const cancelRef = useRef<(() => void) | null>(null);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      cancelRef.current?.();
    };
  }, []);

  const startListening = useCallback((timeoutMs?: number): Promise<string> => {
    cancelRef.current?.();
    // the caller awaited something else and its screen closed meanwhile
    if (!mountedRef.current) return Promise.reject(new DeeplinkCancelled());

    return new Promise<string>((resolve, reject) => {
      let settled = false;
      let unlisten: (() => void) | null = null;
      let timeoutId: ReturnType<typeof setTimeout> | undefined;

      // true only for the first caller, which then owns the outcome
      const settle = () => {
        if (settled) return false;
        settled = true;
        unlisten?.();
        clearTimeout(timeoutId);
        if (cancelRef.current === cancel) cancelRef.current = null;
        return true;
      };
      const cancel = () => {
        if (settle()) reject(new DeeplinkCancelled());
      };
      cancelRef.current = cancel;

      onOpenUrl((urls) => {
        if (urls?.length && settle()) resolve(urls[0]);
      })
        .then((unlistenFn) => {
          if (settled) unlistenFn();
          else unlisten = unlistenFn;
        })
        .catch((error: unknown) => {
          if (settle()) {
            reject(error instanceof Error ? error : new Error(String(error)));
          }
        });

      if (timeoutMs !== undefined) {
        timeoutId = setTimeout(() => {
          if (settle()) reject(new DeeplinkTimeout());
        }, timeoutMs);
      }
    });
  }, []);

  return { startListening };
};

export default useDeepLink;
