import { useCallback, useEffect, useState } from "react";

import { getAuthMe, type AuthMe } from "@/lib/api-client";

let cachedAnonymous = false;
let inflightMe: Promise<AuthMe | null> | null = null;

function fetchAuthMe(force: boolean): Promise<AuthMe | null> {
  if (!force && cachedAnonymous) return Promise.resolve(null);
  if (inflightMe) return inflightMe;
  inflightMe = getAuthMe()
    .then((data) => {
      inflightMe = null;
      cachedAnonymous = data === null;
      return data;
    })
    .catch((error) => {
      inflightMe = null;
      throw error;
    });
  return inflightMe;
}

export function useAuth() {
  const [me, setMe] = useState<AuthMe | null>(null);
  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");

  const reload = useCallback(() => {
    cachedAnonymous = false;
    setStatus("loading");
    fetchAuthMe(true)
      .then((data) => {
        setMe(data);
        setStatus("ready");
      })
      .catch(() => {
        setMe(null);
        setStatus("error");
      });
  }, []);

  useEffect(() => {
    let live = true;
    setStatus("loading");
    fetchAuthMe(false)
      .then((data) => {
        if (!live) return;
        setMe(data);
        setStatus("ready");
      })
      .catch(() => {
        if (!live) return;
        setMe(null);
        setStatus("error");
      });
    return () => {
      live = false;
    };
  }, []);

  return {
    me,
    signedIn: me !== null,
    status,
    reload,
  };
}