import { useCallback, useEffect, useRef, useState } from "react";
import { checkUpdateInfo } from "../lib/ipc";
import type { UpdateCheckInfo } from "../lib/types";

export function useUpdateCheck() {
  const [info, setInfo] = useState<UpdateCheckInfo | null>(null);
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const reqIdRef = useRef(0);

  const check = useCallback(async () => {
    const reqId = ++reqIdRef.current;
    setChecking(true);
    setError(null);
    try {
      const res = await checkUpdateInfo();
      if (reqId === reqIdRef.current) {
        setInfo(res);
        setError(null);
      }
      return res;
    } catch (e) {
      if (reqId === reqIdRef.current) {
        setError(e instanceof Error ? e.message : String(e));
      }
      return null;
    } finally {
      if (reqId === reqIdRef.current) {
        setChecking(false);
      }
    }
  }, []);

  useEffect(() => {
    let alive = true;
    let retryTimer: number | null = null;
    const t = window.setTimeout(() => {
      void check().then((res) => {
        if (!alive || res !== null) return;
        retryTimer = window.setTimeout(() => {
          if (alive) void check();
        }, 5000);
      });
    }, 900);
    return () => {
      alive = false;
      window.clearTimeout(t);
      if (retryTimer !== null) {
        window.clearTimeout(retryTimer);
      }
    };
  }, [check]);

  return { info, checking, error, check };
}
